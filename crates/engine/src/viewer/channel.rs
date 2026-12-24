//! The view channel: the bytes of the picture shown, of the one macOS decoded of it, of a picture below the folder of
//! the document shown, or of the page shown, made safe, with the pictures and the styles below its folder; by an
//! address that holds its session's token, and nothing else. A refusal never says why.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt::{self, Write as _};
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_content::{FileKind, HEAD_BYTES, PictureKind, TextEncoding, detect};
use commander_core::{CancelToken, ContentError, EntryKind, FileStamp, InTheCloud, ZoneKey, parts_below};
use commander_html::check_style;

use super::picture::{is_drawn, refusal_of, size_of};
use super::reader::read;
use crate::engine::{Inner, Served};

/// The largest picture the channel gives.
pub(crate) const PICTURE_LIMIT: u64 = 128 * 1024 * 1024;

/// The largest style sheet the channel gives.
pub(crate) const STYLE_LIMIT: u64 = 4 * 1024 * 1024;

/// The media type of a page made safe, which is written in UTF-8.
const PAGE: &str = "text/html; charset=utf-8";

/// The media type of a file named as a style sheet, whatever its bytes are.
const STYLE: &str = "text/css; charset=utf-8";

/// The first part of an address below its token: a file of the session's folder.
pub(super) const FILES: &str = "f";

/// The first part of an address below its token: a picture the engine made, by its number.
const PICTURES: &str = "p";

/// The first part of an address below its token: a link of the page shown, by its number. Nothing is served there.
pub(super) const LINKS: &str = "l";

/// The number of the picture shown.
const SHOWN_PICTURE: u32 = 0;

/// How many digits a token has.
const TOKEN_DIGITS: usize = 32;

/// 32 hex digits from two `RandomState` hashers of the standard library; a new one for each session.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Token(String);

/// What an address asks for of the session `token`.
pub(crate) struct Asked {
    pub(crate) token: String,
    pub(crate) what: What,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum What {
    /// A file below its root.
    File(PathBuf),
    /// The picture of this number that the engine made.
    Picture(u32),
}

/// What a session gives out: the file shown, or the picture made of it, and the picture loaded ahead; no third one. For
/// a document or a page it is what those of its folder may show instead, and nothing is ahead. Its token stays from a
/// picture to the one loaded ahead, whose address the window has by then.
pub(crate) struct Channel {
    token: Token,
    /// `None` after a step, until the file was looked at.
    shown: Option<Given>,
    /// The picture ahead, and its path as the panel lists it.
    next: Option<(PathBuf, Given)>,
    /// Every file name an address was made of: none is made of it again, as the window may hold what it got then.
    named: BTreeSet<PathBuf>,
}

/// One thing given out, and the end of its reads: it comes when this is dropped, or its session ends.
struct Given {
    from: From,
    /// The file it was looked at as; `None` for what is held.
    stamp: Option<FileStamp>,
    cancel: CancelToken,
}

impl Drop for Given {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// Where the bytes come from.
#[derive(Clone)]
enum From {
    /// The folder `root`, resolved: each request reads the file `shown` below it. It is fetched from the cloud only
    /// once the user opened it, not while it is ahead or in the quick view.
    Disk {
        root: PathBuf,
        shown: PathBuf,
        in_the_cloud: InTheCloud,
    },
    /// A phone's file `shown`, held whole: no disk is read.
    Held {
        bytes: Arc<Vec<u8>>,
        shown: PathBuf,
    },
    /// The PNG macOS made of the file, which is not given itself.
    Decoded(Arc<Vec<u8>>),
    /// The folder `root` of a document, resolved: each request reads one file below it, which is given only when its
    /// bytes are a picture the window draws.
    Folder {
        root: PathBuf,
    },
    Page(Arc<ShownPage>),
}

/// A page made safe, as the channel gives it. Its links are written with the token of that channel, so it is nowhere
/// else: the two are kept, replaced and dropped as one. It has no `Debug`: it is the file's content.
pub(super) struct ShownPage {
    pub(super) html: String,
    /// The file it was made of, below its folder: its name in the address. The file itself is never given.
    pub(super) page: PathBuf,
    /// That folder, resolved, whose pictures and styles are given too; `None` for a phone's page.
    pub(super) root: Option<PathBuf>,
    /// `SafePage.links`: where its links to the web lead, by the number each is written with.
    pub(super) links: Vec<String>,
}

/// Prints neither the token nor a path.
impl fmt::Debug for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Channel").finish_non_exhaustive()
    }
}

impl Token {
    #[cfg(test)]
    pub(super) fn as_str(&self) -> &str {
        &self.0
    }

    pub(super) fn new() -> Self {
        let digits = || RandomState::new().build_hasher().finish();
        Self(format!("{:016x}{:016x}", digits(), digits()))
    }

    fn is_well_formed(text: &str) -> bool {
        text.len() == TOKEN_DIGITS && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    }
}

impl Channel {
    /// A channel with a new token; `None` for a name no address can be made of.
    fn new(from: From, stamp: Option<FileStamp>) -> Option<Self> {
        let named = from.name().map(Path::to_path_buf).into_iter().collect();
        let shown = Some(Given { from, stamp, cancel: CancelToken::new() });
        let channel = Self { token: Token::new(), shown, next: None, named };
        channel.address()?;
        Some(channel)
    }

    /// A channel to a phone's file `path`, held as `bytes`.
    pub(super) fn held(bytes: &Arc<Vec<u8>>, path: &Path) -> Option<Self> {
        Self::new(From::Held { bytes: Arc::clone(bytes), shown: path.file_name()?.into() }, None)
    }

    /// A channel to the PNG macOS decoded, and to nothing of the file itself.
    pub(super) fn decoded(png: Vec<u8>) -> Option<Self> {
        Self::new(From::Decoded(Arc::new(png)), None)
    }

    /// A channel to the pictures below `root`, a resolved folder, by the addresses that `address_of` makes of `token`.
    pub(super) fn to_pictures_of(root: PathBuf, token: Token) -> Self {
        let shown = Some(Given { from: From::Folder { root }, stamp: None, cancel: CancelToken::new() });
        Self { token, shown, next: None, named: BTreeSet::new() }
    }

    /// A channel to `page`, whose links were written with `token`. `None` for a name no address can be made of.
    pub(super) fn to_page(page: ShownPage, token: Token) -> Option<Self> {
        let shown = Some(Given { from: From::Page(Arc::new(page)), stamp: None, cancel: CancelToken::new() });
        let channel = Self { token, shown, next: None, named: BTreeSet::new() };
        channel.address()?;
        Some(channel)
    }

    /// The address of what is shown.
    pub(super) fn address(&self) -> Option<String> {
        self.address_of(self.shown.as_ref()?)
    }

    /// The address of the picture loaded ahead.
    pub(super) fn next_address(&self) -> Option<String> {
        self.address_of(&self.next.as_ref()?.1)
    }

    fn address_of(&self, given: &Given) -> Option<String> {
        match &given.from {
            From::Disk { shown, .. } | From::Held { shown, .. } => address_of(&self.token, shown),
            From::Decoded(_) => Some(format!("{ORIGIN}/{}/{PICTURES}/{SHOWN_PICTURE}", self.token.0)),
            From::Page(page) => address_of(&self.token, &page.page),
            From::Folder { .. } => None,
        }
    }

