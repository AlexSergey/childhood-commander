//! A keyboard preference the test sets.

use std::sync::Mutex;

use commander_core::{FunctionKeys, KeyboardSettings};

use crate::lock::locked;

/// A keyboard preference the test sets; implements `KeyboardSettings`.
#[derive(Debug)]
pub struct FixedKeyboard(Mutex<FunctionKeys>);

impl FixedKeyboard {
    /// A keyboard whose function keys are `keys`.
    pub fn new(keys: FunctionKeys) -> Self {
        Self(Mutex::new(keys))
    }

    /// Changes what the next read gives.
    pub fn set(&self, keys: FunctionKeys) {
        *locked(&self.0) = keys;
    }
}

impl KeyboardSettings for FixedKeyboard {
    fn function_keys(&self) -> FunctionKeys {
        *locked(&self.0)
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use super::super::*;

        #[test]
        fn set_changes_what_is_read() {
            let keyboard = FixedKeyboard::new(FunctionKeys::Standard);
            assert_eq!(keyboard.function_keys(), FunctionKeys::Standard);

            keyboard.set(FunctionKeys::Media);
            assert_eq!(keyboard.function_keys(), FunctionKeys::Media);
        }
    }
}
