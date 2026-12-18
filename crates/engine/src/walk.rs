//! The walk below a folder: every folder listed through the zone's source with an explicit stack, links never followed
//! and volumes mounted below it never entered.

use std::path::{Path, PathBuf};

use commander_core::{CancelToken, Entry, EntryKind, FolderSource, ListingSink, SourceError, Tally, ZoneKey};

use crate::readers::Readers;

/// Why a walk ended before its last folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stopped {
    /// It was cancelled through its token.
    Cancelled,
    /// The source is lost (`SourceError::is_of_the_source`): all that was not listed counts as one unreadable folder,
    /// and no other folder of it is to be asked for.
    SourceLost,
}

/// Lists `top` and every folder below it through `source`, with an explicit stack of folders (no recursion), adding
/// each listed entry to `tally` (`Tally::add`); `top` itself is not added (the caller counts its top items). A
/// `Folder` is walked, a `Link` and a folder on another volume (`Entry::other_volume`, met below `top`; `top` itself is
/// walked) counted as themselves and never listed; a folder whose listing fails adds one to `unreadable` and the walk
/// goes on, unless the source itself is lost. `seen` is called after each folder listed or failed. The token is looked
/// at before each folder, once the walk counts as a reader of `zone`, which it is while it lists and no longer;
/// `Err(Stopped::Cancelled)` once it is cancelled (or the source says `Cancelled`).
pub(crate) fn walk(
    source: &dyn FolderSource,
    (readers, zone): (&Readers, &ZoneKey),
    top: &Path,
    cancel: &CancelToken,
    tally: &mut Tally,
    seen: &mut dyn FnMut(&Tally),
) -> Result<(), Stopped> {
    let mut stack = vec![top.to_path_buf()];
    while let Some(folder) = stack.pop() {
        let reading = readers.enter(zone);
        if cancel.is_cancelled() {
            return Err(Stopped::Cancelled);
        }
        let mut sink = Counted { folder: &folder, tally: &mut *tally, stack: &mut stack };
        let listed = source.list(&folder, cancel, &mut sink);
        drop(reading);
        if listed == Err(SourceError::Cancelled) {
            return Err(Stopped::Cancelled);
        }
        if listed.is_err() {
            tally.unreadable = tally.unreadable.saturating_add(1);
        }
        seen(tally);
        if listed.is_err_and(SourceError::is_of_the_source) {
            return Err(Stopped::SourceLost);
        }
    }
    Ok(())
}

/// Adds each page's entries to the tally and pushes each folder below `folder` on the stack, but one on another volume.
struct Counted<'a> {
    folder: &'a Path,
    tally: &'a mut Tally,
    stack: &'a mut Vec<PathBuf>,
}

