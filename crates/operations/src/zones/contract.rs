//! One contract for the two sides of a run: the same acts on the same small tree, once on the Mac's disk and once on a
//! zone in memory, answer the same and leave the same.

use std::fs::{self, File, FileTimes};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use commander_core::{
    ByteSize, CancelToken, EntryKind, Leftover, NewFile, NullTrace, Placing, RunTrace, Timestamp, WriteFailure,
    ZoneError, ZoneFiles, ZoneItem, ZoneKey, ZoneKind, ZonePlace,
};
use commander_testing::{FakeCopier, FakeTrash, FakeVolumes, MemoryNode, MemoryZoneFiles, apfs_volume};

use super::disk_files::DiskFiles;
use crate::deletion::{remove_in_zone, rename_in_zone, swap_in_zone};
use crate::test_sandbox::{TestSandbox, test_sandbox};
use crate::zone_reach::{ZoneAdmitted, ZoneSide};
use crate::{DiskCopier, DiskPorts, Reach, ZoneReach, ZoneRule};

/// The files of the tree, by their paths in it; `empty` is a folder beside them.
const FILES: [(&str, &str); 3] = [("a.txt", "aaa"), ("b.txt", "bb"), ("full/in.txt", "in")];
/// The date of each of them.
const DATE: u64 = 1_600_000_000;
/// The date of a file a row writes.
const WRITTEN: u64 = 1_500_000_000;

/// The tree on one side.
struct Tree {
    side: ZoneSide,
    reach: ZoneReach,
    root: PathBuf,
    _sandbox: TestSandbox,
}

fn on_the_disk() -> Tree {
    let sandbox = test_sandbox();
    let root = sandbox.path("home/zone");
    fs::create_dir_all(root.join("empty")).unwrap();
    fs::create_dir(root.join("full")).unwrap();
    for (path, text) in FILES {
        fs::write(root.join(path), text).unwrap();
        let date = FileTimes::new().set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(DATE));
        File::options().write(true).open(root.join(path)).unwrap().set_times(date).unwrap();
    }
    let ports = DiskPorts {
        trash: Arc::new(FakeTrash::new()),
        copier: Arc::new(FakeCopier::new(Arc::new(DiskCopier))),
        volumes: Arc::new(FakeVolumes::new().with(sandbox.root.path(), apfs_volume(1))),
        trace: Arc::new(NullTrace),
    };
    let reach = Reach::Sandbox(sandbox.root.clone());
    let files = DiskFiles::new(reach, Arc::new(ports), root.clone());
    tree(Arc::new(files), ZoneKind::StartupDisk, root, sandbox)
}

fn in_memory() -> Tree {
    let files = MemoryZoneFiles::new(&[]).with_node("/zone/empty", MemoryNode::Folder).with_facts(|facts| {
        facts.placing = Placing::Swap;
        facts.limits = apfs_volume(1).limits;
    });
    let files = FILES.iter().fold(files, |files, (path, text)| {
        let modified = Some(Timestamp::from_secs(DATE));
        let node = MemoryNode::File { bytes: text.as_bytes().to_vec(), modified, protected: None };
        files.with_node(&format!("/zone/{path}"), node)
    });
    tree(Arc::new(files), ZoneKind::Phone, PathBuf::from("/zone"), test_sandbox())
}

fn tree(files: Arc<dyn ZoneFiles>, kind: ZoneKind, root: PathBuf, sandbox: TestSandbox) -> Tree {
    let place = ZonePlace { key: ZoneKey::new("zone"), kind, name: "zone".to_owned() };
    let reach = ZoneReach::new(Reach::Sandbox(sandbox.root.clone()), ZoneRule::Only(Arc::new(|_| true)));
    Tree { side: ZoneSide { place, files }, reach, root, _sandbox: sandbox }
}

/// A source whose every read gives one of these, the first one first.
struct Pieces(Vec<&'static str>);

impl Read for Pieces {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if self.0.is_empty() {
            return Ok(0);
        }
        self.0.remove(0).as_bytes().read(into)
    }
}

impl Tree {
    fn files(&self) -> &dyn ZoneFiles {
        self.side.files.as_ref()
    }

    fn look(&self, path: &str) -> ZoneItem {
        self.files().look(&self.root.join(path), &CancelToken::new()).unwrap().unwrap()
    }

    /// What is at `path` now, admitted.
    fn item(&self, path: &str) -> ZoneAdmitted {
        self.reach.admit_item(&self.side, &self.look(path)).ok().unwrap()
    }

