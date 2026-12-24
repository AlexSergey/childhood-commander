//! What the fake content holds: files, folders and links by path, each with its facts.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use commander_core::{ContentError, EntryKind, FileFacts, FileStamp, Timestamp, parts_below};

/// How many links one path may lead through, as on macOS: more is a loop.
const MOST_LINKS: usize = 32;

const NANOS: i128 = 1_000_000_000;

#[derive(Clone, Debug)]
pub(super) enum Content {
    File(Vec<u8>),
    Folder,
    Link(PathBuf),
}

impl Content {
    fn size(&self) -> u64 {
        let size = match self {
            Self::File(bytes) => bytes.len(),
            Self::Folder => 0,
            Self::Link(target) => target.as_os_str().len(),
        };
        u64::try_from(size).unwrap_or(u64::MAX)
    }
}

#[derive(Debug)]
pub(super) struct Item {
    content: Content,
    pub(super) facts: FileFacts,
    /// Why its bytes cannot be read, whatever its facts say.
    unreadable: Option<ContentError>,
}

impl Item {
    /// The bytes of a file; `None` for a folder or a link.
    pub(super) fn bytes(&self) -> Option<&[u8]> {
        match &self.content {
            Content::File(bytes) => Some(bytes),
            Content::Folder | Content::Link(_) => None,
        }
    }

    /// The bytes as a read gets them: the error its reads fail with, `NotAFile` for a folder or a link.
    pub(super) fn read(&self) -> Result<&[u8], ContentError> {
        match self.unreadable {
            Some(error) => Err(error),
            None => self.bytes().ok_or(ContentError::NotAFile),
        }
    }
}

/// The items by path, and the last number given to a stamp.
#[derive(Debug, Default)]
pub(super) struct Items {
    by_path: BTreeMap<PathBuf, Result<Item, ContentError>>,
    stamps: u32,
}

impl Items {
    /// A new item at `path`, with a new inode and time.
    pub(super) fn put(&mut self, path: &Path, content: Content) {
        let number = self.next_number();
        let (kind, mode, link_to) = match &content {
            Content::File(_) => (EntryKind::File, 0o644, None),
            Content::Folder => (EntryKind::Folder, 0o755, None),
            Content::Link(target) => (EntryKind::Link, 0o755, Some(target.clone())),
        };
        let at = Some(Timestamp::from_secs(u64::from(number)));
        let facts = FileFacts {
            kind,
            stamp: FileStamp {
                device: 1,
                inode: u64::from(number),
                size: content.size(),
                modified_ns: i128::from(number) * NANOS,
            },
            created: at,
            modified: at,
            mode,
            owner: "user".to_owned(),
            group: "staff".to_owned(),
            link_to,
            in_the_cloud: false,
        };
        self.by_path.insert(path.to_path_buf(), Ok(Item { content, facts, unreadable: None }));
    }

    /// Adds `bytes` to the file at `path`: another size and time, the same inode.
    pub(super) fn grow(&mut self, path: &Path, bytes: &[u8]) {
        let number = self.next_number();
        if let Some(Ok(item)) = self.by_path.get_mut(path)
            && let Content::File(there) = &mut item.content
        {
            there.extend_from_slice(bytes);
            item.facts.stamp.size = item.content.size();
            item.facts.stamp.modified_ns = i128::from(number) * NANOS;
            item.facts.modified = Some(Timestamp::from_secs(u64::from(number)));
        }
    }

    /// The facts of the item at `path`, changed; its size stays its content's.
    pub(super) fn change(&mut self, path: &Path, change: impl FnOnce(&mut FileFacts)) {
        if let Some(Ok(item)) = self.by_path.get_mut(path) {
            change(&mut item.facts);
            item.facts.stamp.size = item.content.size();
        }
    }

    pub(super) fn fail(&mut self, path: &Path, error: ContentError) {
        self.by_path.insert(path.to_path_buf(), Err(error));
    }

    pub(super) fn fail_reads(&mut self, path: &Path, error: ContentError) {
        if let Some(Ok(item)) = self.by_path.get_mut(path) {
            item.unreadable = Some(error);
        }
    }

    /// The item at `path`: a link in the middle is followed, one at the end is the item itself.
    pub(super) fn at(&self, path: &Path) -> Result<&Item, ContentError> {
        self.item(&self.walk(path, false)?)
    }

    /// `path` with every link resolved; `NotFound` unless something is there or below it.
    pub(super) fn resolve(&self, path: &Path) -> Result<PathBuf, ContentError> {
        let resolved = self.walk(path, true)?;
        let holds_items = |folder: &Path| self.by_path.keys().any(|there| there.starts_with(folder));
        match self.by_path.get(&resolved) {
            Some(Err(error)) => Err(*error),
            None if !holds_items(&resolved) => Err(ContentError::NotFound),
            Some(Ok(_)) | None => Ok(resolved),
        }
    }

    /// Whether the folder `root`, the file `inside` it or a folder between them is not on this Mac.
    pub(super) fn is_in_the_cloud_below(&self, root: &Path, inside: &Path) -> bool {
        let path = root.join(inside);
        let mut from_the_root = path.ancestors().take_while(|above| above.starts_with(root));
        from_the_root.any(|above| self.item(above).is_ok_and(|item| item.facts.in_the_cloud))
    }

    /// The item `inside` below the folder `root`, no link followed at any part of either.
    pub(super) fn below(&self, root: &Path, inside: &Path) -> Result<&Item, ContentError> {
        let parts = parts_below(inside)?;
        if root.ancestors().any(|above| self.item(above).is_ok_and(|item| matches!(item.content, Content::Link(_)))) {
            return Err(ContentError::Outside);
        }
        let mut at = root.to_path_buf();
        for part in parts {
            match self.item(&at) {
                Ok(item) => match &item.content {
                    Content::Folder => {}
                    Content::File(_) => return Err(ContentError::NotFound),
                    Content::Link(_) => return Err(ContentError::Outside),
                },
                // A folder nobody made: what is below it may be there.
                Err(ContentError::NotFound) => {}
                Err(error) => return Err(error),
            }
            at.push(part);
        }
        let item = self.item(&at)?;
        if matches!(item.content, Content::Link(_)) { Err(ContentError::Outside) } else { Ok(item) }
    }

    fn item(&self, path: &Path) -> Result<&Item, ContentError> {
        self.by_path.get(path).ok_or(ContentError::NotFound)?.as_ref().map_err(|error| *error)
    }

    /// `path` with the links on it followed, the last part's only when `last_too`; a loop is `NotFound`.
    fn walk(&self, path: &Path, last_too: bool) -> Result<PathBuf, ContentError> {
        let mut at = PathBuf::new();
        let mut left = path.to_path_buf();
        let mut links = 0;
        loop {
            let mut parts = left.components();
            let Some(part) = parts.next() else { return Ok(at) };
            let rest = parts.as_path().to_path_buf();
            if part == Component::ParentDir {
                at.pop();
            } else {
                at.push(part);
            }
            left = match self.by_path.get(&at) {
                Some(Ok(Item { content: Content::Link(target), .. })) if last_too || rest != Path::new("") => {
                    links += 1;
                    if links > MOST_LINKS {
                        return Err(ContentError::NotFound);
                    }
                    at.pop();
                    // `join` would leave a slash at the end of a link that is the last part.
                    if rest == Path::new("") { target.clone() } else { target.join(rest) }
                }
                _ => rest,
            };
        }
    }

    fn next_number(&mut self) -> u32 {
        self.stamps += 1;
        self.stamps
    }
}