    /// Where the link `number` of the page shown leads; `None` for a number it was not written with.
    pub(super) fn link(&self, number: usize) -> Option<&str> {
        let From::Page(page) = &self.shown.as_ref()?.from else { return None };
        page.links.get(number).map(String::as_str)
    }

    pub(super) fn is_of(&self, token: &str) -> bool {
        self.token.0 == token
    }

    /// Whether both show the same file, whatever their tokens are.
    pub(super) fn gives_what(&self, other: &Self) -> bool {
        self.shown.as_ref().zip(other.shown.as_ref()).is_some_and(|(shown, other)| shown.from.is_same(&other.from))
    }

    /// Gives `ahead` too, the file `path` of the panel, in place of the one ahead before; whether it does: not under a
    /// name an address was made of already.
    pub(super) fn give_next(&mut self, path: PathBuf, mut ahead: Self) -> bool {
        let Some(given) = ahead.shown.take() else { return false };
        let is_new = given.from.name().is_some_and(|name| self.named.insert(name.to_path_buf()));
        if is_new {
            self.next = Some((path, given));
        }
        is_new
    }

    /// The panel's file `path` is shown from now on: the one before is let go. Whether it is the one loaded ahead, whose
    /// reads go on.
    pub(super) fn goes_to(&mut self, path: &Path) -> bool {
        self.shown = None;
        self.next.as_ref().is_some_and(|(next, _)| next == path)
    }

    /// Shows the one loaded ahead, when nothing is shown and a look at it found the very same file, as `found`.
    pub(super) fn shows_next(&mut self, found: &Self) -> bool {
        let is_same = |next: &Given, found: &Given| next.from.is_same(&found.from) && next.stamp == found.stamp;
        let is_next = self.shown.is_none()
            && self.next.as_ref().zip(found.shown.as_ref()).is_some_and(|((_, next), found)| is_same(next, found));
        if is_next && let (Some((_, mut given)), Some(found)) = (self.next.take(), &found.shown) {
            // The same file, which the user went to by now.
            given.from = found.from.clone();
            self.shown = Some(given);
        }
        is_next
    }

    /// Stops every read of what it gives.
    pub(super) fn stop(&self) {
        for given in self.given() {
            given.cancel.cancel();
        }
    }

    fn given(&self) -> impl Iterator<Item = &Given> {
        self.shown.iter().chain(self.next.iter().map(|(_, next)| next))
    }
}

impl From {
    /// The name of the one file in its address; `None` for what the engine made and for a folder's.
    fn name(&self) -> Option<&Path> {
        match self {
            Self::Disk { shown, .. } | Self::Held { shown, .. } => Some(shown),
            Self::Decoded(_) | Self::Folder { .. } | Self::Page(_) => None,
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Disk { root, shown, .. }, Self::Disk { root: other, shown: name, .. }) => {
                root == other && shown == name
            }
            (Self::Held { bytes, shown }, Self::Held { bytes: other, shown: name }) => {
                Arc::ptr_eq(bytes, other) && shown == name
            }
            (Self::Decoded(png), Self::Decoded(other)) => Arc::ptr_eq(png, other),
            // What a document or a page has its addresses by is given for the one that was read with it.
            (Self::Disk { .. } | Self::Held { .. } | Self::Decoded(_) | Self::Folder { .. } | Self::Page(_), _) => {
                false
            }
        }
    }

    /// Whether `what` is what it gives; a file byte for byte: no other case or Unicode form of its name. Of a folder any
    /// file may be asked for: what it is comes from its bytes.
    fn gives(&self, what: &What) -> bool {
        match what {
            What::File(_) if matches!(self, Self::Folder { .. }) => true,
            What::File(inside) if let Self::Page(page) = self => page.root.is_some() || *inside == page.page,
            What::File(inside) => self.name().is_some_and(|name| name.as_os_str() == inside.as_os_str()),
            What::Picture(number) => matches!(self, Self::Decoded(_)) && *number == SHOWN_PICTURE,
        }
    }
}

/// A channel with a new token to the file `path` of the disk `zone`, looked at as `stamp`. Its folder alone is
/// resolved, never its name, and what is there must still be that file: a link or a folder swapped meanwhile leads to
/// no other one. `Changed` when another file, or none, is there by now; `None` when the folder cannot be asked.
pub(super) fn channel_to(
    inner: &Inner,
    zone: &ZoneKey,
    cancel: &CancelToken,
    path: &Path,
    stamp: &FileStamp,
    in_the_cloud: InTheCloud,
) -> Result<Option<Channel>, ContentError> {
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else { return Ok(None) };
    let there = || {
        let root = read(inner, zone, cancel, |content| content.resolve(folder))?;
        let facts = read(inner, zone, cancel, |content| content.facts(&root.join(name)))?;
        Ok((root, facts))
    };
    match there() {
        Ok((root, there)) if there.kind == EntryKind::File && stamp.is_same_file(&there.stamp) => {
            Ok(Channel::new(From::Disk { root, shown: name.into(), in_the_cloud }, Some(*stamp)))
        }
        Ok(_) | Err(ContentError::NotFound) => Err(ContentError::Changed),
        Err(_) => Ok(None),
    }
}

/// The start of every address of the channel.
const ORIGIN: &str = "view://localhost";

/// `view://localhost/<token>/f/<name>`, every byte but `A–Z a–z 0–9 - . _ ~` percent-encoded. `None` for a name that is
/// not UTF-8.
pub(crate) fn address_of(token: &Token, inside: &Path) -> Option<String> {
    let mut address = format!("{ORIGIN}/{}/{FILES}", token.0);
    for part in inside.components() {
        address.push('/');
        for byte in part.as_os_str().to_str()?.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                address.push(char::from(byte));
            } else {
                write!(address, "%{byte:02X}").ok()?;
            }
        }
    }
    Some(address)
}

/// What stands before the number of a link of the page: `view://localhost/<token>/l/`.
pub(super) fn links_at(token: &Token) -> String {
    format!("{ORIGIN}/{}/{LINKS}/", token.0)
}

/// `address` below the token of `page`, an address of the channel: its first part, and the rest as it is written. `None`
/// for one with another token, host or scheme, however alike a web view would take them.
pub(super) fn below_token<'a>(page: &str, address: &'a str) -> Option<(&'a str, &'a str)> {
    let token = page.strip_prefix(ORIGIN)?.strip_prefix('/')?.split('/').next()?;
    address.strip_prefix(ORIGIN)?.strip_prefix('/')?.strip_prefix(token)?.strip_prefix('/')?.split_once('/')
}

/// `Engine::serve`.
pub(crate) fn serve(inner: &Inner, path: &str) -> Served {
    found(inner, path).unwrap_or(Served::NotFound)
}