    fn new_path(&self, path: &str) -> ZoneAdmitted {
        self.reach.admit_new(&self.side, &self.root.join(path)).ok().unwrap()
    }

    /// Writes `pieces` as the file `path` of `size` bytes; `cancel` is cancelled once `cancel_after` bytes are written.
    fn write(&self, path: &str, size: u64, pieces: &[&'static str], cancel_after: Option<u64>) -> String {
        let cancel = CancelToken::new();
        let mut total = 0;
        if cancel_after == Some(0) {
            cancel.cancel();
        }
        let new = NewFile { size: ByteSize::new(size), modified: Some(Timestamp::from_secs(WRITTEN)) };
        let written = &mut |bytes| {
            total += bytes;
            if cancel_after == Some(total) {
                cancel.cancel();
            }
        };
        let done = self.files().write_new(&self.root.join(path), &new, &mut Pieces(pieces.to_vec()), &cancel, written);
        match done {
            Ok(item) => format!("{}, told {total}", self.said(Ok(item))),
            Err(WriteFailure { error, left }) => {
                let left = match left {
                    Leftover::Nothing => "nothing".to_owned(),
                    Leftover::Item(item) => self.named(&item),
                    Leftover::Unknown => "unknown".to_owned(),
                };
                format!("{error:?}, left {left}")
            }
        }
    }

    /// Another item under the name `path`.
    fn replace(&self, path: &str) {
        remove_in_zone(&RunTrace::off(), &self.item(path)).unwrap();
        assert_eq!(self.write(path, 3, &["new"], None), format!("File {path} 3 @{WRITTEN}, told 3"));
    }

    fn named(&self, item: &ZoneItem) -> String {
        let path = item.path.strip_prefix(&self.root).unwrap().display();
        format!("{:?} {path} {}", item.kind, item.size.get())
    }

    /// An answer without its id; a folder's date is its volume's own matter.
    fn said(&self, answer: Result<ZoneItem, ZoneError>) -> String {
        match answer {
            Ok(item) if item.kind == EntryKind::File => {
                format!("{} @{}", self.named(&item), item.modified.map_or(0, Timestamp::secs))
            }
            Ok(item) => self.named(&item),
            Err(error) => format!("{error:?}"),
        }
    }

    fn read(&self, path: &str) -> String {
        let cancel = CancelToken::new();
        let mut text = String::new();
        self.files().open(&self.look(path), &cancel).unwrap().read_to_string(&mut text).unwrap();
        text
    }

    /// All there is, in the order of its paths, each file with its text.
    fn all(&self) -> Vec<String> {
        let mut lines = Vec::new();
        self.list(&self.files().look(&self.root, &CancelToken::new()).unwrap().unwrap(), &mut lines);
        lines.sort();
        lines
    }

    fn list(&self, folder: &ZoneItem, lines: &mut Vec<String>) {
        for item in self.files().children(folder, &CancelToken::new()).unwrap() {
            let path = item.path.strip_prefix(&self.root).unwrap().to_str().unwrap().to_owned();
            if item.kind == EntryKind::Folder {
                lines.push(format!("{path}/"));
                self.list(&item, lines);
            } else if item.size.get() == 0 {
                // In memory an entry that no byte came for has no file to open.
                lines.push(format!("{path}="));
            } else {
                lines.push(format!("{path}={}", self.read(&path)));
            }
        }
    }
}

const UNTOUCHED: &[&str] = &["a.txt=aaa", "b.txt=bb", "empty/", "full/", "full/in.txt=in"];

/// One row: its name, its acts, what they answer and what is there at the end.
type Row = (&'static str, fn(&Tree) -> Vec<String>, &'static [&'static str], &'static [&'static str]);

fn both_sides_keep(rows: &[Row]) {
    for (name, acts, answers, left) in rows {
        for (side, tree) in [("disk", on_the_disk()), ("memory", in_memory())] {
            assert_eq!(acts(&tree), *answers, "{name}: the answers of the {side}");
            assert_eq!(tree.all(), *left, "{name}: the tree of the {side}");
        }
    }
}

fn unit(tree: &Tree, answer: Result<(), ZoneError>, path: &str) -> String {
    match answer {
        Ok(()) => format!(
            "done, {path}: {}",
            tree.files()
                .look(&tree.root.join(path), &CancelToken::new())
                .unwrap()
                .map_or("gone".to_owned(), |item| tree.named(&item))
        ),
        Err(error) => format!("{error:?}"),
    }
}

mod negative {
    use super::*;

    #[test]
    fn both_sides_refuse_the_same() {
        both_sides_keep(&[
            (
                "a write onto a taken name",
                |tree| ["a.txt", "A.TXT", "empty", "Empty"].map(|path| tree.write(path, 3, &["new"], None)).to_vec(),
                &["Exists, left nothing"; 4],
                UNTOUCHED,
            ),
            (
                "a folder onto a taken name",
                |tree| {
                    let made = |path| tree.said(tree.files().make_folder(&tree.root.join(path)));
                    ["a.txt", "A.TXT", "empty", "Empty"].map(made).to_vec()
                },
                &["Exists"; 4],
                UNTOUCHED,
            ),
            (
                "a rename onto a taken name",
                |tree| {
                    let renamed =
                        |to| tree.said(rename_in_zone(&RunTrace::off(), &tree.item("a.txt"), &tree.new_path(to)));
                    ["b.txt", "B.TXT", "empty", "Empty"].map(renamed).to_vec()
                },
                &["Exists"; 4],
                UNTOUCHED,
            ),
            (
                "a write whose source ends early",
                |tree| vec![tree.write("new.txt", 6, &["four"], None)],
                &["Changed, left File new.txt 4"],
                &["a.txt=aaa", "b.txt=bb", "empty/", "full/", "full/in.txt=in", "new.txt=four"],
            ),
            (
                "a write cancelled before its first block",
                |tree| vec![tree.write("new.txt", 4, &["four"], Some(0))],
                &["Cancelled, left File new.txt 0"],
                &["a.txt=aaa", "b.txt=bb", "empty/", "full/", "full/in.txt=in", "new.txt="],
            ),
            (
                "a write cancelled between two blocks",
                |tree| vec![tree.write("new.txt", 4, &["in", "to"], Some(2))],
                &["Cancelled, left File new.txt 2"],
                &["a.txt=aaa", "b.txt=bb", "empty/", "full/", "full/in.txt=in", "new.txt=in"],
            ),
            (
                "the removal of a folder with something in it",
                |tree| vec![unit(tree, remove_in_zone(&RunTrace::off(), &tree.item("full")), "full")],
                &["NotEmpty"],
                UNTOUCHED,
            ),
            (
                "the removal of an item that is gone",
                |tree| {
                    let item = tree.item("a.txt");
                    remove_in_zone(&RunTrace::off(), &tree.item("a.txt")).unwrap();
                    vec![unit(tree, remove_in_zone(&RunTrace::off(), &item), "a.txt")]
                },
                &["NotFound"],
                &["b.txt=bb", "empty/", "full/", "full/in.txt=in"],
            ),
            (
                "the removal of an item replaced since",
                |tree| {
                    let item = tree.item("a.txt");
                    tree.replace("a.txt");
                    vec![unit(tree, remove_in_zone(&RunTrace::off(), &item), "a.txt")]
                },
                &["Changed"],
                &["a.txt=new", "b.txt=bb", "empty/", "full/", "full/in.txt=in"],
            ),
            (
                "a rename of an item replaced since",
                |tree| {
                    let item = tree.item("a.txt");
                    tree.replace("a.txt");
                    vec![tree.said(rename_in_zone(&RunTrace::off(), &item, &tree.new_path("c.txt")))]
                },
                &["Changed"],
                &["a.txt=new", "b.txt=bb", "empty/", "full/", "full/in.txt=in"],
            ),
            (
                "a swap with an item replaced since",
                |tree| {
                    let (a, b) = (tree.item("a.txt"), tree.item("b.txt"));
                    tree.replace("a.txt");
                    let swaps = [swap_in_zone(&RunTrace::off(), &a, &b), swap_in_zone(&RunTrace::off(), &b, &a)];
                    swaps.map(|swapped| unit(tree, swapped, "a.txt")).to_vec()
                },
                &["Changed", "Changed"],
                &["a.txt=new", "b.txt=bb", "empty/", "full/", "full/in.txt=in"],
            ),
        ]);
    }
}

mod positive {
    use super::*;

    #[test]
    fn both_sides_do_the_same() {
        both_sides_keep(&[
            (
                "a file written and read back",
                |tree| vec![tree.write("empty/new.txt", 8, &["in two", " b"], None), tree.read("empty/new.txt")],
                &["File empty/new.txt 8 @1500000000, told 8", "in two b"],
                &["a.txt=aaa", "b.txt=bb", "empty/", "empty/new.txt=in two b", "full/", "full/in.txt=in"],
            ),
            (
                "an empty file",
                |tree| vec![tree.write("new.txt", 0, &[], None), tree.read("new.txt")],
                &["File new.txt 0 @1500000000, told 0", ""],
                &["a.txt=aaa", "b.txt=bb", "empty/", "full/", "full/in.txt=in", "new.txt="],
            ),
            (
                "a folder",
                |tree| vec![tree.said(tree.files().make_folder(&tree.root.join("full/new")))],
                &["Folder full/new 0"],
                &["a.txt=aaa", "b.txt=bb", "empty/", "full/", "full/in.txt=in", "full/new/"],
            ),
            (
                "a rename",
                |tree| {
                    let renamed =
                        |from, to| tree.said(rename_in_zone(&RunTrace::off(), &tree.item(from), &tree.new_path(to)));
                    vec![renamed("a.txt", "c.txt"), renamed("full", "more")]
                },
                &["File c.txt 3 @1600000000", "Folder more 0"],
                &["b.txt=bb", "c.txt=aaa", "empty/", "more/", "more/in.txt=in"],
            ),
            (
                "a change of case",
                |tree| {
                    let renamed =
                        |from, to| tree.said(rename_in_zone(&RunTrace::off(), &tree.item(from), &tree.new_path(to)));
                    vec![renamed("a.txt", "A.txt"), renamed("full", "Full")]
                },
                &["File A.txt 3 @1600000000", "Folder Full 0"],
                &["A.txt=aaa", "Full/", "Full/in.txt=in", "b.txt=bb", "empty/"],
            ),
            (
                "a removal",
                |tree| vec![unit(tree, remove_in_zone(&RunTrace::off(), &tree.item("a.txt")), "a.txt")],
                &["done, a.txt: gone"],
                &["b.txt=bb", "empty/", "full/", "full/in.txt=in"],
            ),
            (
                "the removal of a folder emptied since it was looked at",
                |tree| {
                    let folder = tree.item("full");
                    remove_in_zone(&RunTrace::off(), &tree.item("full/in.txt")).unwrap();
                    vec![unit(tree, remove_in_zone(&RunTrace::off(), &folder), "full")]
                },
                &["done, full: gone"],
                &["a.txt=aaa", "b.txt=bb", "empty/"],
            ),
            (
                "an item known again after a swap and a rename",
                |tree| {
                    let (a, b) = (tree.look("a.txt"), tree.look("b.txt"));
                    swap_in_zone(&RunTrace::off(), &tree.item("a.txt"), &tree.item("b.txt")).unwrap();
                    rename_in_zone(&RunTrace::off(), &tree.item("b.txt"), &tree.new_path("c.txt")).unwrap();
                    let now = tree.look("c.txt");
                    [&a, &b].map(|before| tree.files().same_place(before, &now).to_string()).to_vec()
                },
                &["true", "false"],
                &["a.txt=bb", "c.txt=aaa", "empty/", "full/", "full/in.txt=in"],
            ),
            (
                "an item looked at under another case of its name",
                |tree| {
                    let same = tree.files().same_place(&tree.look("A.TXT"), &tree.look("a.txt"));
                    vec![same.to_string(), unit(tree, remove_in_zone(&RunTrace::off(), &tree.item("A.TXT")), "a.txt")]
                },
                &["true", "done, a.txt: gone"],
                &["b.txt=bb", "empty/", "full/", "full/in.txt=in"],
            ),
            (
                "a swap",
                |tree| {
                    vec![unit(tree, swap_in_zone(&RunTrace::off(), &tree.item("a.txt"), &tree.item("b.txt")), "b.txt")]
                },
                &["done, b.txt: File b.txt 3"],
                &["a.txt=bb", "b.txt=aaa", "empty/", "full/", "full/in.txt=in"],
            ),
        ]);
    }

    #[test]
    fn a_path_with_nothing_there_is_no_item() {
        for tree in [on_the_disk(), in_memory()] {
            for path in ["none.txt", "none/in.txt", "a.txt/in.txt"] {
                let found = tree.files().look(Path::new(&tree.root.join(path)), &CancelToken::new());
                assert_eq!(found, Ok(None), "{path}");
            }
        }
    }
}
