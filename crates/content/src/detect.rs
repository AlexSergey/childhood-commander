use std::borrow::Cow;

use crate::encodings::{TextEncoding, marked_encoding};

/// What a file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// A picture.
    Picture(PictureKind),
    /// A Markdown document.
    Markdown,
    /// A web page.
    Html,
    /// Values separated by commas.
    Csv,
    /// Values separated by tabs.
    Tsv,
    /// A JSON document.
    Json,
    /// An XML document.
    Xml,
    /// Any other text.
    Text,
    /// A file macOS draws and the viewer does not: PDF, audio, video, office, fonts.
    Drawn,
    /// Anything else.
    Binary,
}

/// The kind of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureKind {
    /// JPEG.
    Jpeg,
    /// PNG.
    Png,
    /// GIF.
    Gif,
    /// `WebP`.
    WebP,
    /// BMP.
    Bmp,
    /// SVG.
    Svg,
    /// A picture only the system decodes: HEIC, AVIF, TIFF, RAW, ICNS, PSD, JPEG XL.
    System,
}

/// How many bytes [`detect`] is given at most.
pub const HEAD_BYTES: u64 = 64 * 1024;

/// The brands after `ftyp` of the pictures only the system decodes; any other brand is audio or video.
const PICTURE_BRANDS: [&[u8]; 11] =
    [b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1", b"avif", b"avis", b"crx "];

/// The extensions of the documents that are zip files.
const ZIPPED_DOCUMENTS: [&str; 10] = ["docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "pages", "numbers", "key"];

/// The extensions macOS draws as a page beside those `by_name` knows: other names of one, a page kept with its parts, a
/// mail, and an address, whose page may be loaded for it.
const MORE_PAGES: &[&str] =
    &["xht", "xhtm", "shtml", "shtm", "webarchive", "mht", "mhtml", "eml", "emlx", "webloc", "url", "inetloc"];

/// The extensions of the pictures the viewer goes through a folder by.
const PICTURE_NAMES: &[&str] = &[
    "jpg", "jpeg", "jpe", "jfif", "png", "gif", "webp", "bmp", "svg", "heic", "heif", "avif", "tif", "tiff", "icns",
    "psd", "jxl", "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "pef", "srw",
];

/// Whether a name is a picture's, by its extension; no file is read.
pub fn is_picture_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty() && PICTURE_NAMES.iter().any(|known| known.eq_ignore_ascii_case(extension))
    })
}

/// What the file is by its first bytes, `head`; `whole` when they are all of it. The name decides only among the kinds
/// of text.
pub fn detect(head: &[u8], whole: bool, name: &str) -> FileKind {
    let extension = name.rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase()).unwrap_or_default();

    if let Some(kind) = by_magic(head, &extension) {
        return kind;
    }
    let Some(text) = text_of(head) else {
        return FileKind::Binary;
    };
    match first_element(&text) {
        FirstElement::Svg => FileKind::Picture(PictureKind::Svg),
        FirstElement::NotReached if !whole && extension == "svg" => FileKind::Picture(PictureKind::Svg),
        FirstElement::NotReached | FirstElement::Other => {
            by_name(&extension).or_else(|| by_beginning(&text)).unwrap_or(FileKind::Text)
        }
    }
}

