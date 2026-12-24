//! The names the links of a document go to its headings by.

use std::collections::HashMap;

use commander_core::{composed, is_mark};

/// The names given so far, each with the last number that was added to it.
#[derive(Default)]
pub(crate) struct Anchors {
    given: HashMap<String, usize>,
}

impl Anchors {
    /// The name of a heading that says `text`, in the form of `composed`; no other heading has it.
    pub(crate) fn name(&mut self, text: &str) -> String {
        let plain: String = text
            .trim()
            .chars()
            .flat_map(char::to_lowercase)
            .map(|each| if each.is_whitespace() { '-' } else { each })
            .filter(|each| each.is_alphanumeric() || is_mark(*each) || matches!(each, '-' | '_'))
            .collect();
        let plain = composed(&plain).into_owned();
        let Some(mut number) = self.given.get(&plain).copied() else {
            self.given.insert(plain.clone(), 0);
            return plain;
        };
        let name = loop {
            number += 1;
            let name = format!("{plain}-{number}");
            if !self.given.contains_key(&name) {
                break name;
            }
        };
        self.given.insert(plain, number);
        self.given.insert(name.clone(), 0);
        name
    }
}
