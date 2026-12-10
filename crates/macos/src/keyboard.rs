//! The system's keyboard preferences.

use commander_core::{FunctionKeys, KeyboardSettings};

use crate::ffi::global_bool;

/// The global preference "Use F1, F2, etc. keys as standard function keys".
const FUNCTION_KEYS_STANDARD: &str = "com.apple.keyboard.fnState";

/// `NSUserDefaults.standardUserDefaults` `boolForKey: "com.apple.keyboard.fnState"` (found in the global domain):
/// true → `Standard`, false or absent → `Media`.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacKeyboard;

impl KeyboardSettings for MacKeyboard {
    fn function_keys(&self) -> FunctionKeys {
        if global_bool(FUNCTION_KEYS_STANDARD) { FunctionKeys::Standard } else { FunctionKeys::Media }
    }
}

#[cfg(test)]
mod tests {
    mod positive {
        use super::super::*;

        #[test]
        fn reading_the_preference_gives_one_of_the_two() {
            let read = MacKeyboard.function_keys();
            assert!(matches!(read, FunctionKeys::Standard | FunctionKeys::Media));
        }
    }
}