/// The kinds the first bytes tell, whatever the name; where the bytes are too few to tell alone, the name confirms.
fn by_magic(head: &[u8], extension: &str) -> Option<FileKind> {
    let starts = |magic: &[u8]| head.starts_with(magic);
    let any = |magics: &[&[u8]]| magics.iter().any(|magic| head.starts_with(magic));
    let at = |from: usize, magic: &[u8]| head.get(from..).is_some_and(|rest| rest.starts_with(magic));
    let picture = |kind| Some(FileKind::Picture(kind));

    if starts(b"\xff\xd8\xff") {
        return picture(PictureKind::Jpeg);
    }
    if starts(b"\x89PNG\r\n\x1a\n") {
        return picture(PictureKind::Png);
    }
    if any(&[b"GIF87a", b"GIF89a"]) {
        return picture(PictureKind::Gif);
    }
    if starts(b"RIFF") && at(8, b"WEBP") {
        return picture(PictureKind::WebP);
    }
    if is_bmp(head) {
        return picture(PictureKind::Bmp);
    }
    let system_picture = any(&[
        b"II\x2a\0",
        b"MM\0\x2a",
        b"II\x2b\0",
        b"MM\0\x2b",
        b"II\x55\0",
        b"FUJIFILMCCD-RAW",
        b"\0\0\0\x0cJXL \r\n\x87\n",
    ]) || short_signature(head, 0, &[b"IIRO", b"IIRS", b"icns", b"8BPS"])
        || (starts(b"\xff\x0a") && extension == "jxl");
    if system_picture {
        return picture(PictureKind::System);
    }
    if short_signature(head, 4, &[b"ftyp"])
        && let Some(brand) = head.get(8..12)
    {
        return if PICTURE_BRANDS.contains(&brand) { picture(PictureKind::System) } else { Some(FileKind::Drawn) };
    }
    let drawn = short_signature(head, 0, &[b"OggS", b"fLaC", b"ID3", b"caff", b"OTTO", b"ttcf", b"wOFF", b"wOF2"])
        || any(&[b"\x1a\x45\xdf\xa3", b"%PDF-", b"{\\rtf", b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1"])
        || (starts(b"RIFF") && (at(8, b"WAVE") || at(8, b"AVI ")))
        || (starts(b"FORM") && (at(8, b"AIFF") || at(8, b"AIFC")))
        || (extension == "ttf" && (short_signature(head, 0, &[b"true"]) || starts(b"\0\x01\0\0")))
        || (extension == "mp3" && any(&[b"\xff\xfb", b"\xff\xf3", b"\xff\xf2"]))
        || (starts(b"PK\x03\x04") && ZIPPED_DOCUMENTS.contains(&extension));
    if drawn {
        return Some(FileKind::Drawn);
    }
    starts(b"bplist00").then_some(FileKind::Binary)
}

/// Whether one of `signatures`, up to four printable characters, stands at `from`. Such letters may begin a text, so
/// they count only with a NUL byte in the first 16, where the first fields of each of these formats hold one.
fn short_signature(head: &[u8], from: usize, signatures: &[&[u8]]) -> bool {
    let rest = head.get(from..).unwrap_or_default();

    signatures.iter().any(|signature| rest.starts_with(signature)) && head.iter().take(16).any(|&byte| byte == 0)
}

/// `BM` alone begins many a text: the size of the header that follows must be one of the format's.
fn is_bmp(head: &[u8]) -> bool {
    let header_size = head.get(14..18).and_then(|bytes| <[u8; 4]>::try_from(bytes).ok()).map(u32::from_le_bytes);

    short_signature(head, 0, &[b"BM"]) && matches!(header_size, Some(12 | 40 | 52 | 56 | 64 | 108 | 124))
}

/// The text of `head` without its byte order mark, its ASCII as it is, for the looks at how it begins; `None` when it
/// is not a text. Nothing is validated, so a character cut at the end of the head changes nothing.
fn text_of(head: &[u8]) -> Option<Cow<'_, [u8]>> {
    if head.starts_with(b"\xff\xfe\0\0") || head.starts_with(b"\0\0\xfe\xff") {
        return None;
    }
    if let Some(encoding) = marked_encoding(head) {
        let text = head.get(encoding.byte_order_mark().len()..).unwrap_or_default();
        return Some(if encoding == TextEncoding::UTF_16_LE {
            Cow::Owned(narrowed(text, u16::from_le_bytes))
        } else if encoding == TextEncoding::UTF_16_BE {
            Cow::Owned(narrowed(text, u16::from_be_bytes))
        } else {
            Cow::Borrowed(text)
        });
    }
    (!head.contains(&0)).then_some(Cow::Borrowed(head))
}

/// UTF-16 as bytes: an ASCII unit as itself, any other as a byte that is no ASCII. An odd last byte is left out.
fn narrowed(text: &[u8], unit: fn([u8; 2]) -> u16) -> Vec<u8> {
    let (pairs, _) = text.as_chunks();
    pairs
        .iter()
        .map(|&pair| match u8::try_from(unit(pair)) {
            Ok(byte) if byte.is_ascii() => byte,
            _ => 0x80,
        })
        .collect()
}

enum FirstElement {
    Svg,
    Other,
    /// The bytes end before the name of the first element does.
    NotReached,
}

fn first_element(text: &[u8]) -> FirstElement {
    let mut rest = text.trim_ascii_start();
    loop {
        let after = if let Some(inside) = rest.strip_prefix(b"<?") {
            after_first(inside, b"?>")
        } else if let Some(inside) = rest.strip_prefix(b"<!--") {
            after_first(inside, b"-->")
        } else if starts_with_any_case(rest, b"<!doctype") {
            after_doctype(rest)
        } else {
            break;
        };
        let Some(after) = after else {
            return FirstElement::NotReached;
        };
        rest = after.trim_ascii_start();
    }
    match rest.strip_prefix(b"<svg") {
        Some([next, ..]) if next.is_ascii_whitespace() || matches!(next, b'/' | b'>') => FirstElement::Svg,
        Some([]) => FirstElement::NotReached,
        // The bytes may end inside `<svg`, `<!--` or `<!doctype`.
        None if [b"<svg".as_slice(), b"<!--", b"<!doctype"]
            .iter()
            .any(|opening| opening.get(..rest.len()).is_some_and(|start| start.eq_ignore_ascii_case(rest))) =>
        {
            FirstElement::NotReached
        }
        Some(_) | None => FirstElement::Other,
    }
}

/// What follows the first `end` in `text`.
fn after_first<'a>(text: &'a [u8], end: &[u8]) -> Option<&'a [u8]> {
    let at = text.windows(end.len()).position(|window| window == end)?;
    text.get(at + end.len()..)
}

