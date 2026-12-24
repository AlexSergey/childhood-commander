//! The content of files in memory: scripted bytes, links, folders and errors, stamps a test moves on, and a gate that
//! holds every read.

mod items;

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use commander_core::{
    CancelToken, Chunk, ContentError, ContentSource, EntryKind, FileFacts, FileStamp, Head, InTheCloud, whole_in_blocks,
};

use crate::gate::Gate;
use crate::lock::locked;
use items::{Content, Items};

/// One read of the fake: `offset` is 0 and `len` the limit for `read_head` and `read_below`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentRead {
    /// The file asked for; for `read_below` the root and the path inside, joined.
    pub path: PathBuf,
    /// The first byte asked for.
    pub offset: u64,
    /// How many bytes were asked for.
    pub len: u64,
}

/// Files, folders and links by path in memory, scripted errors, a gate that holds every read. It answers by the rules
/// of the local disk's content; a folder is there only when `folder` made it, though a path below one that is not
/// works, and `resolve` finds it too.
/// An item's stamp counts from 1: each `put`, `replace`, `link` and `folder` gives a new inode and time, `grow` a time.
#[derive(Debug, Default)]
pub struct FakeContent {
    items: Mutex<Items>,
    /// Each with the thread that asked for it.
    reads: Mutex<Vec<(ThreadId, ContentRead)>>,
    gate: Option<Arc<Gate>>,
    /// Of a disk that answered before.
    silent: Mutex<Option<Arc<Gate>>>,
    panics: bool,
    panics_at: Option<PathBuf>,
    gates: BTreeMap<PathBuf, Arc<Gate>>,
    before_reads: Option<Act>,
    judge: Option<Judge>,
    before_resolves: Option<Act>,
    after_a_block: Option<Arc<Gate>>,
}

/// What a test does right before a read.
struct Act(Box<dyn Fn(&FakeContent) + Send + Sync>);

impl fmt::Debug for Act {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Act").finish_non_exhaustive()
    }
}

/// What a test says of a read.
type Verdict = dyn Fn(&FakeContent, &ContentRead) -> Result<(), ContentError> + Send + Sync;

/// Lets a read be answered, holds it or fails it.
struct Judge(Box<Verdict>);

impl fmt::Debug for Judge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Judge").finish_non_exhaustive()
    }
}

impl FakeContent {
    /// No file: every read is `NotFound`.
    pub fn new() -> Self {
        Self::default()
    }

    /// The file `path` holds `bytes` from now on.
    pub fn put(&self, path: &Path, bytes: &[u8]) {
        locked(&self.items).put(path, Content::File(bytes.to_vec()));
    }

    /// Another file under the same name: a new inode and time.
    pub fn replace(&self, path: &Path, bytes: &[u8]) {
        self.put(path, bytes);
    }

    /// Adds `bytes` at the end; the inode stays, the size and the time change. Nothing happens where no file is.
    pub fn grow(&self, path: &Path, bytes: &[u8]) {
        locked(&self.items).grow(path, bytes);
    }

    /// The facts `facts` answers, changed by `change`; the stamp's size stays the bytes'. Nothing happens where nothing
    /// is.
    pub fn with_facts(&self, path: &Path, change: impl FnOnce(&mut FileFacts)) {
        locked(&self.items).change(path, change);
    }

    /// `link` points to `target`.
    pub fn link(&self, link: &Path, target: &Path) {
        locked(&self.items).put(link, Content::Link(target.to_path_buf()));
    }

    /// `path` is a folder.
    pub fn folder(&self, path: &Path) {
        locked(&self.items).put(path, Content::Folder);
    }

    /// Everything asked of `path` fails with `error` from now on.
    pub fn fail(&self, path: &Path, error: ContentError) {
        locked(&self.items).fail(path, error);
    }

    /// The bytes of `path` cannot be read from now on, as those of a file without permission; `facts` still answers.
    /// Nothing happens where nothing is; another `put` ends it.
    pub fn fail_reads(&self, path: &Path, error: ContentError) {
        locked(&self.items).fail_reads(path, error);
    }

