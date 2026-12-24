//! The attributes of a tag, counted before the tokenizer reads them.
//!
//! It compares each attribute of a tag with all before it and hands the tag over only at its end, so nothing could stop
//! it at a tag made of a million of them.

use html5ever::LocalName;

use crate::TooDeep;

/// The most attributes of one tag, an end tag too.
pub const PAGE_ATTRIBUTES: usize = 1_024;

/// How the tokenizer reads what comes next, unless it is in a tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Markup,
    /// Text up to the end tag of this name.
    Raw(LocalName),
    /// Text to the end of the page.
    Plain,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Place {
    #[default]
    Text,
    /// After `<`.
    Open,
    /// After `</`.
    OpenEnd,
    TagName,
    /// Where the next attribute may start.
    Between,
    Name,
    AfterName,
    BeforeValue,
    Quoted(u8),
    Unquoted,
    /// A comment or a document type: up to where the tokenizer says.
    Aside,
    /// In what looks like the end tag of a raw text; the last character is kept.
    RawEnd(u8),
}

/// Goes through each piece before the tokenizer does, by the same states.
#[derive(Debug, Default)]
pub(crate) struct Attributes {
    place: Place,
    count: usize,
}

const fn is_space(each: u8) -> bool {
    matches!(each, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}

impl Attributes {
    /// Refuses `piece`, which ends at the first `>` or with the page, when a tag gets too many attributes in it.
    pub(crate) fn read(&mut self, piece: &str, reading: &Reading) -> Result<(), TooDeep> {
        let mut piece = piece.as_bytes();
        if self.place == Place::Text {
            self.count = 0;
            match reading {
                Reading::Markup => {}
                Reading::Plain => return Ok(()),
                Reading::Raw(name) => match after_end_tag_name(piece, name.as_bytes()) {
                    Some(attributes) => {
                        self.place = Place::RawEnd(b' ');
                        piece = attributes;
                    }
                    None => return Ok(()),
                },
            }
        }
        for each in piece {
            let (place, is_attribute) = next(self.place, *each);
            self.place = place;
            self.count += usize::from(is_attribute);
            if self.count > PAGE_ATTRIBUTES {
                return Err(TooDeep);
            }
        }
        Ok(())
    }

    /// The tokenizer ended a token at the end of the piece: the next one starts in a text.
    pub(crate) fn rest(&mut self) {
        self.place = Place::Text;
    }
}

/// Where `each` leads from `place`, and whether an attribute starts with it.
fn next(place: Place, each: u8) -> (Place, bool) {
    let next = match place {
        Place::Text if each == b'<' => Place::Open,
        Place::Open => match each {
            b'<' => Place::Open,
            b'/' => Place::OpenEnd,
            b'!' | b'?' => Place::Aside,
            _ if each.is_ascii_alphabetic() => Place::TagName,
            _ => Place::Text,
        },
        Place::OpenEnd => match each {
            b'>' => Place::Text,
            _ if each.is_ascii_alphabetic() => Place::TagName,
            _ => Place::Aside,
        },
        Place::Quoted(quote) if each == quote => Place::Between,
        Place::Text | Place::Aside | Place::Quoted(_) => place,
        // In a script `</script ` may be a part of the text, so it cannot be told what is quoted. Every word counts then,
        // which is never less than the attributes.
        Place::RawEnd(before) => {
            let is_first = is_space(before) || matches!(before, b'/' | b'"' | b'\'');
            return (Place::RawEnd(each), is_first && !is_space(each) && !matches!(each, b'/' | b'>'));
        }
        // From here on the place is in a tag, which this ends.
        _ if each == b'>' => Place::Text,
        Place::BeforeValue => match each {
            b'"' | b'\'' => Place::Quoted(each),
            _ if is_space(each) => place,
            _ => Place::Unquoted,
        },
        Place::Unquoted => {
            if is_space(each) {
                Place::Between
            } else {
                place
            }
        }
        _ if each == b'/' => Place::Between,
        Place::Name | Place::AfterName if each == b'=' => Place::BeforeValue,
        Place::Name | Place::AfterName if is_space(each) => Place::AfterName,
        Place::TagName | Place::Between if is_space(each) => Place::Between,
        Place::TagName | Place::Name => place,
        Place::AfterName | Place::Between => return (Place::Name, true),
    };
    (next, false)
}

/// What stands after the name in the first `</name` of `piece` that more follows than its `>`.
fn after_end_tag_name<'a>(piece: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    piece.iter().enumerate().filter(|(_, each)| **each == b'<').find_map(|(at, _)| {
        let rest = piece.get(at..)?.strip_prefix(b"</")?;
        let (found, rest) = rest.split_at_checked(name.len())?;
        let is_end =
            found.eq_ignore_ascii_case(name) && rest.first().is_some_and(|each| is_space(*each) || *each == b'/');
        is_end.then_some(rest)
    })
}