/// What follows the `DOCTYPE` that `text` begins with: its `>` is the one outside quotes, comments and the brackets of
/// its own declarations.
fn after_doctype(text: &[u8]) -> Option<&[u8]> {
    let mut rest = text.get(1..)?;
    let mut depth = 0_usize;
    loop {
        if let Some(inside) = rest.strip_prefix(b"<!--") {
            rest = after_first(inside, b"-->")?;
            continue;
        }
        let (&byte, after) = rest.split_first()?;
        rest = match byte {
            b'"' | b'\'' => after_first(after, &[byte])?,
            b'>' if depth == 0 => return Some(after),
            b'[' => {
                depth += 1;
                after
            }
            b']' => {
                depth = depth.saturating_sub(1);
                after
            }
            _ => after,
        };
    }
}

fn starts_with_any_case(text: &[u8], start: &[u8]) -> bool {
    text.get(..start.len()).is_some_and(|found| found.eq_ignore_ascii_case(start))
}

/// The kind of a text by its extension, in lower case.
fn by_name(extension: &str) -> Option<FileKind> {
    match extension {
        "md" | "markdown" | "mdown" | "mkd" => Some(FileKind::Markdown),
        "html" | "htm" | "xhtml" => Some(FileKind::Html),
        "csv" => Some(FileKind::Csv),
        "tsv" | "tab" => Some(FileKind::Tsv),
        "json" | "geojson" | "webmanifest" => Some(FileKind::Json),
        "xml" | "plist" | "xsd" | "xsl" | "xslt" | "rss" | "atom" | "kml" | "gpx" | "svg" => Some(FileKind::Xml),
        _ => None,
    }
}

/// Whether a name is, by its extension, that of a page, a document, a table, a tree, a text or a picture, which the
/// viewer shows itself; no file is read. macOS draws a file by its name and [`detect`] tells it by its bytes, so a page
/// may have the bytes of a PDF. The extensions of source texts are not among them: some are those of videos too.
pub fn is_named_as_shown(name: &str) -> bool {
    let Some((_, extension)) = name.rsplit_once('.') else { return false };
    let extension = extension.to_ascii_lowercase();

    by_name(&extension).is_some()
        || MORE_PAGES.contains(&extension.as_str())
        || PICTURE_NAMES.contains(&extension.as_str())
        // Where Xcode is, a guide and a tutorial are Markdown to macOS.
        || matches!(extension.as_str(), "guide" | "tutorial" | "svgz" | "txt" | "text")
}