    /// Every read held until the gate opens, `facts` and `resolve` too.
    #[must_use]
    pub fn held(mut self) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.gate = Some(Arc::clone(&gate));
        (self, gate)
    }

    /// Every read from now on is held until the gate opens, `facts` and `resolve` too: what was read before is known.
    pub fn stop_answering(&self) -> Arc<Gate> {
        let gate = Arc::new(Gate::new());
        *locked(&self.silent) = Some(Arc::clone(&gate));
        gate
    }

    /// Every read of `path` held until the gate opens, `facts` and `resolve` too; the other files answer.
    #[must_use]
    pub fn held_at(mut self, path: &Path) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.gates.insert(path.to_path_buf(), Arc::clone(&gate));
        (self, gate)
    }

    /// `act` runs right before each `read_at` and `read_below` is answered, once it is recorded, with no lock held: it
    /// changes the file between a look and its read, or holds that read at a gate of its own.
    #[must_use]
    pub fn before_reads(mut self, act: impl Fn(&Self) + Send + Sync + 'static) -> Self {
        self.before_reads = Some(Act(Box::new(act)));
        self
    }

    /// `judge` is told each `read_at` once it is recorded, with no lock held: it may hold that read at a gate of its
    /// own, and the read fails with the error it gives.
    #[must_use]
    pub fn judging(
        mut self,
        judge: impl Fn(&Self, &ContentRead) -> Result<(), ContentError> + Send + Sync + 'static,
    ) -> Self {
        self.judge = Some(Judge(Box::new(judge)));
        self
    }

    /// `act` runs right before each `resolve` is answered, with no lock held.
    #[must_use]
    pub fn before_resolves(mut self, act: impl Fn(&Self) + Send + Sync + 'static) -> Self {
        self.before_resolves = Some(Act(Box::new(act)));
        self
    }

    /// Every `read_below` of more than a block waits, once it gave its first one, until the gate opens or its token is
    /// cancelled.
    #[must_use]
    pub fn held_after_a_block(mut self) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.after_a_block = Some(Arc::clone(&gate));
        (self, gate)
    }

    /// Every read panics after it is recorded, `facts` and `resolve` too.
    #[must_use]
    pub fn panicking(mut self) -> Self {
        self.panics = true;
        self
    }

    /// Every read of `path` panics after it is recorded, `facts` and `resolve` too; the other files answer.
    #[must_use]
    pub fn panicking_at(mut self, path: &Path) -> Self {
        self.panics_at = Some(path.to_path_buf());
        self
    }

    /// Every read asked for, in order. `facts` and `resolve` are no reads.
    pub fn reads(&self) -> Vec<ContentRead> {
        locked(&self.reads).iter().map(|(_, read)| read.clone()).collect()
    }

    /// The reads that the calling thread asked for itself, in order: what others read meanwhile is not among them.
    pub fn reads_here(&self) -> Vec<ContentRead> {
        let here = thread::current().id();
        locked(&self.reads).iter().filter(|(thread, _)| *thread == here).map(|(_, read)| read.clone()).collect()
    }

    fn record(&self, path: PathBuf, offset: u64, len: u64) {
        locked(&self.reads).push((thread::current().id(), ContentRead { path, offset, len }));
    }

    fn act_before_a_read(&self) {
        if let Some(Act(act)) = &self.before_reads {
            act(self);
        }
    }

    /// Panics or waits, as the fake was told to.
    fn come_to_the_gate(&self, path: &Path) {
        if self.panics || self.panics_at.as_deref() == Some(path) {
            std::panic::resume_unwind(Box::new("the content was told to panic"));
        }
        let silent = locked(&self.silent).clone();
        for gate in self.gate.iter().chain(self.gates.get(path)).chain(&silent) {
            gate.wait_or_cancel(&CancelToken::new());
        }
    }
}

