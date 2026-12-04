//! The four root types of the IPC render to TypeScript: every type they reach must derive `TS`, or this file does not
//! compile. The full list of generated types lives in the app's `bindings` test, not here.

use commander_core::{Dictionary, Event, Refusal, Snapshot};
use ts_rs::{Config, TS};

mod positive {
    use super::*;

    #[test]
    fn the_root_types_render_declarations() {
        let config = Config::new();

        for declaration in
            [Event::decl(&config), Snapshot::decl(&config), Refusal::decl(&config), Dictionary::decl(&config)]
        {
            assert!(declaration.starts_with("type "), "unexpected declaration: {declaration}");
        }
    }
}