/// The kind of a text its name says nothing of, by how it begins.
fn by_beginning(text: &[u8]) -> Option<FileKind> {
    let text = text.trim_ascii_start();
    if text.starts_with(b"<?xml") {
        return Some(FileKind::Xml);
    }
    (starts_with_any_case(text, b"<!doctype html") || starts_with_any_case(text, b"<html")).then_some(FileKind::Html)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const fn picture(kind: PictureKind) -> FileKind {
        FileKind::Picture(kind)
    }

    fn kind_of(head: &[u8], name: &str) -> FileKind {
        detect(head, true, name)
    }

    fn joined(parts: &[&[u8]]) -> Vec<u8> {
        parts.concat()
    }

    fn bmp(header_size: u32) -> Vec<u8> {
        joined(&[b"BM", &[0; 12], &header_size.to_le_bytes()])
    }

    fn ftyp(brand: &str) -> Vec<u8> {
        joined(&[&[0, 0, 0, 0x18], b"ftyp", brand.as_bytes()])
    }

    fn utf_16(text: &str, little: bool) -> Vec<u8> {
        std::iter::once(0xFEFF)
            .chain(text.encode_utf16())
            .flat_map(|unit| if little { unit.to_le_bytes() } else { unit.to_be_bytes() })
            .collect()
    }

    /// One row for each line of the step's table of magic bytes: the head, the name and the kind.
    fn magic_rows() -> Vec<(Vec<u8>, &'static str, FileKind)> {
        let system = picture(PictureKind::System);
        let mut rows: Vec<(Vec<u8>, &'static str, FileKind)> = vec![
            (vec![0xFF, 0xD8, 0xFF, 0xE0], "a", picture(PictureKind::Jpeg)),
            (b"\x89PNG\r\n\x1a\n".to_vec(), "a", picture(PictureKind::Png)),
            (b"GIF87a".to_vec(), "a", picture(PictureKind::Gif)),
            (b"GIF89a".to_vec(), "a", picture(PictureKind::Gif)),
            (b"RIFF\x01\x02\x03\x04WEBP".to_vec(), "a", picture(PictureKind::WebP)),
        ];
        for size in [12, 40, 52, 56, 64, 108, 124] {
            rows.push((bmp(size), "a", picture(PictureKind::Bmp)));
        }
        let pictures: [&[u8]; 11] = [
            b"II\x2a\0",
            b"MM\0\x2a",
            b"II\x2b\0",
            b"MM\0\x2b",
            b"IIRO\x08\0\0\0",
            b"IIRS\x08\0\0\0",
            b"II\x55\0",
            b"FUJIFILMCCD-RAW",
            b"icns\0\0\x10\0",
            b"8BPS\0\x01\0\0\0\0\0\0",
            b"\0\0\0\x0cJXL \r\n\x87\n",
        ];
        for head in pictures {
            rows.push((head.to_vec(), "a", system));
        }
        rows.push((vec![0xFF, 0x0A, 0x00], "a.jxl", system));
        for brand in ["heic", "heix", "heim", "heis", "hevc", "hevx", "mif1", "msf1", "avif", "avis", "crx "] {
            rows.push((ftyp(brand), "a", system));
        }
        for brand in ["isom", "mp42", "qt  ", "M4A "] {
            rows.push((ftyp(brand), "a", FileKind::Drawn));
        }
        let drawn: [&[u8]; 16] = [
            b"OggS\0\x02",
            b"fLaC\0\0\0\x22",
            b"ID3\x04\0\0",
            b"caff\0\x01\0\0",
            b"\x1a\x45\xdf\xa3",
            b"RIFF\x01\x02\x03\x04WAVE",
            b"RIFF\x01\x02\x03\x04AVI ",
            b"FORM\x01\x02\x03\x04AIFF",
            b"FORM\x01\x02\x03\x04AIFC",
            b"%PDF-1.7",
            b"{\\rtf1",
            b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1",
            b"OTTO\0\x0b",
            b"ttcf\0\x01\0\0",
            b"wOFF\0\x01\0\0",
            b"wOF2\0\x01\0\0",
        ];
        for head in drawn {
            rows.push((head.to_vec(), "a", FileKind::Drawn));
        }
        rows.push((b"true\0\x0b".to_vec(), "a.ttf", FileKind::Drawn));
        rows.push((vec![0, 1, 0, 0], "a.ttf", FileKind::Drawn));
        for second in [0xFB, 0xF3, 0xF2] {
            rows.push((vec![0xFF, second, 0x90], "a.mp3", FileKind::Drawn));
        }
        for name in ["a.docx", "a.xlsx", "a.pptx", "a.odt", "a.ods", "a.odp", "a.epub", "a.pages", "a.numbers", "a.key"]
        {
            rows.push((b"PK\x03\x04\x14\0".to_vec(), name, FileKind::Drawn));
        }
        rows.push((b"bplist00".to_vec(), "a.plist", FileKind::Binary));
        rows
    }

    mod negative {
        use super::*;

        #[test]
        fn a_text_name_is_no_pictures() {
            for name in ["a.txt", "a.pdf", "a.png.txt", "a.png ", "a.jp", "a.mp4", "png.a"] {
                assert!(!is_picture_name(name), "{name}");
            }
        }

        #[test]
        fn a_name_of_what_the_viewer_draws_nothing_of_is_not_as_shown() {
            for name in ["", "a", "html", "a.", "a.pdf", "a.html.pdf", "a.mp4", "a.ttf", "a.docx", "a.bin", "a.html "] {
                assert!(!is_named_as_shown(name), "{name}");
            }
        }

        #[test]
        fn a_name_without_an_extension_is_no_pictures() {
            for name in ["", "a", "png", ".png", "a.", "."] {
                assert!(!is_picture_name(name), "{name}");
            }
        }

        #[test]
        fn a_picture_name_over_text_bytes_is_text() {
            for name in ["a.png", "a.jpg", "a.gif", "a.webp", "a.bmp", "a.heic", "a.jxl"] {
                assert_eq!(kind_of(b"just words", name), FileKind::Text, "{name}");
            }
        }

        #[test]
        fn a_text_that_begins_with_bm_is_text() {
            assert_eq!(kind_of(b"BMW and other words, long enough", "a.txt"), FileKind::Text);
            assert_eq!(kind_of(b"BM", "a.bmp"), FileKind::Text);
        }

        #[test]
        fn a_text_that_begins_like_a_short_signature_is_text() {
            let texts = [
                ("OTTO went home", "a"),
                ("ttcf is a tag", "a"),
                ("wOFF and on", "a"),
                ("wOF2 notes", "a"),
                ("OggS are pages", "a"),
                ("fLaC is lossless", "a"),
                ("ID3 tags explained", "a"),
                ("caff au lait", "a"),
                ("The ftyp box", "a"),
                ("The ftypheic brand", "a"),
                ("BMW prices", "a"),
                ("IIRO notes", "a"),
                ("IIRS notes", "a"),
                ("icns are icons", "a"),
                ("8BPS is a signature", "a"),
                ("true story", "a.ttf"),
            ];
            for (text, name) in texts {
                assert_eq!(kind_of(text.as_bytes(), name), FileKind::Text, "{text}");
            }
        }

        #[test]
        fn the_word_true_is_no_font() {
            assert_eq!(kind_of(b"true story", "a.txt"), FileKind::Text);
            assert_eq!(kind_of(b"true", "a.json"), FileKind::Json);
        }

        #[test]
        fn a_nul_byte_makes_it_binary() {
            assert_eq!(kind_of(b"words\0words", "a"), FileKind::Binary);
            assert_eq!(kind_of(b"<svg>\0", "a.svg"), FileKind::Binary);
            assert_eq!(kind_of(&joined(&[&vec![b'a'; 60_000], b"\0"]), "a"), FileKind::Binary);
        }

        #[test]
        fn utf_32_is_binary() {
            assert_eq!(kind_of(b"\xff\xfe\0\0a\0\0\0", "a.txt"), FileKind::Binary);
            assert_eq!(kind_of(b"\0\0\xfe\xff\0\0\0a", "a.txt"), FileKind::Binary);
            assert_eq!(kind_of(b"\xff\xfe\0\0", "a.txt"), FileKind::Binary);
        }

        #[test]
        fn utf_16_without_a_bom_is_binary() {
            let bytes = utf_16("<svg/>", true);

            assert_eq!(kind_of(bytes.get(2..).unwrap_or_default(), "a.svg"), FileKind::Binary);
        }

        #[test]
        fn a_binary_property_list_is_binary() {
            assert_eq!(kind_of(b"bplist00words", "a.plist"), FileKind::Binary);
        }

        #[test]
        fn an_unknown_zip_is_binary() {
            assert_eq!(kind_of(b"PK\x03\x04\x14\0\0\0", "a.zip"), FileKind::Binary);
            assert_eq!(kind_of(b"PK\x03\x04\x14\0\0\0", "docx"), FileKind::Binary);
        }

        #[test]
        fn a_text_name_over_binary_bytes_is_binary() {
            for name in ["a.txt", "a.md", "a.html", "a.json", "a.svg", "a.csv"] {
                assert_eq!(kind_of(&[1, 0, 2], name), FileKind::Binary, "{name}");
                assert_eq!(detect(&[1, 0, 2], false, name), FileKind::Binary, "{name}");
            }
        }

        #[test]
        fn a_head_cut_at_every_length_never_panics() {
            for (head, name, _) in magic_rows() {
                for length in 0..=head.len() {
                    for whole in [false, true] {
                        detect(head.get(..length).unwrap_or_default(), whole, name);
                    }
                }
            }
            for text in [
                "<?xml version=\"1.0\"?><!-- c --><!DOCTYPE svg [ <!ENTITY a \">\"> ]><svg>",
                "<!doctype html><html>",
                "é€𐍈",
            ] {
                for bytes in [text.as_bytes().to_vec(), utf_16(text, true), utf_16(text, false)] {
                    for length in 0..=bytes.len() {
                        for whole in [false, true] {
                            detect(bytes.get(..length).unwrap_or_default(), whole, "a.svg");
                        }
                    }
                }
            }
        }

        #[test]
        fn a_character_cut_at_the_end_of_the_head_is_still_text() {
            let utf_8 = "word €".as_bytes();
            assert_eq!(detect(utf_8.get(..utf_8.len() - 1).unwrap_or_default(), false, "a.txt"), FileKind::Text);
            for little in [false, true] {
                let bytes = utf_16("word", little);
                assert_eq!(detect(bytes.get(..bytes.len() - 1).unwrap_or_default(), false, "a.txt"), FileKind::Text);
            }
        }

        #[test]
        fn an_svg_name_over_another_xml_is_xml() {
            assert_eq!(kind_of(b"<?xml version=\"1.0\"?><plist/>", "a.svg"), FileKind::Xml);
            assert_eq!(detect(b"<svgx>", false, "a.svg"), FileKind::Xml);
            assert_eq!(detect(b"words", false, "a.svg"), FileKind::Xml);
            assert_eq!(kind_of(b"<!-- never closed <svg>", "a.svg"), FileKind::Xml);
        }

        #[test]
        fn an_element_inside_a_comment_or_a_doctype_is_not_the_first() {
            assert_eq!(kind_of(b"<!-- <svg> --><a/>", "a.txt"), FileKind::Text);
            assert_eq!(kind_of(b"<!DOCTYPE a [ <!ENTITY e \"]><svg>\"> ]><a/>", "a.txt"), FileKind::Text);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn every_picture_name_in_any_case() {
            let extensions = "jpg jpeg jpe jfif png gif webp bmp svg heic heif avif tif tiff icns psd jxl dng cr2 cr3 nef \
                              arw raf orf rw2 pef srw";
            for extension in extensions.split(' ') {
                for name in [format!("a.{extension}"), format!("A b.c.{}", extension.to_uppercase())] {
                    assert!(is_picture_name(&name), "{name}");
                }
            }
            assert!(is_picture_name("photo.JpG"));
        }

        #[test]
        fn a_name_of_a_page_a_document_a_text_or_a_picture_is_as_shown_in_any_case() {
            let extensions = "html htm xhtml xht xhtm shtml shtm webarchive mht mhtml eml emlx webloc url inetloc svg svgz \
                              md markdown mdown mkd guide tutorial csv tsv tab json xml plist txt text jpg png heic";
            for extension in extensions.split(' ') {
                for name in [format!("a.{extension}"), format!("A b.pdf.{}", extension.to_uppercase())] {
                    assert!(is_named_as_shown(&name), "{name}");
                }
            }
            assert!(is_named_as_shown("page.HtMl"));
        }

        #[test]
        fn every_magic_row_is_its_kind() {
            for (head, name, kind) in magic_rows() {
                assert_eq!(kind_of(&head, name), kind, "{head:02X?} as {name}");
            }
        }

        #[test]
        fn a_picture_is_known_under_any_name() {
            for name in ["a.txt", "a.md", "a", "a.zip", ""] {
                assert_eq!(kind_of(b"\x89PNG\r\n\x1a\n\0\0", name), picture(PictureKind::Png), "{name}");
            }
        }

        #[test]
        fn a_bom_makes_a_text_of_nul_bytes() {
            assert_eq!(kind_of(b"\xef\xbb\xbfa\0b", "a"), FileKind::Text);
            assert_eq!(kind_of(&utf_16("words", true), "a"), FileKind::Text);
            assert_eq!(kind_of(&utf_16("a,b", false), "a.csv"), FileKind::Csv);
        }

        #[test]
        fn every_text_name_is_its_kind() {
            let kinds: [(FileKind, &[&str]); 7] = [
                (FileKind::Markdown, &["md", "markdown", "mdown", "mkd"]),
                (FileKind::Html, &["html", "htm", "xhtml"]),
                (FileKind::Csv, &["csv"]),
                (FileKind::Tsv, &["tsv", "tab"]),
                (FileKind::Json, &["json", "geojson", "webmanifest"]),
                (FileKind::Xml, &["xml", "plist", "xsd", "xsl", "xslt", "rss", "atom", "kml", "gpx", "svg"]),
                (FileKind::Text, &["txt", "rs", "unknown"]),
            ];
            for (kind, extensions) in kinds {
                for extension in extensions {
                    assert_eq!(kind_of(b"words", &format!("a.{extension}")), kind, "{extension}");
                }
            }
        }

        #[test]
        fn a_name_in_capitals_is_the_same() {
            assert_eq!(kind_of(b"words", "A.MD"), FileKind::Markdown);
            assert_eq!(kind_of(b"true\0\x0b", "A.TTF"), FileKind::Drawn);
            assert_eq!(kind_of(b"PK\x03\x04", "A.DocX"), FileKind::Drawn);
            assert_eq!(kind_of(&[0xFF, 0x0A], "A.JXL"), picture(PictureKind::System));
        }

        #[test]
        fn an_svg_is_known_after_a_declaration_a_comment_and_a_doctype() {
            let text = "\n <?xml version=\"1.0\"?>\n<!-- made > by hand -->\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \
                        \"x.dtd\" [\n  <!-- it's > here -->\n  <!ENTITY a \"]>\">\n]>\n<svg\n xmlns=\"x\"/>";
            let svg = picture(PictureKind::Svg);

            assert_eq!(kind_of(text.as_bytes(), "a.txt"), svg);
            assert_eq!(kind_of(&joined(&[b"\xef\xbb\xbf", text.as_bytes()]), "a"), svg);
            assert_eq!(kind_of(&utf_16(text, true), "a.xml"), svg);
            assert_eq!(kind_of(&utf_16(text, false), "a"), svg);
            assert_eq!(kind_of(b"<svg>", "a"), svg);
            assert_eq!(kind_of(b"<svg/>", "a"), svg);
        }

        #[test]
        fn an_svg_whose_beginning_is_cut_is_known_by_its_name() {
            for head in ["", "  ", "<", "<?xml version", "<!-- long", "<!DOCTYPE svg [", "<!-", "<sv", "<svg"] {
                assert_eq!(detect(head.as_bytes(), false, "a.SVG"), picture(PictureKind::Svg), "{head:?}");
            }
        }

        #[test]
        fn a_page_without_a_name_is_known_by_its_beginning() {
            assert_eq!(kind_of(b"  <!DocType HTML><p>", "a"), FileKind::Html);
            assert_eq!(kind_of(b"\n<HTML lang=\"en\">", "a"), FileKind::Html);
            assert_eq!(kind_of(b"\xef\xbb\xbf<html>", "a"), FileKind::Html);
            assert_eq!(kind_of(&utf_16("<html>", true), "a"), FileKind::Html);
            assert_eq!(kind_of(b" <?xml version=\"1.0\"?><a/>", "a"), FileKind::Xml);
        }

        #[test]
        fn an_empty_file_is_a_text_of_its_name() {
            assert_eq!(kind_of(b"", "a"), FileKind::Text);
            assert_eq!(kind_of(b"", "a.md"), FileKind::Markdown);
            assert_eq!(kind_of(b"", "a.png"), FileKind::Text);
            assert_eq!(kind_of(b"", "a.svg"), FileKind::Xml);
        }
    }

    proptest! {
        #[test]
        fn any_bytes_under_any_name_have_a_kind(
            head in prop::collection::vec(any::<u8>(), 0..512),
            magic in 0..magic_rows().len(),
            whole in any::<bool>(),
            name in ".{0,12}(\\.(svg|ttf|mp3|jxl|docx))?",
        ) {
            detect(&head, whole, &name);
            // The same bytes behind the start of a known format, so the looks past it are reached too.
            let (start, _, _) = &magic_rows()[magic];
            detect(&joined(&[start, &head]), whole, &name);
        }
    }
}