impl ContentSource for FakeContent {
    fn read_head(&self, path: &Path, limit: u64) -> Result<Head, ContentError> {
        self.record(path.to_path_buf(), 0, limit);
        self.come_to_the_gate(path);
        let items = locked(&self.items);
        let bytes = items.at(path)?.read()?;
        let head = part(bytes, 0, limit);
        Ok(Head { bytes: head.to_vec(), whole: head.len() == bytes.len() })
    }

    fn facts(&self, path: &Path) -> Result<FileFacts, ContentError> {
        self.come_to_the_gate(path);
        locked(&self.items).at(path).map(|item| item.facts.clone())
    }

    fn resolve(&self, path: &Path) -> Result<PathBuf, ContentError> {
        self.come_to_the_gate(path);
        if let Some(Act(act)) = &self.before_resolves {
            act(self);
        }
        locked(&self.items).resolve(path)
    }

    fn read_at(&self, path: &Path, stamp: &FileStamp, offset: u64, len: u32) -> Result<Chunk, ContentError> {
        self.record(path.to_path_buf(), offset, u64::from(len));
        self.come_to_the_gate(path);
        self.act_before_a_read();
        if let Some(Judge(judge)) = &self.judge {
            judge(self, &ContentRead { path: path.to_path_buf(), offset, len: u64::from(len) })?;
        }
        let items = locked(&self.items);
        let item = items.at(path)?;
        if item.facts.kind == EntryKind::Link {
            return Err(ContentError::NotAFile);
        }
        let grown = stamp.grown_in(&item.facts.stamp, item.bytes().is_some())?;
        let bytes = item.read()?;
        Ok(Chunk { bytes: part(bytes, offset, u64::from(len)).to_vec(), grown })
    }

    fn read_below(
        &self,
        root: &Path,
        inside: &Path,
        in_the_cloud: InTheCloud,
        limit: u64,
        cancel: &CancelToken,
    ) -> Result<Vec<u8>, ContentError> {
        // Looked at before it is opened: a refusal is no read.
        if in_the_cloud == InTheCloud::Refused && locked(&self.items).is_in_the_cloud_below(root, inside) {
            return Err(ContentError::NotFound);
        }
        self.record(root.join(inside), 0, limit);
        self.come_to_the_gate(&root.join(inside));
        self.act_before_a_read();
        // The file once opened: what takes its place meanwhile is another one. No lock is held at the gate.
        let bytes = locked(&self.items).below(root, inside)?.read()?.to_vec();
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let gate = self.after_a_block.as_deref();
        whole_in_blocks(Opened { bytes: &bytes, given: 0, gate, cancel }, size, limit, cancel)
    }
}

/// How many bytes an opened file gives before it comes to the gate `held_after_a_block`: the block of the port.
const BLOCK: usize = 1024 * 1024;

/// A file that is read below a folder.
struct Opened<'a> {
    bytes: &'a [u8],
    given: usize,
    gate: Option<&'a Gate>,
    cancel: &'a CancelToken,
}

impl Read for Opened<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if let Some(gate) = self.gate.filter(|_| self.given >= BLOCK) {
            gate.wait_or_cancel(self.cancel);
        }
        let read = (&self.bytes[self.given..]).read(buffer)?;
        self.given += read;
        Ok(read)
    }
}

