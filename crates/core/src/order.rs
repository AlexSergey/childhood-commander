//! The order of a panel: its sort, the keys its rows are compared by, and the byte key whose plain comparison puts
//! names in the order a panel lists them.

use std::cmp::Ordering;
use std::ffi::OsStr;

use crate::entry::{Entry, EntryKind, extension_of};
use crate::names::fold_name;
use crate::panel::{Sort, SortDirection, SortKey};
use crate::size::{ByteSize, Timestamp};

/// The whole order of a panel: its sort, and whether folders come before files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    /// What the rows are ordered by, and which way.
    pub sort: Sort,
    /// Whether folders come before files.
    pub folders_first: bool,
}

impl Default for Order {
    fn default() -> Self {
        Self { sort: Sort::default(), folders_first: true }
    }
}

/// What a row is compared by.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RowKey {
    folder: bool,
    name: Box<[u8]>,
    extension: Option<Box<[u8]>>,
    size: Option<ByteSize>,
    modified: Option<Timestamp>,
}

impl RowKey {
    fn of(entry: &Entry) -> Self {
        let folder = entry.kind == EntryKind::Folder;
        Self {
            folder,
            name: name_key(&entry.name, entry.os_name()),
            extension: extension_of(&entry.name, entry.kind).map(|extension| tokens(extension).into_boxed_slice()),
            size: (!folder).then(|| ByteSize::new(entry.size)),
            modified: entry.modified,
        }
    }
}

/// What the rows of one listing are compared by, computed once; by the entries' places in the slice.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowKeys(Vec<RowKey>);

impl RowKeys {
    /// The keys of `entries`, by place.
    pub fn of(entries: &[Entry]) -> Self {
        Self(entries.iter().map(RowKey::of).collect())
    }

    /// The places in `order`, each once. `counted`: the folders whose size is known, by place.
    pub fn order(&self, order: Order, counted: &[(u32, ByteSize)]) -> Vec<u32> {
        let mut sizes: Vec<Option<ByteSize>> = self.0.iter().map(|key| key.size).collect();
        for &(place, size) in counted {
            if let Some(slot) = usize::try_from(place).ok().and_then(|index| sizes.get_mut(index)) {
                *slot = Some(size);
            }
        }
        let count = u32::try_from(self.0.len()).unwrap_or(u32::MAX);
        let mut places: Vec<u32> = (0..count).collect();
        places.sort_by(|&left, &right| {
            let (left, right) = (left as usize, right as usize);
            compare(order, (&self.0[left], sizes[left]), (&self.0[right], sizes[right]))
        });
        places
    }

    /// The keys re-arranged as the entries are.
    #[must_use]
    pub fn arranged(self, places: &[u32]) -> Self {
        Self(arranged((0..).zip(self.0), places))
    }
}

/// The items, each given with its place, in the order of `places`. A place given twice or out of range yields nothing.
pub fn arranged<T>(items: impl IntoIterator<Item = (u32, T)>, places: &[u32]) -> Vec<T> {
    let mut slots: Vec<Option<T>> = Vec::new();
    for (place, item) in items {
        let Ok(index) = usize::try_from(place) else { continue };
        if index >= slots.len() {
            slots.resize_with(index + 1, || None);
        }
        slots[index] = Some(item);
    }
    places.iter().filter_map(|&place| slots.get_mut(usize::try_from(place).ok()?)?.take()).collect()
}

fn compare(order: Order, left: (&RowKey, Option<ByteSize>), right: (&RowKey, Option<ByteSize>)) -> Ordering {
    let ((left_row, left_size), (right_row, right_size)) = (left, right);
    let folders = if order.folders_first { right_row.folder.cmp(&left_row.folder) } else { Ordering::Equal };
    let descending = order.sort.direction == SortDirection::Descending;
    let turned = |ordering: Ordering| if descending { ordering.reverse() } else { ordering };
    let by_key = match order.sort.key {
        SortKey::Name => turned(left_row.name.cmp(&right_row.name)),
        SortKey::Extension => known_first(left_row.extension.as_ref(), right_row.extension.as_ref(), turned),
        SortKey::Size => known_first(left_size.as_ref(), right_size.as_ref(), turned),
        SortKey::Modified => known_first(left_row.modified.as_ref(), right_row.modified.as_ref(), turned),
    };
    folders.then(by_key).then_with(|| left_row.name.cmp(&right_row.name))
}

