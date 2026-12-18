//! A folder tree in memory that lists like a real source, slow or vanishing on demand.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use commander_core::{CancelToken, Capabilities, Entry, EntryKind, FolderSource, ListingSink, SourceError, Timestamp};

use crate::fixture_tree::{FixtureError, Node, inside};
use crate::gate::Gate;

/// What the fake source knows about one path.
#[derive(Clone, Copy, Debug)]
struct Record {
    kind: EntryKind,
    size: u64,
    modified: Option<Timestamp>,
    hidden: bool,
    /// A folder at which another volume is mounted.
    mount_point: bool,
}

impl Record {
    fn new(kind: EntryKind, size: u64) -> Self {
        Self { kind, size, modified: None, hidden: false, mount_point: false }
    }
}

/// A folder tree in memory, built from the fixture tree's vocabulary; implements `FolderSource`.
#[derive(Debug)]
pub struct FakeFolderSource {
    root: PathBuf,
    /// Every path under the root, absolute, with what it is, its size, its date and whether it is hidden.
    nodes: BTreeMap<PathBuf, Record>,
    page_size: usize,
    capabilities: Capabilities,
    gate: Option<Arc<Gate>>,
    /// The one folder whose listing waits on its own gate.
    held_folder: Option<(PathBuf, Arc<Gate>)>,
    /// Each link to a folder, with the folder listing the link lists.
    link_targets: BTreeMap<PathBuf, PathBuf>,
    denied: BTreeSet<PathBuf>,
    gone: AtomicBool,
    listings: AtomicUsize,
}

