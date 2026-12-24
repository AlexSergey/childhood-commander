//! The reader of JSON (RFC 8259): a loop, never a recursion, that allocates nothing for a value.

use std::str::Chars;

use commander_core::{CancelToken, TreeKind};

use crate::tree::{Growing, LOOK, NoTree, Span, fault};

#[cfg(test)]
mod tests;

/// The nodes of `text`.
pub(crate) fn read(text: &str, cancel: &CancelToken) -> Result<Growing, NoTree> {
    let mut nodes = Growing::default();
    Scanner { text, at: 0, look_at: 0, cancel }.document(&mut nodes)?;
    Ok(nodes)
}

/// What may come next, white space aside.
#[derive(Clone, Copy)]
enum Next {
    Value,
    /// The first item, or the end of an empty array.
    FirstItem,
    /// The first name, or the end of an empty object.
    FirstName,
    Name,
    /// A comma or the end of the branch; outside of the root the end of the text.
    AfterValue,
}

struct Scanner<'a> {
    text: &'a str,
    /// The byte to be read next.
    at: usize,
    /// Where the token is looked at next.
    look_at: usize,
    cancel: &'a CancelToken,
}

impl Scanner<'_> {
    fn document(&mut self, nodes: &mut Growing) -> Result<(), NoTree> {
        let mut next = Next::Value;
        let mut name = None;
        loop {
            self.white_space()?;
            next = match (next, self.byte()) {
                (Next::AfterValue, None) if nodes.within().is_none() => return Ok(()),
                (Next::AfterValue, Some(b',')) => match nodes.within() {
                    Some(TreeKind::Object) => self.past(Next::Name),
                    Some(_) => self.past(Next::Value),
                    None => return Err(self.fault()),
                },
                (Next::AfterValue | Next::FirstItem, Some(b']')) if nodes.within() == Some(TreeKind::Array) => {
                    self.end(nodes)
                }
                (Next::AfterValue | Next::FirstName, Some(b'}')) if nodes.within() == Some(TreeKind::Object) => {
                    self.end(nodes)
                }
                (Next::Name | Next::FirstName, Some(b'"')) => {
                    name = Some(self.string()?);
                    self.white_space()?;
                    self.expect(b':')?;
                    Next::Value
                }
                (Next::Value | Next::FirstItem, Some(first)) => self.value(first, name.take(), nodes)?,
                _ => return Err(self.fault()),
            };
        }
    }

    /// Reads a value whose first byte is `first`, of a branch no more than its begin.
    fn value(&mut self, first: u8, name: Option<Span>, nodes: &mut Growing) -> Result<Next, NoTree> {
        let from = self.at;
        let kind = match first {
            b'{' => {
                nodes.begin(TreeKind::Object, name, from)?;
                return Ok(self.past(Next::FirstName));
            }
            b'[' => {
                nodes.begin(TreeKind::Array, name, from)?;
                return Ok(self.past(Next::FirstItem));
            }
            b'"' => self.string().map(|_| TreeKind::Text)?,
            b'-' | b'0'..=b'9' => self.number().map(|()| TreeKind::Number)?,
            b't' => self.word("true").map(|()| TreeKind::Flag)?,
            b'f' => self.word("false").map(|()| TreeKind::Flag)?,
            b'n' => self.word("null").map(|()| TreeKind::Null)?,
            _ => return Err(self.fault()),
        };
        nodes.leaf(kind, name, Span::new(from, self.at))?;
        Ok(Next::AfterValue)
    }

    fn end(&mut self, nodes: &mut Growing) -> Next {
        self.at += 1;
        nodes.end(self.at);
        Next::AfterValue
    }

    /// `next`, past the byte that is there.
    fn past(&mut self, next: Next) -> Next {
        self.at += 1;
        next
    }

    /// What is between the quotes, the first of which is there.
    fn string(&mut self) -> Result<Span, NoTree> {
        self.at += 1;
        let from = self.at;
        loop {
            self.look()?;
            match self.byte() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(Span::new(from, self.at - 1));
                }
                Some(b'\\') => self.escape()?,
                Some(0x20..) => self.at += 1,
                Some(_) | None => return Err(self.fault()),
            }
        }
    }

    fn escape(&mut self) -> Result<(), NoTree> {
        self.at += 1;
        match self.byte() {
            Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => self.at += 1,
            Some(b'u') => {
                self.at += 1;
                for _ in 0..4 {
                    self.byte().filter(u8::is_ascii_hexdigit).ok_or_else(|| self.fault())?;
                    self.at += 1;
                }
            }
            _ => return Err(self.fault()),
        }
        Ok(())
    }

    fn number(&mut self) -> Result<(), NoTree> {
        self.skip(|byte| byte == b'-');
        if !self.skip(|byte| byte == b'0') {
            self.digits()?;
        }
        if self.skip(|byte| byte == b'.') {
            self.digits()?;
        }
        if self.skip(|byte| matches!(byte, b'e' | b'E')) {
            self.skip(|byte| matches!(byte, b'+' | b'-'));
            self.digits()?;
        }
        Ok(())
    }

    /// At least one digit.
    fn digits(&mut self) -> Result<(), NoTree> {
        if !self.skip(|byte| byte.is_ascii_digit()) {
            return Err(self.fault());
        }
        while self.skip(|byte| byte.is_ascii_digit()) {
            self.look()?;
        }
        Ok(())
    }

    fn word(&mut self, word: &str) -> Result<(), NoTree> {
        word.bytes().try_for_each(|byte| self.expect(byte))
    }

    fn white_space(&mut self) -> Result<(), NoTree> {
        self.look()?;
        while self.skip(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r')) {
            self.look()?;
        }
        Ok(())
    }

    fn expect(&mut self, byte: u8) -> Result<(), NoTree> {
        if self.skip(|there| there == byte) { Ok(()) } else { Err(self.fault()) }
    }

    /// Goes past the byte that is there when it `is` one of those; whether it is.
    fn skip(&mut self, is: impl Fn(u8) -> bool) -> bool {
        let is_there = self.byte().is_some_and(is);
        self.at += usize::from(is_there);
        is_there
    }

    fn byte(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    /// Looks at the token once in `LOOK` bytes, whatever they are.
    fn look(&mut self) -> Result<(), NoTree> {
        if self.at < self.look_at {
            return Ok(());
        }
        self.look_at = self.at + LOOK;
        if self.cancel.is_cancelled() { Err(NoTree::Cancelled) } else { Ok(()) }
    }

    /// What is there is wrong.
    fn fault(&self) -> NoTree {
        fault(self.text, self.at, self.cancel)
    }
}

