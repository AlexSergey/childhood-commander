//! The places a command opens in a panel: the root of its zone and the Mac's standard folders.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A place a command opens: the root of the panel's zone, or a standard folder of the Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    /// The topmost folder of the zone the panel shows.
    Root,
    /// The user's home folder.
    Home,
    /// The Desktop folder of the home.
    Desktop,
    /// The Documents folder of the home.
    Documents,
    /// The Downloads folder of the home.
    Downloads,
    /// The Mac's Applications folder.
    Applications,
}

#[cfg(test)]
mod tests {
    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn an_unknown_place_does_not_deserialize() {
            assert!(serde_json::from_str::<Place>("\"elsewhere\"").is_err());
            assert!(serde_json::from_str::<Place>("\"Home\"").is_err());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn places_are_kebab_case_on_the_wire() {
            let wire: Vec<String> =
                [Place::Root, Place::Home, Place::Desktop, Place::Documents, Place::Downloads, Place::Applications]
                    .iter()
                    .map(|place| serde_json::to_string(place).unwrap())
                    .collect();

            assert_eq!(
                wire,
                ["\"root\"", "\"home\"", "\"desktop\"", "\"documents\"", "\"downloads\"", "\"applications\""]
            );
        }
    }
}