impl FakeFolderSource {
    /// Builds the nodes, in order, under `root` in memory; a path is relative to `root`, and one that
    /// `FixtureTree::build` refuses is refused here too. The parents of a node are folders.
    pub fn new(root: &Path, nodes: &[Node<'_>]) -> Result<Self, FixtureError> {
        let mut tree = BTreeMap::new();
        for node in nodes {
            let (path, kind, size) = match *node {
                Node::Folder(path) => (path, EntryKind::Folder, 0),
                Node::File(path, size) => (path, EntryKind::File, size),
            };
            let full = inside(root, path)?;
            for parent in
                full.ancestors().skip(1).take_while(|ancestor| ancestor.starts_with(root) && *ancestor != root)
            {
                tree.entry(parent.to_path_buf()).or_insert(Record::new(EntryKind::Folder, 0));
            }
            tree.insert(full, Record::new(kind, size));
        }
        Ok(Self {
            root: root.to_path_buf(),
            nodes: tree,
            page_size: usize::MAX,
            capabilities: Capabilities::none(),
            gate: None,
            held_folder: None,
            link_targets: BTreeMap::new(),
            denied: BTreeSet::new(),
            gone: AtomicBool::new(false),
            listings: AtomicUsize::new(0),
        })
    }

    /// Lists the given paths (relative to the root) as `EntryKind::Link`; a path that is not in the tree is added as
    /// a link, one that is not a plain relative path is ignored.
    #[must_use]
    pub fn with_links(mut self, links: &[&str]) -> Self {
        for link in links {
            if let Ok(full) = inside(&self.root, link) {
                let size = self.nodes.get(&full).map_or(0, |record| record.size);
                self.nodes.insert(full, Record::new(EntryKind::Link, size));
            }
        }
        self
    }

    /// Lists `link` (relative to the root) as `EntryKind::Link` whose size is `target`'s length in bytes (a link's own
    /// size, as `lstat` gives it); listing the path `link` lists the children of the folder `target` (relative to the
    /// root): what following the link would find. A path that is not a plain relative path is ignored.
    #[must_use]
    pub fn with_link_to_folder(mut self, link: &str, target: &str) -> Self {
        if let (Ok(full), Ok(folder)) = (inside(&self.root, link), inside(&self.root, target)) {
            let size = u64::try_from(target.len()).unwrap_or(u64::MAX);
            self.nodes.insert(full.clone(), Record::new(EntryKind::Link, size));
            self.link_targets.insert(full, folder);
        }
        self
    }

    /// Lists the folder `folder` (relative to the root) as a folder on another volume (`Entry::other_volume`): a
    /// volume is mounted at it; listing it still lists its children. A path that is not a folder of the tree is ignored.
    #[must_use]
    pub fn with_mount_point(mut self, folder: &str) -> Self {
        if let Ok(full) = inside(&self.root, folder)
            && let Some(record) = self.nodes.get_mut(&full)
            && record.kind == EntryKind::Folder
        {
            record.mount_point = true;
        }
        self
    }

    /// Gives the path (relative to the root) the last change `at`; a path that is not in the tree is ignored.
    #[must_use]
    pub fn with_modified(mut self, path: &str, at: Timestamp) -> Self {
        if let Ok(full) = inside(&self.root, path)
            && let Some(record) = self.nodes.get_mut(&full)
        {
            record.modified = Some(at);
        }
        self
    }

    /// Renames the node at `path` (relative to the root) to the exact bytes `name` in the same folder; a node that is
    /// not in the tree is ignored.
    #[must_use]
    pub fn with_exact(mut self, path: &str, name: &[u8]) -> Self {
        if let Ok(full) = inside(&self.root, path)
            && let Some(record) = self.nodes.remove(&full)
            && let Some(parent) = full.parent()
        {
            let renamed = parent.join(OsString::from_vec(name.to_vec()));
            self.nodes.insert(renamed, record);
        }
        self
    }

    /// Marks the given paths (relative to the root) hidden, as the system's flag does: a name with a leading dot is
    /// hidden anyway. A path that is not in the tree is ignored.
    #[must_use]
    pub fn with_hidden(mut self, paths: &[&str]) -> Self {
        for path in paths {
            if let Ok(full) = inside(&self.root, path)
                && let Some(record) = self.nodes.get_mut(&full)
            {
                record.hidden = true;
            }
        }
        self
    }

    /// Listing any of the given folders (relative to the root) answers `SourceError::PermissionDenied`; a path that
    /// is not a plain relative path is ignored.
    #[must_use]
    pub fn with_denied(mut self, folders: &[&str]) -> Self {
        for folder in folders {
            if let Ok(full) = inside(&self.root, folder) {
                self.denied.insert(full);
            }
        }
        self
    }

    /// Lists in pages of `entries` entries (at least one); the default is one page.
    #[must_use]
    pub fn with_page_size(mut self, entries: usize) -> Self {
        self.page_size = entries.max(1);
        self
    }

    /// Sets what the source can do (the default is nothing).
    #[must_use]
    pub fn with_capabilities(mut self, capabilities: Capabilities) -> Self {
        self.capabilities = capabilities;
        self
    }

    /// The listing waits on the gate (or a cancel) before its first page: a slow source.
    pub fn held(mut self) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        self.gate = Some(Arc::clone(&gate));
        (self, gate)
    }

    /// The listing of `folder` (relative to the root) waits on the gate (or its cancel, then `SourceError::Cancelled`);
    /// every other folder lists at once. A path that is not a plain relative path holds nothing.
    pub fn with_held(mut self, folder: &str) -> (Self, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        if let Ok(full) = inside(&self.root, folder) {
            self.held_folder = Some((full, Arc::clone(&gate)));
        }
        (self, gate)
    }

    /// From now on every listing answers `SourceError::Gone`.
    pub fn disappear(&self) {
        self.gone.store(true, Ordering::SeqCst);
    }

    /// The root the source was built on.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// How many listings were started (to prove a cancelled one is not repeated).
    pub fn listings(&self) -> usize {
        self.listings.load(Ordering::SeqCst)
    }

    fn children(&self, folder: &Path) -> Vec<Entry> {
        self.nodes
            .iter()
            .filter(|(path, _)| path.parent() == Some(folder))
            .filter_map(|(path, record)| {
                let entry = Entry::from_os(path.file_name()?, record.kind, record.size).with_hidden(record.hidden);
                let entry = if record.mount_point { entry.with_other_volume() } else { entry };
                Some(match record.modified {
                    Some(at) => entry.with_modified(at),
                    None => entry,
                })
            })
            .collect()
    }
}