/// What is between the quotes of a text that was read.
pub(crate) fn unquoted(source: &str) -> &str {
    source.strip_prefix('"').and_then(|source| source.strip_suffix('"')).unwrap_or(source)
}

pub(crate) fn has_escapes(written: &str) -> bool {
    memchr::memchr(b'\\', written.as_bytes()).is_some()
}

/// The characters of a text that was read, its escapes read; one that is half of a pair is U+FFFD.
pub(crate) fn unescaped(written: &str) -> impl Iterator<Item = char> + '_ {
    let mut left = written.chars();
    std::iter::from_fn(move || match left.next()? {
        '\\' => Some(match left.next()? {
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => coded(&mut left),
            other => other,
        }),
        other => Some(other),
    })
}

/// The character whose code is next, with the other half of its pair when it is there.
fn coded(left: &mut Chars<'_>) -> char {
    let first = unit(left);
    let mut after = left.clone();
    if (0xd800..0xdc00).contains(&first) && after.next() == Some('\\') && after.next() == Some('u') {
        let second = unit(&mut after);
        if (0xdc00..0xe000).contains(&second) {
            *left = after;
            let code = 0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00);
            return char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
        }
    }
    char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER)
}

/// The four hex digits that are next.
fn unit(left: &mut Chars<'_>) -> u32 {
    left.by_ref().take(4).fold(0, |unit, digit| unit * 16 + digit.to_digit(16).unwrap_or(0))
}