/// Known values compare (turned when descending); a known value comes before an unknown one in both directions.
fn known_first<T: Ord>(left: Option<&T>, right: Option<&T>, turned: impl Fn(Ordering) -> Ordering) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => turned(left.cmp(right)),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// A text as bytes whose plain comparison is the order the names of a panel have.
#[must_use]
pub fn text_order_key(text: &str) -> Box<[u8]> {
    name_key(text, OsStr::new(text))
}

/// A name as bytes whose plain comparison is the order of names: its tokens, `0`, then the exact name's bytes.
pub(crate) fn name_key(name: &str, exact: &OsStr) -> Box<[u8]> {
    let mut key = tokens(name);
    key.push(END);
    key.extend_from_slice(exact.as_encoded_bytes());
    key.into_boxed_slice()
}

const END: u8 = 0;
const PUNCTUATION: u8 = 1;
const NUMBER: u8 = 2;
const LETTER: u8 = 3;

/// The tokens alone: case folded by `fold_name`, a run of digits by its value, an accented letter as its base letter.
fn tokens(text: &str) -> Vec<u8> {
    let folded = fold_name(text);
    let mut out = Vec::with_capacity(folded.len() * 2);
    let mut chars = folded.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '0'..='9' => {
                let mut digits = String::from(c);
                while let Some(next) = chars.next_if(char::is_ascii_digit) {
                    digits.push(next);
                }
                let significant = digits.trim_start_matches('0');
                let count = u32::try_from(significant.len()).unwrap_or(u32::MAX);
                out.push(NUMBER);
                out.extend_from_slice(&count.to_be_bytes());
                out.extend_from_slice(significant.as_bytes());
            }
            '\u{300}'..='\u{36f}' => {}
            // `и` followed by U+0306 is `й`: the guard takes the mark.
            'и' if chars.next_if_eq(&'\u{306}').is_some() => push_letter(&mut out, 'й'),
            c if c.is_alphanumeric() => push_letter(&mut out, base_letter(c)),
            c => {
                out.push(PUNCTUATION);
                push_char(&mut out, c);
            }
        }
    }
    out
}

fn push_letter(out: &mut Vec<u8>, letter: char) {
    out.push(LETTER);
    push_char(out, letter);
}

fn push_char(out: &mut Vec<u8>, c: char) {
    let mut buffer = [0; 4];
    out.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
}

/// The letter without its accents; itself for any other character.
fn base_letter(letter: char) -> char {
    match letter {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'ạ' | 'ả' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' | 'ắ'
        | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ẹ' | 'ẻ' | 'ẽ' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => {
            'e'
        }
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' => 'h',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ǐ' | 'ỉ' | 'ị' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ŏ' | 'ő' | 'ǒ' | 'ơ' | 'ọ' | 'ỏ' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ớ'
        | 'ờ' | 'ở' | 'ỡ' | 'ợ' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => 's',
        'ţ' | 'ť' | 'ț' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ǔ' | 'ư' | 'ụ' | 'ủ' | 'ứ' | 'ừ' | 'ử' | 'ữ'
        | 'ự' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' | 'ỳ' | 'ỵ' | 'ỷ' | 'ỹ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'ά' => 'α',
        'έ' => 'ε',
        'ή' => 'η',
        'ί' | 'ϊ' | 'ΐ' => 'ι',
        'ό' => 'ο',
        'ύ' | 'ϋ' | 'ΰ' => 'υ',
        'ώ' => 'ω',
        'ѐ' | 'ё' => 'е',
        'ѝ' => 'и',
        'ї' => 'і',
        'ў' => 'у',
        'ѓ' => 'г',
        'ќ' => 'к',
        other => other,
    }
}

#[cfg(test)]
mod tests;