impl FolderSource for FakeFolderSource {
    fn capabilities(&self) -> Capabilities {
        self.capabilities.clone()
    }

    fn list(&self, folder: &Path, cancel: &CancelToken, sink: &mut dyn ListingSink) -> Result<(), SourceError> {
        self.listings.fetch_add(1, Ordering::SeqCst);
        if self.gone.load(Ordering::SeqCst) {
            return Err(SourceError::Gone);
        }
        if let Some(gate) = &self.gate
            && !gate.wait_or_cancel(cancel)
        {
            return Err(SourceError::Cancelled);
        }
        if let Some((held, gate)) = &self.held_folder
            && held == folder
            && !gate.wait_or_cancel(cancel)
        {
            return Err(SourceError::Cancelled);
        }
        if self.denied.contains(folder) {
            return Err(SourceError::PermissionDenied);
        }
        let folder = self.link_targets.get(folder).map_or(folder, PathBuf::as_path);
        if folder != self.root {
            match self.nodes.get(folder) {
                None => return Err(SourceError::NotFound),
                Some(Record { kind: EntryKind::Folder, .. }) => {}
                Some(_) => return Err(SourceError::NotAFolder),
            }
        }
        let entries = self.children(folder);
        for page in entries.chunks(self.page_size) {
            if cancel.is_cancelled() {
                return Err(SourceError::Cancelled);
            }
            sink.page(page.to_vec());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use std::path::Path;

        use commander_core::{CancelToken, Entry, EntryKind, FolderSource, SourceError, Timestamp};

        use crate::{FakeFolderSource, FixtureError, Node};

        fn root() -> &'static Path {
            Path::new("/fake")
        }

        #[test]
        fn a_fake_source_refuses_a_path_outside_its_root() {
            for path in ["/etc/hosts", "a/../../outside", ""] {
                let result = FakeFolderSource::new(root(), &[Node::File(path, 1)]);
                assert!(matches!(result, Err(FixtureError::PathOutsideRoot { .. })), "{path}");
            }
        }

        #[test]
        fn listing_a_missing_folder_is_not_found() {
            let source = FakeFolderSource::new(root(), &[Node::File("a.txt", 1)]).unwrap();
            let mut sink: Vec<Entry> = Vec::new();

            let result = source.list(&root().join("missing"), &CancelToken::new(), &mut sink);

            assert_eq!(result, Err(SourceError::NotFound));
            assert_eq!(sink, []);
        }

        #[test]
        fn listing_a_file_is_not_a_folder() {
            let source = FakeFolderSource::new(root(), &[Node::File("a.txt", 1)]).unwrap();
            let mut sink: Vec<Entry> = Vec::new();

            let result = source.list(&root().join("a.txt"), &CancelToken::new(), &mut sink);

            assert_eq!(result, Err(SourceError::NotAFolder));
        }

        #[test]
        fn a_held_listing_ends_cancelled_when_cancelled() {
            let (source, _gate) = FakeFolderSource::new(root(), &[Node::File("a.txt", 1)]).unwrap().held();
            let cancel = CancelToken::new();
            cancel.cancel();
            let mut sink: Vec<Entry> = Vec::new();

            let result = source.list(root(), &cancel, &mut sink);

            assert_eq!(result, Err(SourceError::Cancelled));
            assert_eq!(sink, []);
            assert_eq!(source.listings(), 1);
        }

        #[test]
        fn a_date_or_flag_for_an_unknown_path_is_ignored() {
            let source = FakeFolderSource::new(root(), &[Node::File("a", 1)])
                .unwrap()
                .with_modified("nope", Timestamp::from_secs(1))
                .with_hidden(&["nope", "/etc"]);
            let mut sink: Vec<Entry> = Vec::new();

            source.list(root(), &CancelToken::new(), &mut sink).unwrap();

            assert_eq!(sink, [Entry::new("a", EntryKind::File, 1)]);
        }

        #[test]
        fn a_vanished_source_answers_gone() {
            let source = FakeFolderSource::new(root(), &[Node::File("a.txt", 1)]).unwrap();
            source.disappear();
            let mut sink: Vec<Entry> = Vec::new();

            let result = source.list(root(), &CancelToken::new(), &mut sink);

            assert_eq!(result, Err(SourceError::Gone));
            assert_eq!(source.listings(), 1);
        }

        #[test]
        fn a_denied_folder_answers_permission_denied_and_its_sibling_lists() {
            let source = FakeFolderSource::new(root(), &[Node::Folder("locked"), Node::Folder("open")])
                .unwrap()
                .with_denied(&["locked", "../outside"]);
            let mut sink: Vec<Entry> = Vec::new();

            let denied = source.list(&root().join("locked"), &CancelToken::new(), &mut sink);

            assert_eq!(denied, Err(SourceError::PermissionDenied));
            assert_eq!(source.list(&root().join("open"), &CancelToken::new(), &mut sink), Ok(()));
        }

        #[test]
        fn a_mount_point_that_is_a_file_or_not_in_the_tree_is_ignored() {
            let source = FakeFolderSource::new(root(), &[Node::File("a.txt", 1), Node::Folder("b")])
                .unwrap()
                .with_mount_point("a.txt")
                .with_mount_point("missing");
            let mut sink: Vec<Entry> = Vec::new();

            source.list(root(), &CancelToken::new(), &mut sink).unwrap();

            assert!(sink.iter().all(|entry| !entry.other_volume));
        }
    }