/// What `path` asks for; `None` for every refusal. The lock is taken twice for a moment, never over the read.
fn found(inner: &Inner, path: &str) -> Option<Served> {
    let asked = read_path(path)?;
    let (from, zone, cancel) = {
        let state = inner.state.lock_lenient();
        let (channel, zone) = state.viewers.channel(&asked.token)?;
        let given = channel.given().find(|given| given.from.gives(&asked.what))?;
        (given.from.clone(), state.zones.info(zone)?.key.clone(), given.cancel.clone())
    };
    let mut is_page = false;
    let (bytes, media) = match &from {
        From::Disk { root, shown, in_the_cloud } => {
            drawn(below(inner, &zone, (root, shown), *in_the_cloud, PICTURE_LIMIT, &cancel)?, shown)?
        }
        From::Folder { root } => {
            let What::File(inside) = &asked.what else { return None };
            drawn(below(inner, &zone, (root, inside), InTheCloud::Refused, PICTURE_LIMIT, &cancel)?, inside)?
        }
        From::Page(page) => {
            let What::File(inside) = &asked.what else { return None };
            is_page = *inside == page.page;
            match &page.root {
                _ if is_page => (page.html.clone().into_bytes(), PAGE),
                Some(root) => beside_page(inner, &zone, root, inside, &cancel)?,
                None => return None,
            }
        }
        From::Held { bytes, shown } => drawn(bytes.to_vec(), shown)?,
        From::Decoded(png) => (png.to_vec(), media_of(FileKind::Picture(PictureKind::Png))?),
    };
    // The session may have ended, or gone on from this file, or read it again, while it was read: said under the lock.
    let state = inner.state.lock_lenient();
    let is_given = !cancel.is_cancelled();
    drop(state);
    is_given.then_some(Served::Found { bytes, media, page: is_page })
}

/// The file `inside` below `root`, whole, unless it is larger than `limit`.
fn below(
    inner: &Inner,
    zone: &ZoneKey,
    (root, inside): (&Path, &Path),
    in_the_cloud: InTheCloud,
    limit: u64,
    cancel: &CancelToken,
) -> Option<Vec<u8>> {
    read(inner, zone, cancel, |content| content.read_below(root, inside, in_the_cloud, limit, cancel)).ok()
}

/// What a page may show of the files below its folder: a picture the window draws, or a style sheet, by its name. So
/// another page is never given as one, and no style sheet with a drawing in it that would not be given itself. As
/// beside a document, nothing is fetched from the cloud for it: the content of a file names these, and the user opened
/// that file alone.
fn beside_page(
    inner: &Inner,
    zone: &ZoneKey,
    root: &Path,
    inside: &Path,
    cancel: &CancelToken,
) -> Option<(Vec<u8>, &'static str)> {
    if inside.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("css")) {
        let bytes = below(inner, zone, (root, inside), InTheCloud::Refused, STYLE_LIMIT, cancel)?;
        return check_style(&text_of_style(&bytes)).then_some((bytes, STYLE));
    }
    drawn(below(inner, zone, (root, inside), InTheCloud::Refused, PICTURE_LIMIT, cancel)?, inside)
}

/// The text of a style sheet as a browser reads it: its mark goes before the `utf-8` of `STYLE`.
fn text_of_style(bytes: &[u8]) -> String {
    let wide = ["UTF-16LE", "UTF-16BE"].into_iter().filter_map(TextEncoding::named);
    let marked = wide.into_iter().find(|encoding| bytes.starts_with(encoding.byte_order_mark()));
    marked.unwrap_or(TextEncoding::UTF_8).decode(bytes)
}

/// The bytes of the file `shown` with their media type, while the window draws them: what is there now may be another
/// file than the one looked at, and gets no further than the first one would.
fn drawn(bytes: Vec<u8>, shown: &Path) -> Option<(Vec<u8>, &'static str)> {
    let kind = kind_of(&bytes, shown);
    let media = media_of(kind)?;
    let is_drawn = is_drawn(kind, size_of(kind, &bytes), u64::try_from(bytes.len()).unwrap_or(u64::MAX));
    (is_drawn && refusal_of(kind, &bytes).is_none()).then_some((bytes, media))
}

fn kind_of(bytes: &[u8], name: &Path) -> FileKind {
    let limit = usize::try_from(HEAD_BYTES).unwrap_or(usize::MAX);
    let head = bytes.get(..limit).unwrap_or(bytes);
    detect(head, head.len() == bytes.len(), &name.to_string_lossy())
}

/// The media type the channel gives a file of `kind` with; `None` for one it does not give.
fn media_of(kind: FileKind) -> Option<&'static str> {
    let FileKind::Picture(kind) = kind else { return None };
    match kind {
        PictureKind::Jpeg => Some("image/jpeg"),
        PictureKind::Png => Some("image/png"),
        PictureKind::Gif => Some("image/gif"),
        PictureKind::WebP => Some("image/webp"),
        PictureKind::Bmp => Some("image/bmp"),
        PictureKind::Svg => Some("image/svg+xml"),
        PictureKind::System => None,
    }
}

/// Pure. `None` for whatever is neither `/<token>/f/<part>/…` with every part a plain name nor `/<token>/p/<n>`.
pub(crate) fn read_path(path: &str) -> Option<Asked> {
    let mut parts = path.strip_prefix('/')?.split('/');
    let token = parts.next().filter(|token| Token::is_well_formed(token))?;
    let what = match parts.next()? {
        FILES => {
            let inside: PathBuf = parts.map(plain_name).collect::<Option<_>>()?;
            // An address that ends at its first part names no file.
            (inside.as_os_str() != OsStr::new("")).then_some(What::File(inside))?
        }
        PICTURES => {
            let number = number_of(parts.next()?)?;
            parts.next().is_none().then_some(What::Picture(number))?
        }
        _ => return None,
    };
    Some(Asked { token: token.to_owned(), what })
}

/// The number `part` writes in the one way there is: digits without a sign or a leading zero.
pub(super) fn number_of(part: &str) -> Option<u32> {
    let number: u32 = part.parse().ok()?;
    (number.to_string() == part).then_some(number)
}

/// The name an address's part stands for, its escapes decoded once; `None` unless it is one plain name.
fn plain_name(part: &str) -> Option<String> {
    let name = decoded(part)?;
    let is_one_part = parts_below(Path::new(&name)).is_ok_and(|parts| parts.len() == 1);
    (is_one_part && !name.contains('\0')).then_some(name)
}

/// `part` with each `%` and its two hex digits as the byte they say; `None` for a broken escape or bytes that are not
/// UTF-8.
fn decoded(part: &str) -> Option<String> {
    let mut left = part.bytes();
    let mut bytes = Vec::with_capacity(part.len());
    while let Some(byte) = left.next() {
        bytes.push(if byte == b'%' { hex(left.next()?)? * 16 + hex(left.next()?)? } else { byte });
    }
    String::from_utf8(bytes).ok()
}