impl ListingSink for Counted<'_> {
    fn page(&mut self, entries: Vec<Entry>) {
        for entry in entries {
            self.tally.add(entry.kind, entry.size);
            if entry.kind == EntryKind::Folder && !entry.other_volume {
                self.stack.push(self.folder.join(entry.os_name()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use std::sync::LazyLock;

    use commander_core::{ByteSize, CancelToken, Tally, ZoneKey};
    use commander_testing::{FakeFolderSource, Node};

    use super::{Stopped, walk};
    use crate::readers::Readers;

    fn top() -> PathBuf {
        Path::new("/fake").join("top")
    }

    /// Readers of the fake's zone that no act waits for.
    fn reader() -> (&'static Readers, &'static ZoneKey) {
        static READERS: LazyLock<(Readers, ZoneKey)> = LazyLock::new(|| (Readers::default(), ZoneKey::new("/fake")));
        (&READERS.0, &READERS.1)
    }

    fn source(nodes: &[Node<'_>]) -> FakeFolderSource {
        FakeFolderSource::new(Path::new("/fake"), nodes).unwrap()
    }

    /// Walks `top()` on `source` with a fresh tally.
    fn walked(source: &FakeFolderSource) -> (Result<(), Stopped>, Tally) {
        let mut tally = Tally::default();
        let result = walk(source, reader(), &top(), &CancelToken::new(), &mut tally, &mut |_| {});
        (result, tally)
    }

    mod negative {
        use super::*;

        #[test]
        fn a_link_to_a_folder_is_counted_as_itself_and_never_followed() {
            let source = source(&[Node::File("top/a.txt", 10), Node::File("other/big.bin", 1000)])
                .with_link_to_folder("top/out", "other");

            let (result, tally) = walked(&source);

            assert_eq!(result, Ok(()));
            assert_eq!(tally, Tally { files: 1, links: 1, folders: 0, bytes: ByteSize::new(10 + 5), unreadable: 0 });
        }

        #[test]
        fn a_mount_point_below_the_top_is_counted_as_one_folder_and_never_listed() {
            let source = source(&[Node::File("top/a.txt", 10), Node::File("top/disk/big.bin", 1000)])
                .with_mount_point("top/disk");

            let (result, tally) = walked(&source);

            assert_eq!(result, Ok(()));
            assert_eq!(source.listings(), 1);
            assert_eq!(tally, Tally { files: 1, folders: 1, links: 0, bytes: ByteSize::new(10), unreadable: 0 });
        }

        #[test]
        fn an_unreadable_folder_is_counted_and_the_walk_goes_on() {
            let source =
                source(&[Node::Folder("top/locked"), Node::File("top/open/b.txt", 7)]).with_denied(&["top/locked"]);

            let (result, tally) = walked(&source);

            assert_eq!(result, Ok(()));
            assert_eq!((tally.unreadable, tally.bytes, tally.folders), (1, ByteSize::new(7), 2));
        }

        #[test]
        fn an_unreadable_top_counts_one_unreadable_folder() {
            let source = source(&[Node::File("top/a.txt", 1)]).with_denied(&["top"]);

            let (result, tally) = walked(&source);

            assert_eq!(result, Ok(()));
            assert_eq!(tally, Tally { unreadable: 1, ..Tally::default() });
        }

        #[test]
        fn a_source_that_is_lost_is_not_asked_for_the_folders_left() {
            let nodes = [Node::File("top/a/x.txt", 1), Node::File("top/b/y.txt", 2), Node::File("top/c/z.txt", 3)];
            let source = source(&nodes);
            let mut tally = Tally::default();

            let result = walk(&source, reader(), &top(), &CancelToken::new(), &mut tally, &mut |_| source.disappear());

            assert_eq!(result, Err(Stopped::SourceLost));
            assert_eq!((source.listings(), tally.unreadable, tally.folders), (2, 1, 3));
        }

        #[test]
        fn a_cancelled_token_stops_the_walk_before_its_next_folder() {
            let source = source(&[Node::File("top/a/x.txt", 1), Node::File("top/b/y.txt", 2)]);
            let cancel = CancelToken::new();
            let mut tally = Tally::default();

            let result = walk(&source, reader(), &top(), &cancel, &mut tally, &mut |_| cancel.cancel());

            assert_eq!(result, Err(Stopped::Cancelled));
            assert_eq!(source.listings(), 1);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn counts_everything_below_the_top() {
            let source = source(&[
                Node::File("top/a.txt", 1),
                Node::File("top/one/b.txt", 20),
                Node::File("top/one/two/c.txt", 300),
                Node::File("top/one/two/d.txt", 4000),
            ]);

            let (result, tally) = walked(&source);

            assert_eq!(result, Ok(()));
            assert_eq!(tally, Tally { files: 4, folders: 2, links: 0, bytes: ByteSize::new(4321), unreadable: 0 });
        }

        #[test]
        fn seen_follows_each_folder() {
            let source = source(&[Node::File("top/a.txt", 1), Node::File("top/one/b.txt", 20)]);
            let mut seen = Vec::new();
            let mut tally = Tally::default();

            let result =
                walk(&source, reader(), &top(), &CancelToken::new(), &mut tally, &mut |now| seen.push(now.bytes.get()));

            assert_eq!(result, Ok(()));
            assert_eq!(seen, [1, 21]);
        }

        #[test]
        fn a_top_that_is_a_mount_point_is_walked() {
            let source = source(&[Node::File("top/a.txt", 10)]).with_mount_point("top");

            let (result, tally) = walked(&source);

            assert_eq!(result, Ok(()));
            assert_eq!(tally, Tally { files: 1, bytes: ByteSize::new(10), ..Tally::default() });
        }

        #[test]
        fn the_top_itself_is_not_counted() {
            let source = source(&[Node::Folder("top")]);

            let (result, tally) = walked(&source);

            assert_eq!(result, Ok(()));
            assert_eq!(tally, Tally::default());
        }
    }
}