    mod positive {
        use std::os::unix::ffi::OsStrExt;
        use std::path::Path;

        use commander_core::{
            CancelToken, Capabilities, Capability, Entry, EntryKind, FolderSource, ListingSink, SourceError, Timestamp,
        };

        use crate::{FakeFolderSource, Node};

        fn root() -> &'static Path {
            Path::new("/fake")
        }

        struct Pages(Vec<usize>);

        impl ListingSink for Pages {
            fn page(&mut self, entries: Vec<Entry>) {
                self.0.push(entries.len());
            }
        }

        #[test]
        fn with_exact_lists_the_exact_name() {
            let source = FakeFolderSource::new(root(), &[Node::File("a", 1)]).unwrap().with_exact("a", b"bad\xff");
            let mut listed: Vec<Entry> = Vec::new();

            source.list(root(), &CancelToken::new(), &mut listed).unwrap();

            assert_eq!(listed.len(), 1);
            assert_eq!(listed[0].os_name(), std::ffi::OsStr::from_bytes(b"bad\xff"));
            assert!(listed[0].name.contains('\u{FFFD}'));
        }

        #[test]
        fn lists_a_folder_in_pages_of_the_given_size() {
            let nodes = [Node::File("a", 1), Node::File("b", 2), Node::File("c", 3), Node::Folder("d")];
            let source = FakeFolderSource::new(root(), &nodes).unwrap().with_page_size(3);
            let mut pages = Pages(Vec::new());

            source.list(root(), &CancelToken::new(), &mut pages).unwrap();

            assert_eq!(pages.0, [3, 1]);
        }

        #[test]
        fn lists_one_page_by_default_and_the_parents_as_folders() {
            let source = FakeFolderSource::new(root(), &[Node::File("docs/notes/a.txt", 5)]).unwrap();
            let mut pages = Pages(Vec::new());
            source.list(root(), &CancelToken::new(), &mut pages).unwrap();
            let mut inner: Vec<Entry> = Vec::new();
            source.list(&root().join("docs/notes"), &CancelToken::new(), &mut inner).unwrap();

            assert_eq!(pages.0, [1]);
            assert_eq!(inner, [Entry::new("a.txt", EntryKind::File, 5)]);
        }

        #[test]
        fn lists_links_as_links() {
            let source = FakeFolderSource::new(root(), &[Node::File("a", 1), Node::File("b", 2)])
                .unwrap()
                .with_links(&["b", "c"])
                .with_capabilities(Capabilities::new(&[Capability::Trash]));
            let mut sink: Vec<Entry> = Vec::new();

            source.list(root(), &CancelToken::new(), &mut sink).unwrap();

            let kinds: Vec<(&str, EntryKind)> = sink.iter().map(|entry| (entry.name.as_str(), entry.kind)).collect();
            assert_eq!(kinds, [("a", EntryKind::File), ("b", EntryKind::Link), ("c", EntryKind::Link)]);
            assert!(source.capabilities().has(Capability::Trash));
        }