/// At most `len` of `bytes` from `offset`; none past the end.
fn part(bytes: &[u8], offset: u64, len: u64) -> &[u8] {
    let place = |at: u64| usize::try_from(at).unwrap_or(usize::MAX).min(bytes.len());
    &bytes[place(offset)..place(offset.saturating_add(len))]
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;

    fn asked(path: &str, offset: u64, len: u64) -> ContentRead {
        ContentRead { path: PathBuf::from(path), offset, len }
    }

    fn with_file(bytes: &[u8]) -> (FakeContent, FileStamp) {
        let content = FakeContent::new();
        content.put(Path::new("/a"), bytes);
        let stamp = content.facts(Path::new("/a")).unwrap().stamp;
        (content, stamp)
    }

    mod negative {
        use super::*;

        #[test]
        fn a_panicking_read_unwinds_after_recording() {
            let content = FakeContent::new().panicking();

            let read = std::panic::AssertUnwindSafe(|| content.read_head(Path::new("/a"), 1));

            assert!(std::panic::catch_unwind(read).is_err());
            assert_eq!(content.reads(), [asked("/a", 0, 1)]);
        }

        #[test]
        fn an_unknown_path_is_not_found() {
            assert_eq!(FakeContent::new().read_head(Path::new("/a"), 10), Err(ContentError::NotFound));
        }

        #[test]
        fn a_failing_path_gives_its_error() {
            let content = FakeContent::new();
            content.put(Path::new("/a"), b"x");
            content.fail(Path::new("/a"), ContentError::PermissionDenied);
            assert_eq!(content.read_head(Path::new("/a"), 10), Err(ContentError::PermissionDenied));
        }

        #[test]
        fn a_replaced_file_is_changed() {
            let (content, stamp) = with_file(b"0123");
            content.replace(Path::new("/a"), b"0123");
            assert_eq!(content.read_at(Path::new("/a"), &stamp, 0, 4), Err(ContentError::Changed));
            assert_ne!(content.facts(Path::new("/a")).unwrap().stamp.inode, stamp.inode);
        }

        #[test]
        fn a_file_with_another_time_is_changed() {
            let (content, stamp) = with_file(b"0123");
            content.with_facts(Path::new("/a"), |facts| facts.stamp.modified_ns += 1);
            assert_eq!(content.read_at(Path::new("/a"), &stamp, 0, 4), Err(ContentError::Changed));
        }

        #[test]
        fn a_judge_fails_the_reads_it_is_against() {
            let content = FakeContent::new()
                .judging(|_, read| if read.offset == 2 { Err(ContentError::PermissionDenied) } else { Ok(()) });
            content.put(Path::new("/a"), b"0123");
            let stamp = content.facts(Path::new("/a")).unwrap().stamp;
            assert_eq!(content.read_at(Path::new("/a"), &stamp, 2, 2), Err(ContentError::PermissionDenied));
            assert_eq!(content.read_at(Path::new("/a"), &stamp, 0, 2).unwrap().bytes, b"01");
            assert_eq!(content.reads(), [asked("/a", 2, 2), asked("/a", 0, 2)]);
        }

        #[test]
        fn a_failing_path_fails_every_read() {
            let (content, stamp) = with_file(b"0123");
            let error = ContentError::PermissionDenied;
            content.fail(Path::new("/a"), error);
            assert_eq!(content.read_head(Path::new("/a"), 4), Err(error));
            assert_eq!(content.facts(Path::new("/a")), Err(error));
            assert_eq!(content.resolve(Path::new("/a")), Err(error));
            assert_eq!(content.read_at(Path::new("/a"), &stamp, 0, 4), Err(error));
            assert_eq!(
                content.read_below(Path::new("/"), Path::new("a"), InTheCloud::Fetched, 4, &CancelToken::new()),
                Err(error)
            );
        }

        #[test]
        fn a_file_whose_reads_fail_still_has_its_facts() {
            let (content, stamp) = with_file(b"0123");
            let error = ContentError::PermissionDenied;
            content.fail_reads(Path::new("/a"), error);
            assert_eq!(content.facts(Path::new("/a")).unwrap().stamp, stamp);
            assert_eq!(content.read_head(Path::new("/a"), 4), Err(error));
            assert_eq!(content.read_at(Path::new("/a"), &stamp, 0, 4), Err(error));
            assert_eq!(
                content.read_below(Path::new("/"), Path::new("a"), InTheCloud::Fetched, 4, &CancelToken::new()),
                Err(error)
            );
            content.put(Path::new("/a"), b"x");
            assert_eq!(content.read_head(Path::new("/a"), 4).unwrap().bytes, b"x");
        }

        #[test]
        fn a_disk_that_stops_answering_holds_what_is_asked_later() {
            let (content, stamp) = with_file(b"0123");
            let gate = content.stop_answering();

            thread::scope(|scope| {
                let facts = scope.spawn(|| content.facts(Path::new("/a")));
                let was_reached = gate.wait_until_reached();
                let is_held = !facts.is_finished();
                gate.open();

                assert!(was_reached && is_held);
                assert_eq!(facts.join().unwrap().unwrap().stamp, stamp);
            });
        }

        #[test]
        fn a_panic_at_one_file_leaves_the_others() {
            let content = FakeContent::new().panicking_at(Path::new("/a"));
            content.put(Path::new("/a"), b"x");
            content.put(Path::new("/b"), b"x");

            let facts = std::panic::AssertUnwindSafe(|| content.facts(Path::new("/a")));

            assert!(std::panic::catch_unwind(facts).is_err());
            assert!(content.facts(Path::new("/b")).is_ok());
        }

        #[test]
        fn a_file_changed_right_before_its_read_is_changed() {
            let content = FakeContent::new().before_reads(|content| content.replace(Path::new("/a"), b"other"));
            content.put(Path::new("/a"), b"0123");
            let stamp = content.facts(Path::new("/a")).unwrap().stamp;

            assert_eq!(content.read_at(Path::new("/a"), &stamp, 0, 4), Err(ContentError::Changed));
        }

        #[test]
        fn a_file_that_became_a_link_right_before_its_read_below_is_outside() {
            let content = FakeContent::new().before_reads(|content| content.link(Path::new("/a"), Path::new("/b")));
            content.put(Path::new("/a"), b"0123");
            content.put(Path::new("/b"), b"other");

            assert_eq!(
                content.read_below(Path::new("/"), Path::new("a"), InTheCloud::Fetched, 9, &CancelToken::new()),
                Err(ContentError::Outside)
            );
        }

        #[test]
        fn a_cancelled_read_below_leaves_the_gate_after_its_first_block() {
            let (content, gate) = FakeContent::new().held_after_a_block();
            content.put(Path::new("/a"), &vec![b'x'; 3 * BLOCK]);
            let cancel = CancelToken::new();
            thread::scope(|scope| {
                let read = scope.spawn(|| {
                    content.read_below(Path::new("/"), Path::new("a"), InTheCloud::Fetched, 4 << 20, &cancel)
                });
                assert!(gate.wait_until_reached());
                cancel.cancel();
                assert_eq!(read.join().unwrap(), Err(ContentError::Failed));
            });
        }

        #[test]
        fn a_gate_at_one_file_leaves_the_others() {
            let (content, gate) = FakeContent::new().held_at(Path::new("/a"));
            content.put(Path::new("/a"), b"x");
            content.put(Path::new("/b"), b"x");
            assert!(content.facts(Path::new("/b")).is_ok());
            thread::scope(|scope| {
                let held = scope.spawn(|| content.facts(Path::new("/a")).is_ok());
                assert!(gate.wait_until_reached());
                gate.open();
                assert!(held.join().unwrap());
            });
        }

        #[test]
        fn a_link_and_a_folder_are_not_files() {
            let (content, stamp) = with_file(b"0123");
            content.link(Path::new("/link"), Path::new("/a"));
            content.folder(Path::new("/docs"));
            let docs = content.facts(Path::new("/docs")).unwrap().stamp;
            assert_eq!(content.read_head(Path::new("/link"), 4), Err(ContentError::NotAFile));
            assert_eq!(content.read_at(Path::new("/link"), &stamp, 0, 4), Err(ContentError::NotAFile));
            assert_eq!(content.read_at(Path::new("/docs"), &docs, 0, 4), Err(ContentError::NotAFile));
            assert_eq!(
                content.read_below(Path::new("/"), Path::new("docs"), InTheCloud::Fetched, 4, &CancelToken::new()),
                Err(ContentError::NotAFile)
            );
        }

        #[test]
        fn a_link_to_nothing_and_a_loop_do_not_resolve() {
            let content = FakeContent::new();
            content.link(Path::new("/nothing"), Path::new("missing"));
            content.link(Path::new("/x"), Path::new("/y"));
            content.link(Path::new("/y"), Path::new("/x"));
            assert_eq!(content.resolve(Path::new("/nothing")), Err(ContentError::NotFound));
            assert_eq!(content.resolve(Path::new("/x")), Err(ContentError::NotFound));
            assert_eq!(content.resolve(Path::new("/missing")), Err(ContentError::NotFound));
        }

        #[test]
        fn a_link_below_the_root_is_outside() {
            let content = FakeContent::new();
            content.put(Path::new("/page/img/a"), b"x");
            content.link(Path::new("/page/file"), Path::new("img/a"));
            content.link(Path::new("/page/folder"), Path::new("img"));
            content.link(Path::new("/link"), Path::new("/page"));
            for (root, inside) in
                [("/page", "file"), ("/page", "folder/a"), ("/link", "img/a"), ("/page", "../page/img/a")]
            {
                let read =
                    content.read_below(Path::new(root), Path::new(inside), InTheCloud::Fetched, 4, &CancelToken::new());
                assert_eq!(read, Err(ContentError::Outside), "{root} {inside}");
            }
        }

        #[test]
        fn what_is_in_the_cloud_below_a_folder_is_refused_unread_unless_it_may_be_fetched() {
            for far in ["/page", "/page/img", "/page/img/a"] {
                let content = FakeContent::new();
                content.put(Path::new("/page/img/a"), b"x");
                content.folder(Path::new("/page"));
                content.folder(Path::new("/page/img"));
                content.with_facts(Path::new(far), |facts| facts.in_the_cloud = true);
                let read = |in_the_cloud| {
                    content.read_below(Path::new("/page"), Path::new("img/a"), in_the_cloud, 4, &CancelToken::new())
                };

                assert_eq!(read(InTheCloud::Refused), Err(ContentError::NotFound), "{far}");
                assert_eq!(content.reads(), [], "{far}");
                assert_eq!(read(InTheCloud::Fetched), Ok(b"x".to_vec()), "{far}");
            }
        }

        #[test]
        fn a_link_above_the_root_is_outside() {
            let content = FakeContent::new();
            content.put(Path::new("/other/page/a"), b"x");
            content.link(Path::new("/up"), Path::new("/other"));
            let read =
                |root| content.read_below(Path::new(root), Path::new("a"), InTheCloud::Fetched, 4, &CancelToken::new());
            assert_eq!(read("/up/page"), Err(ContentError::Outside));
            assert_eq!(read("/other/page"), Ok(b"x".to_vec()));
        }

        #[test]
        fn a_file_in_the_middle_and_one_above_the_limit_are_refused() {
            let (content, _) = with_file(b"0123");
            assert_eq!(
                content.read_below(Path::new("/"), Path::new("a/b"), InTheCloud::Fetched, 4, &CancelToken::new()),
                Err(ContentError::NotFound)
            );
            assert_eq!(
                content.read_below(Path::new("/"), Path::new("a"), InTheCloud::Fetched, 3, &CancelToken::new()),
                Err(ContentError::TooLarge)
            );
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_reads_of_a_thread_are_told_apart_from_those_of_others() {
            let content = FakeContent::new();
            let read = |path: &str| drop(content.read_head(Path::new(path), 1));

            read("/a");
            thread::scope(|scope| scope.spawn(|| read("/b")).join().unwrap());

            assert_eq!(content.reads_here(), [asked("/a", 0, 1)]);
            assert_eq!(content.reads(), [asked("/a", 0, 1), asked("/b", 0, 1)]);
        }

        #[test]
        fn gives_at_most_the_limit() {
            let content = FakeContent::new();
            content.put(Path::new("/a"), b"01234");
            assert_eq!(content.read_head(Path::new("/a"), 3), Ok(Head { bytes: b"012".to_vec(), whole: false }));
            assert_eq!(content.read_head(Path::new("/a"), 5), Ok(Head { bytes: b"01234".to_vec(), whole: true }));
            assert_eq!(content.reads(), [asked("/a", 0, 3), asked("/a", 0, 5)]);
        }

        #[test]
        fn a_grown_file_says_so() {
            let (content, stamp) = with_file(b"0123");
            content.grow(Path::new("/a"), b"45");
            let read = content.read_at(Path::new("/a"), &stamp, 3, 9);
            assert_eq!(read, Ok(Chunk { bytes: b"345".to_vec(), grown: true }));
            let now = content.facts(Path::new("/a")).unwrap().stamp;
            assert_eq!((now.inode, now.size), (stamp.inode, 6));
            assert_ne!(now.modified_ns, stamp.modified_ns);
        }

        #[test]
        fn every_read_is_recorded_with_its_place() {
            let (content, stamp) = with_file(b"0123");
            content.facts(Path::new("/a")).unwrap();
            content.resolve(Path::new("/a")).unwrap();
            content.read_head(Path::new("/a"), 9).unwrap();
            content.read_at(Path::new("/a"), &stamp, 2, 1).unwrap();
            content.read_below(Path::new("/"), Path::new("a"), InTheCloud::Fetched, 7, &CancelToken::new()).unwrap();
            assert_eq!(content.reads(), [asked("/a", 0, 9), asked("/a", 2, 1), asked("/a", 0, 7)]);
        }

        #[test]
        fn the_facts_are_changed_but_for_the_size() {
            let (content, _) = with_file(b"0123");
            content.with_facts(Path::new("/a"), |facts| {
                facts.in_the_cloud = true;
                facts.stamp.size = 99;
            });
            let facts = content.facts(Path::new("/a")).unwrap();
            assert_eq!((facts.kind, facts.in_the_cloud, facts.stamp.size), (EntryKind::File, true, 4));
        }

        #[test]
        fn links_resolve_to_the_file_and_are_followed_in_the_middle() {
            let content = FakeContent::new();
            content.put(Path::new("/real/docs/a"), b"x");
            content.link(Path::new("/real/link"), Path::new("docs"));
            content.link(Path::new("/top"), Path::new("/real/link/../docs/a"));
            assert_eq!(content.resolve(Path::new("/top")), Ok(PathBuf::from("/real/docs/a")));
            assert_eq!(content.resolve(Path::new("/real/link")), Ok(PathBuf::from("/real/docs")));
            assert_eq!(content.read_head(Path::new("/real/link/a"), 1).unwrap().bytes, b"x");
            assert_eq!(content.facts(Path::new("/real/link")).unwrap().link_to, Some(PathBuf::from("docs")));
        }

        #[test]
        fn a_file_replaced_between_two_blocks_is_read_as_it_was_opened() {
            let (content, gate) = FakeContent::new().held_after_a_block();
            let old = vec![b'x'; 2 * BLOCK];
            content.put(Path::new("/a"), &old);
            let cancel = CancelToken::new();
            thread::scope(|scope| {
                let read = scope.spawn(|| {
                    content.read_below(Path::new("/"), Path::new("a"), InTheCloud::Fetched, 4 << 20, &cancel)
                });
                assert!(gate.wait_until_reached());
                content.replace(Path::new("/a"), &vec![b'y'; 2 * BLOCK]);
                gate.open();
                assert!(read.join().unwrap().is_ok_and(|bytes| bytes == old));
            });
        }

        #[test]
        fn the_gate_holds_a_read() {
            let (content, gate) = FakeContent::new().held();
            content.put(Path::new("/a"), b"x");
            let content = Arc::new(content);
            let (done, ended) = channel();
            let reader = Arc::clone(&content);
            let handle = thread::spawn(move || {
                let _ = done.send(reader.read_head(Path::new("/a"), 10));
            });
            assert!(ended.try_recv().is_err());
            gate.open();
            assert_eq!(ended.recv().unwrap(), Ok(Head { bytes: b"x".to_vec(), whole: true }));
            handle.join().unwrap();
        }
    }
}