/// The value of one hex digit, of either case.
fn hex(digit: u8) -> Option<u8> {
    char::from(digit).to_digit(16).and_then(|value| u8::try_from(value).ok())
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStrExt;
    use std::path::Component;
    use std::sync::Arc;
    use std::time::Duration;

    use commander_core::{
        ContentError, CoreKey, VIEWER_FAILED_CHANGING, VIEWER_FAILED_GONE, VIEWER_NOTE_CHANGED, ViewerBody, ViewerId,
        ViewerMode, ViewerRequest, ZoneAct, ZoneId, core_text,
    };
    use commander_testing::{FakeContent, Gate, Node};
    use proptest::prelude::*;

    use super::*;
    use crate::testing::{Setup, cursor_on, engine_over_content, home, next_viewer, open_left, open_stick, root};

    const GUARD: Duration = Duration::from_secs(10);

    /// A PNG of 1 x 1 by its header, which is all that is asked of its bytes.
    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x01\0\0\0\x01the shown one";

    /// Another picture, which is never shown: a JPEG of 2 x 2.
    const OTHER: &[u8] = b"\xff\xd8\xff\xc0\x00\x0b\x08\x00\x02\x00\x02\x01\x01\x11\x00another one";

    /// What happens to the file at a path meanwhile.
    type Change = fn(&FakeContent, &Path);

    /// What ends the viewer of a file of a zone.
    type End = fn(&Setup, ZoneId);

    /// A well-formed token of no session.
    const NOBODYS: &str = "0123456789abcdef0123456789abcdef";

    /// An engine whose home holds the files `names`, over `content`.
    fn listed(content: FakeContent, names: &[&str]) -> (Setup, Arc<FakeContent>) {
        let content = Arc::new(content);
        let paths: Vec<String> = names.iter().map(|name| format!("home/{name}")).collect();
        let tree: Vec<Node<'_>> = paths.iter().map(|path| Node::File(path, 1)).collect();
        let setup = engine_over_content(&tree, Arc::clone(&content));
        assert!(setup.engine.wait_idle(GUARD));
        (setup, content)
    }

    /// Opens the left panel's `name` and waits until it is looked at.
    fn open(setup: &Setup, name: &str) -> ViewerId {
        cursor_on(setup, name);
        open_left(setup);
        settled(setup)
    }

    /// Waits until the file shown is looked at; what was told of the one before may still come first.
    fn settled(setup: &Setup) -> ViewerId {
        loop {
            let view = next_viewer(setup).unwrap();
            if view.body != ViewerBody::Opening && setup.engine.snapshot().unwrap().viewer.as_ref() == Some(&view) {
                return view.viewer;
            }
        }
    }

    /// `photo.png` of the home folder, shown, and its address.
    fn shown_photo_over(content: FakeContent) -> (Setup, Arc<FakeContent>, String) {
        content.put(&home().join("photo.png"), PNG);
        let (setup, content) = listed(content, &["photo.png", "second", "style.css"]);
        content.put(&home().join("second"), OTHER);
        content.put(&home().join("style.css"), b"body {}");
        open(&setup, "photo.png");
        let address = address_of(&token(&setup), "photo.png");
        (setup, content, address)
    }

    /// `shown_photo_over`, its address served once: a refusal after it has a reason of its own.
    fn shown_photo() -> (Setup, Arc<FakeContent>, String) {
        let (setup, content, address) = shown_photo_over(FakeContent::new());
        assert_eq!(setup.engine.serve(&address), png());
        (setup, content, address)
    }

    /// `photo.heic` of the home folder, decoded and shown, and its token.
    fn shown_heic() -> (Setup, Arc<FakeContent>, String) {
        let (setup, content) = listed(FakeContent::new(), &["photo.heic", "second"]);
        content.put(&home().join("photo.heic"), b"\0\0\0\x18ftypheic");
        content.put(&home().join("second"), OTHER);
        open(&setup, "photo.heic");
        let token = token(&setup);
        assert!(matches!(setup.engine.serve(&format!("/{token}/p/0")), Served::Found { .. }));
        (setup, content, token)
    }

    fn has_channel(setup: &Setup) -> bool {
        setup.engine.inner().state.lock_lenient().viewers.shown_channel().is_some()
    }

    fn token(setup: &Setup) -> String {
        let state = setup.engine.inner().state.lock_lenient();
        state.viewers.shown_channel().expect("the shown file has a channel").token.0.clone()
    }

    fn address_of(token: &str, inside: &str) -> String {
        format!("/{token}/f/{inside}")
    }

    fn png() -> Served {
        Served::Found { bytes: PNG.to_vec(), media: "image/png", page: false }
    }

    /// Whether `address` is refused before any read. The channel reads on the thread that asks it; the viewer's own
    /// threads may go on reading, as for the lines of a text.
    fn is_refused_unread(setup: &Setup, content: &FakeContent, address: &str) -> bool {
        let before = content.reads_here().len();
        setup.engine.serve(address) == Served::NotFound && content.reads_here().len() == before
    }

    /// The content whose read by the channel waits at the gate; the viewer's own reads do not.
    fn holding_the_channel() -> (FakeContent, Arc<Gate>) {
        let gate = Arc::new(Gate::new());
        let held = Arc::clone(&gate);
        let content = FakeContent::new().before_reads(move |content| {
            if content.reads().last().is_some_and(|read| read.len == PICTURE_LIMIT) {
                held.wait_or_cancel(&CancelToken::new());
            }
        });
        (content, gate)
    }

    /// `photo.png` of the home folder, opened: its bytes said that it is a picture, and the look at its folder waits.
    fn held_at_the_folder() -> (Setup, Arc<FakeContent>, Arc<Gate>) {
        let (content, gate) = FakeContent::new().held_at(&home());
        content.put(&home().join("photo.png"), PNG);
        let (setup, content) = listed(content, &["photo.png"]);
        cursor_on(&setup, "photo.png");
        open_left(&setup);
        assert!(gate.wait_until_reached());
        (setup, content, gate)
    }

    /// The parts an address of a well-formed token and `rest` reads as.
    fn parts_of(rest: &str) -> Option<PathBuf> {
        match read_path(&format!("/{NOBODYS}{rest}"))?.what {
            What::File(inside) => Some(inside),
            What::Picture(_) => None,
        }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_malformed_token_is_refused() {
            let short = NOBODYS.replacen('0', "", 1);
            let long = format!("{NOBODYS}0");
            let upper = NOBODYS.to_uppercase();
            let escaped = NOBODYS.replacen('0', "%30", 1);
            let other_letter = NOBODYS.replace('f', "g");
            let other_digit = NOBODYS.replacen("01", "٠", 1);
            for token in ["", "0", &short, &long, &upper, &escaped, &other_letter, &other_digit] {
                assert!(read_path(&address_of(token, "a.png")).is_none(), "{token}");
            }
        }

        #[test]
        fn an_unknown_token_is_refused_and_nothing_is_read() {
            let (setup, content, _) = shown_photo();
            assert!(is_refused_unread(&setup, &content, &address_of(NOBODYS, "photo.png")));
        }

        #[test]
        fn a_closed_viewers_token_is_dead() {
            let (setup, content, address) = shown_photo();

            setup.engine.viewer(ViewerRequest::Close).unwrap();

            assert!(is_refused_unread(&setup, &content, &address));
        }

        #[test]
        fn a_token_that_is_none_is_not_alive() {
            let (setup, _, address) = shown_photo();

            for token in ["", NOBODYS, "photo.png", &address] {
                assert!(!setup.engine.is_token_alive(token), "{token}");
            }
        }

        #[test]
        fn every_end_of_a_token_is_told_after_it() {
            type End = fn(&Setup, ViewerId);
            let ends: [(&str, End); 3] = [
                ("close", |setup, _| setup.engine.viewer(ViewerRequest::Close).unwrap()),
                ("another file", |setup, _| {
                    cursor_on(setup, "second");
                    open_left(setup);
                }),
                ("reload", |setup, viewer| setup.engine.viewer(ViewerRequest::Reload { viewer }).unwrap()),
            ];
            for (name, end) in ends {
                let (setup, _, _) = shown_photo();
                let token = token(&setup);
                assert!(setup.engine.is_token_alive(&token), "{name}");
                setup.events.try_iter().for_each(drop);

                end(&setup, setup.engine.snapshot().unwrap().viewer.unwrap().viewer);
                next_viewer(&setup);

                assert!(!setup.engine.is_token_alive(&token), "{name}");
            }
        }

        #[test]
        fn a_replaced_viewers_token_is_dead() {
            let (setup, content, address) = shown_photo();
            let old = token(&setup);

            open(&setup, "second");

            assert!(is_refused_unread(&setup, &content, &address));
            assert!(is_refused_unread(&setup, &content, &address_of(&old, "second")));
            assert!(is_refused_unread(&setup, &content, &address_of(&token(&setup), "photo.png")));
        }

        #[test]
        fn the_token_dies_with_its_zone() {
            for is_ejected in [false, true] {
                let (setup, content) = listed(FakeContent::new(), &[]);
                content.put(Path::new("/Volumes/STICK/photo.png"), PNG);
                let zone = open_stick(&setup, &[Node::File("photo.png", 1)]);
                open(&setup, "photo.png");
                let address = address_of(&token(&setup), "photo.png");
                assert_eq!(setup.engine.serve(&address), png());

                if is_ejected {
                    setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();
                } else {
                    setup.zones.remove(&ZoneKey::new("/Volumes/STICK"));
                }

                assert_eq!(next_viewer(&setup), None);
                assert!(is_refused_unread(&setup, &content, &address), "ejected: {is_ejected}");
            }
        }

        #[test]
        fn an_unknown_first_part_is_refused() {
            for rest in ["/P/0", "/l/0", "/F/a.png", "/%66/a.png", "/ff/a.png", "/a.png", "/../f/a.png"] {
                assert_eq!(parts_of(rest), None, "{rest}");
            }
        }

        #[test]
        fn the_root_itself_is_refused() {
            for rest in ["", "/", "/f", "/f/"] {
                assert_eq!(parts_of(rest), None, "{rest}");
            }
        }

        #[test]
        fn dots_are_refused_however_written() {
            for dots in [".", "..", "%2e", "%2E%2e", ".%2e", "%2e."] {
                for rest in [format!("/f/{dots}"), format!("/f/{dots}/a.png"), format!("/f/in/{dots}/a.png")] {
                    assert_eq!(parts_of(&rest), None, "{rest}");
                }
            }
        }

        #[test]
        fn an_empty_part_is_refused() {
            for rest in ["/f//a.png", "/f/a.png/", "/f/in//a.png", "//f/a.png", "//"] {
                assert_eq!(parts_of(rest), None, "{rest}");
            }
            for path in ["", "/", "//", &format!("/{}", address_of(NOBODYS, "a")), &format!("{NOBODYS}/f/a")] {
                assert!(read_path(path).is_none(), "{path}");
            }
        }

        #[test]
        fn an_escaped_slash_is_refused() {
            for rest in ["/f/in%2Fa.png", "/f/in%2fa.png", "/f/%2Fetc%2Fhosts", "/f/..%2fa.png", "/f/a.png%2F"] {
                assert_eq!(parts_of(rest), None, "{rest}");
            }
        }

        #[test]
        fn a_nul_is_refused() {
            for rest in ["/f/%00", "/f/a.png%00", "/f/a.png%00.txt", "/f/a.png\0"] {
                assert_eq!(parts_of(rest), None, "{rest:?}");
            }
        }

        #[test]
        fn a_broken_escape_is_refused() {
            for rest in ["/f/%", "/f/a%4", "/f/%zz", "/f/%4z", "/f/%+4", "/f/%é", "/f/%/2e"] {
                assert_eq!(parts_of(rest), None, "{rest}");
            }
        }

        #[test]
        fn an_escape_that_is_not_utf_8_is_refused() {
            for rest in ["/f/%ff", "/f/a%C3", "/f/%C3/%A9", "/f/%ED%A0%80", "/f/%C0%AE%C0%AE"] {
                assert_eq!(parts_of(rest), None, "{rest}");
            }
        }

        #[test]
        fn an_escape_is_decoded_once() {
            assert_eq!(parts_of("/f/%252e%252e"), Some(PathBuf::from("%2e%2e")));
            assert_eq!(parts_of("/f/%252Fetc"), Some(PathBuf::from("%2Fetc")));
            let (setup, content, _) = shown_photo();
            for inside in ["%252e%252e", "%252e%252e%252Fsecond", "photo%252epng"] {
                assert!(is_refused_unread(&setup, &content, &address_of(&token(&setup), inside)), "{inside}");
            }
        }

        #[test]
        fn another_file_of_the_folder_is_refused_unread() {
            let (setup, content, _) = shown_photo();
            for name in ["second", "style.css", "PHOTO.png", "photo", "photo.png ", "missing.png"] {
                let address = address_of(&token(&setup), &name.replace(' ', "%20"));
                assert!(is_refused_unread(&setup, &content, &address), "{name}");
            }
        }

        #[test]
        fn another_unicode_form_of_the_name_is_refused_unread() {
            let (composed, taken_apart) = ("\u{e9}.png", "e\u{301}.png");
            for (shown, other) in [(composed, taken_apart), (taken_apart, composed)] {
                let (setup, content) = listed(FakeContent::new(), &[shown]);
                for name in [shown, other] {
                    content.put(&home().join(name), PNG);
                }
                open(&setup, shown);
                assert_eq!(setup.engine.serve(&address_of(&token(&setup), shown)), png());

                assert!(is_refused_unread(&setup, &content, &address_of(&token(&setup), other)), "{other:?}");
            }
        }

        #[test]
        fn a_file_in_a_folder_below_is_refused_unread() {
            let (setup, content, _) = shown_photo();
            for inside in ["in/photo.png", "photo.png/photo.png"] {
                content.put(&home().join(inside), OTHER);
                assert!(is_refused_unread(&setup, &content, &address_of(&token(&setup), inside)), "{inside}");
            }
        }

        #[test]
        fn a_file_that_became_a_link_is_refused() {
            let (setup, content, address) = shown_photo();
            for target in [home().join("second"), PathBuf::from("second")] {
                content.link(&home().join("photo.png"), &target);
                assert_eq!(setup.engine.serve(&address), Served::NotFound, "{}", target.display());
            }
        }

        #[test]
        fn a_file_that_became_a_link_before_its_folder_was_resolved_is_refused() {
            let (setup, content, gate) = held_at_the_folder();
            content.put(&root().join("secret/photo.png"), OTHER);

            content.link(&home().join("photo.png"), &root().join("secret/photo.png"));
            gate.open();
            settled(&setup);

            assert!(!has_channel(&setup), "neither its target nor itself is given out");
        }

        #[test]
        fn a_file_that_became_no_file_before_its_folder_was_resolved_gives_nothing_out() {
            let changes: [(&str, Change, Option<CoreKey>); 3] = [
                ("a folder", |content, photo| content.folder(photo), None),
                ("nothing", |content, photo| content.fail(photo, ContentError::NotFound), Some(VIEWER_FAILED_GONE)),
                (
                    "a link",
                    |content, photo| content.link(photo, Path::new("/other/photo.png")),
                    Some(VIEWER_FAILED_GONE),
                ),
            ];
            for (name, change, failed) in changes {
                let (setup, content, gate) = held_at_the_folder();
                content.put(Path::new("/other/photo.png"), OTHER);

                change(&content, &home().join("photo.png"));
                gate.open();
                settled(&setup);

                assert!(!has_channel(&setup), "{name}");
                let body = setup.engine.snapshot().unwrap().viewer.unwrap().body;
                let info = ViewerBody::Info { preview: None, quick_look: true };
                let expected = failed.map_or(info, |reason| ViewerBody::Failed { reason: core_text(reason) });
                assert_eq!(body, expected, "{name}");
            }
        }

        #[test]
        fn a_root_that_became_a_link_is_refused() {
            for swapped in [home(), root()] {
                let (setup, content, address) = shown_photo();
                content.put(Path::new("/other/photo.png"), OTHER);
                content.put(Path::new("/other/home/photo.png"), OTHER);

                content.link(&swapped, Path::new("/other"));

                assert_eq!(setup.engine.serve(&address), Served::NotFound, "{}", swapped.display());
            }
        }

        #[test]
        fn a_file_that_cannot_be_read_is_refused() {
            let (setup, content, address) = shown_photo();
            let photo = home().join("photo.png");
            // A pipe is `NotAFile`.
            for error in [ContentError::NotFound, ContentError::PermissionDenied, ContentError::NotAFile] {
                content.fail(&photo, error);
                assert_eq!(setup.engine.serve(&address), Served::NotFound, "{error}");
            }
            content.folder(&photo);
            assert_eq!(setup.engine.serve(&address), Served::NotFound);
        }

        #[test]
        fn a_picture_above_the_limit_is_refused() {
            let (setup, content, address) = shown_photo();
            assert_eq!(content.reads().last().map(|read| read.len), Some(PICTURE_LIMIT));

            content.fail_reads(&home().join("photo.png"), ContentError::TooLarge);

            assert_eq!(setup.engine.serve(&address), Served::NotFound);
        }

        #[test]
        fn bytes_that_are_no_picture_are_refused() {
            let (setup, content, address) = shown_photo();
            let heic = b"\0\0\0\x18ftypheic";
            for bytes in [&b""[..], b"\x89PNG", b"a text", b"<html><img src=x></html>", b"%PDF-1.7", heic] {
                content.replace(&home().join("photo.png"), bytes);
                assert_eq!(setup.engine.serve(&address), Served::NotFound, "{bytes:?}");
            }
        }

        #[test]
        fn a_file_that_changes_again_before_its_folder_is_resolved_is_failed_changing() {
            let photo = home().join("photo.png");
            let content = FakeContent::new().before_resolves(move |content| content.replace(&photo, OTHER));
            content.put(&home().join("photo.png"), PNG);
            let (setup, content) = listed(content, &["photo.png"]);

            open(&setup, "photo.png");

            assert!(!has_channel(&setup));
            let body = setup.engine.snapshot().unwrap().viewer.unwrap().body;
            assert_eq!(body, ViewerBody::Failed { reason: core_text(VIEWER_FAILED_CHANGING) });
            assert_eq!(content.reads().len(), 2, "one look and one more, no loop");
        }

        #[test]
        fn a_file_replaced_by_a_jpeg_whose_size_lies_beyond_what_a_look_reads_is_refused() {
            let (setup, content, address) = shown_photo();
            let profile = [&b"\xff\xe2\xff\xff"[..], &vec![0; 65_533]].concat();
            let frame = b"\xff\xc0\x00\x0b\x08\x00\x20\x00\x30\x01\x01\x11\x00";
            let bytes = [&b"\xff\xd8"[..], &profile.repeat(16), frame].concat();

            content.replace(&home().join("photo.png"), &bytes);

            assert_eq!(setup.engine.serve(&address), Served::NotFound);
        }

        #[test]
        fn a_file_replaced_by_a_huge_picture_is_refused() {
            let (setup, content, address) = shown_photo();
            let huge = [&PNG[..16], &100_001_u32.to_be_bytes(), &100_001_u32.to_be_bytes()].concat();

            content.replace(&home().join("photo.png"), &huge);

            assert_eq!(setup.engine.serve(&address), Served::NotFound);
        }

        #[test]
        fn a_name_that_is_not_utf_8_has_no_address() {
            let name = Path::new(OsStr::from_bytes(b"ph\xffto.png"));

            assert_eq!(super::super::address_of(&Token::new(), name), None);
        }

        #[test]
        fn a_viewer_closed_during_the_read_gets_nothing() {
            let ends: [fn(&Setup, ViewerId); 4] = [
                |setup, _| setup.engine.viewer(ViewerRequest::Close).unwrap(),
                |setup, viewer| setup.engine.viewer(ViewerRequest::Reload { viewer }).unwrap(),
                |setup, _| {
                    cursor_on(setup, "second");
                    open_left(setup);
                },
                |setup, _| setup.engine.shutdown(),
            ];
            for (number, end) in ends.into_iter().enumerate() {
                let (content, gate) = holding_the_channel();
                let (setup, _, address) = shown_photo_over(content);
                let viewer = setup.engine.snapshot().unwrap().viewer.unwrap().viewer;
                let engine = &setup.engine;

                std::thread::scope(|scope| {
                    let asked = scope.spawn(|| engine.serve(&address));
                    assert!(gate.wait_until_reached());
                    end(&setup, viewer);
                    gate.open();
                    assert_eq!(asked.join().unwrap(), Served::NotFound, "end {number}");
                });
            }
        }

        #[test]
        fn the_read_stops_when_its_viewer_ends() {
            let ends: [(&str, End); 5] = [
                ("closed", |setup, _| setup.engine.viewer(ViewerRequest::Close).unwrap()),
                ("another file", |setup, _| {
                    cursor_on(setup, "second");
                    open_left(setup);
                }),
                ("ejected", |setup, zone| setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap()),
                ("gone", |setup, _| {
                    setup.zones.remove(&ZoneKey::new("/Volumes/STICK"));
                    assert_eq!(next_viewer(setup), None);
                }),
                ("quit", |setup, _| setup.engine.shutdown()),
            ];
            for (name, end) in ends {
                let (content, gate) = FakeContent::new().held_after_a_block();
                let (setup, content) = listed(content, &[]);
                let long: Vec<u8> = PNG.iter().copied().chain(std::iter::repeat_n(0, 3 << 20)).collect();
                content.put(Path::new("/Volumes/STICK/photo.png"), &long);
                content.put(Path::new("/Volumes/STICK/second"), OTHER);
                let zone = open_stick(&setup, &[Node::File("photo.png", 1), Node::File("second", 1)]);
                open(&setup, "photo.png");
                let address = address_of(&token(&setup), "photo.png");
                let engine = &setup.engine;

                std::thread::scope(|scope| {
                    let asked = scope.spawn(|| engine.serve(&address));
                    assert!(gate.wait_until_reached());
                    end(&setup, zone);
                    // The gate is closed: only the token lets the read go.
                    let has_stopped = gate.wait_until_left();
                    gate.open();
                    assert_eq!(asked.join().unwrap(), Served::NotFound, "{name}");
                    assert!(has_stopped, "{name}");
                });
            }
        }

        #[test]
        fn a_picture_that_was_not_made_is_refused() {
            let (setup, content, token) = shown_heic();
            for number in ["1", "10", "4294967295"] {
                assert!(is_refused_unread(&setup, &content, &format!("/{token}/p/{number}")), "{number}");
            }
            let (setup, content, _) = shown_photo();
            let drawn_by_the_window = super::token(&setup);
            assert!(is_refused_unread(&setup, &content, &format!("/{drawn_by_the_window}/p/0")));
        }

        #[test]
        fn a_number_written_otherwise_is_refused() {
            let (setup, content, token) = shown_heic();
            for rest in [
                "p",
                "p/",
                "p/00",
                "p/+0",
                "p/-0",
                "p/ 0",
                "p/%30",
                "p/0/",
                "p/0/x",
                "p/0x0",
                "p/99999999999",
                "p/٠",
                "p//0",
            ] {
                assert!(read_path(&format!("/{token}/{rest}")).is_none(), "{rest}");
                assert!(is_refused_unread(&setup, &content, &format!("/{token}/{rest}")), "{rest}");
            }
        }

        #[test]
        fn a_decoded_session_serves_no_file() {
            let (setup, content, token) = shown_heic();
            for name in ["photo.heic", "0", "second"] {
                assert!(is_refused_unread(&setup, &content, &address_of(&token, name)), "{name}");
            }
        }

        #[test]
        fn a_decoded_pictures_token_dies_with_its_viewer() {
            let (setup, content, token) = shown_heic();

            setup.engine.viewer(ViewerRequest::Close).unwrap();

            assert!(is_refused_unread(&setup, &content, &format!("/{token}/p/0")));
        }

        #[test]
        fn a_viewer_of_a_text_serves_nothing() {
            let files: [(&str, &[u8]); 3] = [("a.png", b"a text"), ("b.txt", b"<p>a</p>"), ("d.png", b"")];
            let names = files.map(|(name, _)| name);
            let (setup, content) = listed(FakeContent::new(), &names);
            for (name, bytes) in files {
                content.put(&home().join(name), bytes);
                open(&setup, name);
                assert!(!has_channel(&setup), "{name}");
            }
            content.folder(&home().join("a.png"));
            open(&setup, "a.png");
            assert!(!has_channel(&setup));
        }

        #[test]
        fn a_viewer_of_a_pdf_serves_its_thumbnail_and_nothing_of_the_file() {
            let (setup, content) = listed(FakeContent::new(), &["a.pdf"]);
            content.put(&home().join("a.pdf"), b"%PDF-1.7");
            open(&setup, "a.pdf");
            while !has_channel(&setup) {
                next_viewer(&setup);
            }
            let token = token(&setup);

            assert!(matches!(setup.engine.serve(&format!("/{token}/p/0")), Served::Found { .. }));
            for name in ["a.pdf", "0"] {
                assert!(is_refused_unread(&setup, &content, &address_of(&token, name)), "{name}");
            }
        }

        #[test]
        fn a_picture_that_is_none_any_more_gives_its_channel_up() {
            let (setup, content, address) = shown_photo();
            let viewer = setup.engine.snapshot().unwrap().viewer.unwrap().viewer;
            content.replace(&home().join("photo.png"), b"a text");

            setup.engine.viewer(ViewerRequest::Reload { viewer }).unwrap();
            assert!(!has_channel(&setup), "from the reload on");
            settled(&setup);

            assert!(!has_channel(&setup));
            assert!(is_refused_unread(&setup, &content, &address));
        }

        #[test]
        fn after_shutdown_everything_is_refused() {
            let (setup, content, address) = shown_photo();

            setup.engine.shutdown();

            assert!(is_refused_unread(&setup, &content, &address));
        }

        #[test]
        fn nothing_prints_a_token_or_a_byte() {
            let (setup, _, address) = shown_photo();
            let token = token(&setup);

            let served = format!("{:?}", setup.engine.serve(&address));
            assert_eq!(served, format!("Found {{ bytes: {}, media: \"image/png\", page: false }}", PNG.len()));
            assert_eq!(
                format!("{:?}", setup.engine.inner().state.lock_lenient().viewers.shown_channel().unwrap()),
                "Channel { .. }"
            );
            let state = format!("{:?}", setup.engine.inner().state.lock_lenient().viewers);
            assert!(state.contains("Channel { .. }") && !state.contains(&token), "{state}");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_shown_picture_is_served_with_its_media_type() {
            let pictures: [(&[u8], &str); 6] = [
                (include_bytes!("../../../../fixtures/viewer/pictures/picture.jpg"), "image/jpeg"),
                (include_bytes!("../../../../fixtures/viewer/pictures/picture.png"), "image/png"),
                (include_bytes!("../../../../fixtures/viewer/pictures/picture.gif"), "image/gif"),
                (include_bytes!("../../../../fixtures/viewer/pictures/picture.webp"), "image/webp"),
                (include_bytes!("../../../../fixtures/viewer/pictures/picture.bmp"), "image/bmp"),
                (include_bytes!("../../../../fixtures/viewer/pictures/picture.svg"), "image/svg+xml"),
            ];
            let (setup, content) = listed(FakeContent::new(), &["picture"]);
            for (bytes, media) in pictures {
                content.put(&home().join("picture"), bytes);
                open(&setup, "picture");

                let served = setup.engine.serve(&address_of(&token(&setup), "picture"));

                assert_eq!(served, Served::Found { bytes: bytes.to_vec(), media, page: false }, "{media}");
            }
        }

        #[test]
        fn the_decoded_picture_is_served_as_png() {
            let (setup, content, token) = shown_heic();
            let before = content.reads().len();

            let served = setup.engine.serve(&format!("/{token}/p/0"));

            let Served::Found { bytes, media, page } = served else { unreachable!("nothing is served") };
            assert_eq!((media, page, bytes.starts_with(b"\x89PNG")), ("image/png", false, true));
            assert_eq!(content.reads().len(), before, "the file is not read again");
        }

        #[test]
        fn another_mode_keeps_the_decoded_picture() {
            let (setup, _, token) = shown_heic();
            let viewer = {
                let mut state = setup.engine.inner().state.lock_lenient();
                let viewer = state.viewers.view().unwrap().viewer;
                state.viewers.current(viewer).unwrap().view.modes.push(ViewerMode::Hex);
                viewer
            };

            setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex }).unwrap();
            settled(&setup);

            assert!(matches!(setup.engine.serve(&format!("/{token}/p/0")), Served::Found { .. }));
        }

        #[test]
        fn a_picture_longer_than_its_head_is_served_whole() {
            let bytes: Vec<u8> = PNG.iter().copied().chain((0..=u8::MAX).cycle().take(200_000)).collect();
            let (setup, content, address) = shown_photo();
            content.put(&home().join("photo.png"), &bytes);

            assert_eq!(setup.engine.serve(&address), Served::Found { bytes, media: "image/png", page: false });
        }

        #[test]
        fn a_file_that_grew_or_was_written_in_place_before_its_folder_was_resolved_is_served() {
            let changes: [Change; 2] = [
                |content, photo| content.grow(photo, b" and more"),
                |content, photo| content.with_facts(photo, |facts| facts.stamp.modified_ns += 1),
            ];
            for (number, change) in changes.into_iter().enumerate() {
                let (setup, content, gate) = held_at_the_folder();

                change(&content, &home().join("photo.png"));
                gate.open();
                settled(&setup);

                let served = setup.engine.serve(&address_of(&token(&setup), "photo.png"));
                assert!(matches!(served, Served::Found { .. }), "change {number}");
            }
        }

        #[test]
        fn a_file_that_became_another_one_before_its_folder_was_resolved_is_looked_at_again() {
            let changes: [(&str, Change); 2] = [
                ("another file", |content, photo| content.replace(photo, OTHER)),
                ("the folder is a link", |content, _| content.link(&home(), Path::new("/other"))),
            ];
            for (name, change) in changes {
                let (setup, content, gate) = held_at_the_folder();
                content.put(Path::new("/other/photo.png"), OTHER);

                change(&content, &home().join("photo.png"));
                gate.open();
                settled(&setup);

                let view = setup.engine.snapshot().unwrap().viewer.unwrap();
                assert!(matches!(view.body, ViewerBody::Image { width: Some(2), height: Some(2), .. }), "{name}");
                assert_eq!(view.notes, [core_text(VIEWER_NOTE_CHANGED)], "{name}");
                let served = setup.engine.serve(&address_of(&token(&setup), "photo.png"));
                assert_eq!(served, Served::Found { bytes: OTHER.to_vec(), media: "image/jpeg", page: false }, "{name}");
            }
        }

        #[test]
        fn a_name_with_spaces_signs_and_other_letters_is_served() {
            let names = [
                ("my photo #1?.png", "my%20photo%20%231%3F.png"),
                ("50%2e.png", "50%252e.png"),
                ("a\\b:c.png", "a%5Cb%3ac.png"),
                ("фото é.png", "%D1%84%D0%BE%D1%82%D0%BE%20%C3%A9.png"),
                ("...", "%2e.."),
            ];
            let (setup, content) = listed(FakeContent::new(), &names.map(|(name, _)| name));
            for (name, escaped) in names {
                content.put(&home().join(name), PNG);
                open(&setup, name);

                assert_eq!(setup.engine.serve(&address_of(&token(&setup), escaped)), png(), "{name}");
            }
        }

        #[test]
        fn a_link_opened_serves_its_target_from_the_targets_folder() {
            let (setup, content) = listed(FakeContent::new(), &["link"]);
            content.put(&root().join("pictures/photo.png"), PNG);
            content.link(&home().join("link"), Path::new("../pictures/photo.png"));

            open(&setup, "link");

            let token = token(&setup);
            let is_of_its_folder = {
                let state = setup.engine.inner().state.lock_lenient();
                let shown = state.viewers.shown_channel().unwrap().shown.as_ref().unwrap();
                matches!(&shown.from, From::Disk { root: folder, .. } if *folder == root().join("pictures"))
            };
            assert!(is_of_its_folder);
            assert_eq!(setup.engine.serve(&address_of(&token, "photo.png")), png());
            assert!(is_refused_unread(&setup, &content, &address_of(&token, "link")));
        }

        #[test]
        fn two_sessions_have_two_tokens() {
            let (setup, _, _) = shown_photo();
            let first = token(&setup);

            open(&setup, "photo.png");

            assert_ne!(token(&setup), first);
        }

        #[test]
        fn a_token_is_32_hex_digits() {
            let Token(digits) = Token::new();
            assert!(Token::is_well_formed(&digits), "{digits}");
            assert!(read_path(&address_of(&digits, "a")).is_some_and(|asked| asked.token == digits));
        }

        #[test]
        fn a_picture_is_read_as_a_reader_of_its_zone() {
            let (content, gate) = holding_the_channel();
            let (setup, _, address) = shown_photo_over(content);
            let engine = &setup.engine;
            let zones = [ZoneKey::new("/disk")];
            let is_free = || engine.inner().readers.wait(&zones, Duration::ZERO, &CancelToken::new());
            assert!(is_free(), "nobody reads before");

            std::thread::scope(|scope| {
                let asked = scope.spawn(|| engine.serve(&address));
                assert!(gate.wait_until_reached());
                let is_waited_for = !is_free();
                engine.snapshot().expect("the lock is free during the read");
                gate.open();
                assert_eq!(asked.join().unwrap(), png());
                assert!(is_waited_for, "an eject waits for it");
            });
            assert!(is_free());
        }

        #[test]
        fn reload_gives_a_new_token() {
            let (setup, content, address) = shown_photo();
            let old = token(&setup);
            let viewer = setup.engine.snapshot().unwrap().viewer.unwrap().viewer;

            setup.engine.viewer(ViewerRequest::Reload { viewer }).unwrap();
            settled(&setup);

            assert_ne!(token(&setup), old);
            assert!(is_refused_unread(&setup, &content, &address));
            assert_eq!(setup.engine.serve(&address_of(&token(&setup), "photo.png")), png());
        }

        #[test]
        fn another_mode_keeps_the_token() {
            let (setup, _, address) = shown_photo();
            let viewer = {
                let mut state = setup.engine.inner().state.lock_lenient();
                let viewer = state.viewers.view().unwrap().viewer;
                state.viewers.current(viewer).unwrap().view.modes.push(ViewerMode::Hex);
                viewer
            };

            setup.engine.viewer(ViewerRequest::SetMode { viewer, mode: ViewerMode::Hex }).unwrap();
            settled(&setup);

            assert_eq!(setup.engine.serve(&address), png());
        }

        proptest! {
            #[test]
            fn an_address_reads_back_as_its_name(name in "[^/\0]{1,24}") {
                prop_assume!(name != "." && name != "..");
                let token = Token::new();

                let address = super::super::address_of(&token, Path::new(&name)).unwrap();

                let path = address.strip_prefix("view://localhost").unwrap();
                prop_assert!(path.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-._~/%".contains(&byte)));
                let asked = read_path(path).unwrap();
                prop_assert_eq!(asked.token, token.0);
                prop_assert_eq!(asked.what, What::File(PathBuf::from(&name)));
            }
        }

        /// Text that is likely to be read: well-formed addresses with odd parts.
        fn an_address() -> impl Strategy<Value = String> {
            let part = prop_oneof!["[a-z.%/\\\\]{0,6}", "(%[0-9a-fA-F]{2}){1,4}", "(%2[eEfF]|\\.|/){1,4}", ".{0,4}"];
            let inside = prop::collection::vec(part, 0..4).prop_map(|parts| parts.join("/"));
            prop_oneof![".*", inside.prop_map(|inside| address_of(NOBODYS, &inside))]
        }

        proptest! {
            #[test]
            fn no_path_leads_outside(path in an_address()) {
                if let Some(Asked { token, what: What::File(inside) }) = read_path(&path) {
                    prop_assert!(Token::is_well_formed(&token));
                    let parts: Vec<Component<'_>> = inside.components().collect();
                    prop_assert!(!parts.is_empty());
                    prop_assert!(parts.iter().all(|part| matches!(part, Component::Normal(_))), "{inside:?}");
                    prop_assert_eq!(parts_below(&inside).map(|below| below.len()), Ok(parts.len()));
                    prop_assert!(!inside.to_string_lossy().contains('\0'));
                }
            }
        }
    }
}