        #[test]
        fn a_mount_point_lists_as_another_volume_and_lists_its_children() {
            let source = FakeFolderSource::new(root(), &[Node::File("disk/a.txt", 3), Node::Folder("plain")])
                .unwrap()
                .with_mount_point("disk");
            let mut top: Vec<Entry> = Vec::new();
            let mut inside: Vec<Entry> = Vec::new();

            source.list(root(), &CancelToken::new(), &mut top).unwrap();
            source.list(&root().join("disk"), &CancelToken::new(), &mut inside).unwrap();

            let marked: Vec<(&str, bool)> = top.iter().map(|entry| (entry.name.as_str(), entry.other_volume)).collect();
            assert_eq!(marked, [("disk", true), ("plain", false)]);
            assert_eq!(inside, [Entry::new("a.txt", EntryKind::File, 3)]);
        }

        #[test]
        fn lists_the_date_and_the_hidden_flag_that_were_set() {
            let source = FakeFolderSource::new(root(), &[Node::File("a", 1), Node::File("b", 2)])
                .unwrap()
                .with_modified("a", Timestamp::from_secs(5))
                .with_hidden(&["b"]);
            let mut sink: Vec<Entry> = Vec::new();

            source.list(root(), &CancelToken::new(), &mut sink).unwrap();

            assert_eq!(sink[0].modified, Some(Timestamp::from_secs(5)));
            assert_eq!((sink[0].hidden, sink[1].hidden, sink[1].modified), (false, true, None));
        }

        #[test]
        fn a_link_to_a_folder_lists_as_a_link_and_lists_its_target() {
            let source = FakeFolderSource::new(root(), &[Node::File("home/docs/a.txt", 3), Node::Folder("docs")])
                .unwrap()
                .with_link_to_folder("docs/out", "home/docs");
            let mut listed: Vec<Entry> = Vec::new();
            source.list(&root().join("docs"), &CancelToken::new(), &mut listed).unwrap();
            let mut followed: Vec<Entry> = Vec::new();
            source.list(&root().join("docs/out"), &CancelToken::new(), &mut followed).unwrap();

            assert_eq!(listed, [Entry::new("out", EntryKind::Link, 9)]);
            assert_eq!(followed, [Entry::new("a.txt", EntryKind::File, 3)]);
        }

        #[test]
        fn a_held_folder_waits_and_the_others_do_not() {
            let (source, gate) = FakeFolderSource::new(root(), &[Node::File("slow/a", 1), Node::File("fast/b", 2)])
                .unwrap()
                .with_held("slow");
            let mut fast: Vec<Entry> = Vec::new();
            source.list(&root().join("fast"), &CancelToken::new(), &mut fast).unwrap();
            let cancelled = CancelToken::new();
            cancelled.cancel();
            let mut nothing: Vec<Entry> = Vec::new();
            let refused = source.list(&root().join("slow"), &cancelled, &mut nothing);
            gate.open();
            let mut slow: Vec<Entry> = Vec::new();
            source.list(&root().join("slow"), &CancelToken::new(), &mut slow).unwrap();

            assert_eq!(fast, [Entry::new("b", EntryKind::File, 2)]);
            assert_eq!((refused, nothing), (Err(SourceError::Cancelled), Vec::new()));
            assert_eq!(slow, [Entry::new("a", EntryKind::File, 1)]);
        }

        #[test]
        fn a_held_listing_runs_when_the_gate_opens() {
            let (source, gate) = FakeFolderSource::new(root(), &[Node::File("a", 1)]).unwrap().held();
            gate.open();
            let mut sink: Vec<Entry> = Vec::new();

            let result = source.list(root(), &CancelToken::new(), &mut sink);

            assert_eq!(result, Ok(()));
            assert_eq!(sink.len(), 1);
        }
    }
}
