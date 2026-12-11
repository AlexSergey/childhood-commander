# Modules

How to add a feature: the files of a new module, what each holds, the one line that registers it and the checklist it
must pass. The template below is the demo module (`modules/demo`) reduced to its bones, and was proven by building a
module from this page alone. The design, "The module kit":
[`00-design.md`](../plans/002-base-architecture/00-design.md).

## The contract in short

A module is a crate `commander-module-<id>` in `modules/<id>/` that implements `Module` of `commander-core`: a
descriptor (id, actions, settings, texts, locales) and `run`.

A module may:

- **read** through the ports it is handed in `ModuleContext` (folders, the clock, its own settings, the cancel token,
  the user's `locale` for a name it proposes);
- **show** a typed view (`out.show(ModuleView { .. })`: text, list, progress), made of texts, never of strings; a
  question is asked, not shown (the engine's question, not a view);
- **ask** a form with `cx.ask(form_question(..))`: its own texts, the core's Cancel, the fields checked by the core
  before the module sees the values, a secret read only by `expose` and never shown (a module asks only a form; the
  engine asks every other question);
- **request an operation as data** (`Outcomes::request`, `Outcome::Request`); the engine runs it, the module never
  does, and it never asks: the executor asks every question (`file-operations` is the example: nine actions, each one
  `Operation`; the ninth, `move-to-new-folder`, has no key, is in the File menu and the right-click menu of items,
  proposes the new folder's name and requests `MoveToNewFolder`, whose name question the executor asks). It
  acts on `Target`: the panel's `folder`, the `other_folder` the other panel shows (where a copy or a move is proposed
  to go, without IO), the cursor and the selection;
- **navigate** a panel (`Outcome::Navigate`), inside the root of the panel's zone.

A module never:

- writes a file, starts a process, reads the environment or the network, or knows another module;
- emits a core key: every text it shows or fails with lies in its own namespace (`<id>.*`); a port failure is passed
  through as `ModuleError::Source(SourceError)` and the engine words it with its `core.source.*` texts;
- depends on a crate other than `commander-core` (and, outside tests, serde, serde_json, thiserror, toml, tracing).

The crate guard (`npm run check:crate-deps`, [`README.md`](./README.md)) fails on a module that depends on anything
else, reaches `std::process` or `std::env`, has a build script, or lacks `#![forbid(unsafe_code)]`. The engine and the
harness apply the same contract checks at run time.

## The template

Replace `<id>` (kebab-case, not `core`, such as `viewer`) and `<action>` (such as `open`), and `<Module>` with the
type's name (such as `ViewerModule`).

### `modules/<id>/Cargo.toml`

```toml
[package]
name = "commander-module-<id>"
description = "One sentence: what the module does."
version.workspace = true
edition.workspace = true
rust-version.workspace = true
publish.workspace = true
license.workspace = true

[lints]
workspace = true

[dependencies]
commander-core = { path = "../../crates/core" }

[dev-dependencies]
commander-testing = { path = "../../crates/testing" }
```

`modules/*` is a workspace member by glob; nothing else lists the crate.

### `modules/<id>/src/lib.rs`

```rust
//! One sentence: what the module does.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use commander_core::{
    ActionDescriptor, ActionId, Applies, DescriptorError, ERROR_INTERNAL, Locales, Module, ModuleContext,
    ModuleDescriptor, ModuleError, ModuleId, ModuleView, Outcomes, Target, Text, TextKey, ViewBody, core_text,
};

const TEXTS: [&str; 2] = ["<id>.<action>.title", "<id>.<action>.body"];

/// What the module does, in a few words.
#[derive(Debug)]
pub struct <Module> {
    descriptor: ModuleDescriptor,
}

impl <Module> {
    /// The id `<id>`, one action `<id>.<action>`, no settings, its texts.
    pub fn new() -> Result<Self, DescriptorError> {
        let outside = |id: &str| DescriptorError::OutsideNamespace { id: id.to_owned() };
        let id = ModuleId::new("<id>").map_err(|_| outside("<id>"))?;
        let action = ActionDescriptor {
            id: ActionId::new(&id, "<action>").map_err(|_| outside("<id>.<action>"))?,
            applies: Applies::Anywhere,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        };
        let locales = Locales::new(include_str!("../locales/en.json"));
        Ok(Self { descriptor: ModuleDescriptor::new(id, vec![action], Vec::new(), &TEXTS, locales)? })
    }
}

impl Module for <Module> {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    // A module asks only a form: `cx.ask(form_question(..))`, see "The contract in short".
    fn run(
        &self,
        _action: &ActionId,
        _target: &Target,
        _cx: &ModuleContext<'_>,
        out: &mut dyn Outcomes,
    ) -> Result<(), ModuleError> {
        out.show(ModuleView {
            title: text("<id>.<action>.title")?,
            body: ViewBody::Text { text: text("<id>.<action>.body")? },
        });
        Ok(())
    }
}

/// One of the module's own texts; the keys are constants, so a malformed one is an internal failure.
fn text(key: &str) -> Result<Text, ModuleError> {
    TextKey::new(key).map(Text::new).map_err(|_| ModuleError::Failed { reason: core_text(ERROR_INTERNAL) })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_testing::{FakeFolderSource, ModuleHarness, Node, check_module};

    use super::*;

    fn root() -> PathBuf {
        PathBuf::from("/fixture")
    }

    fn source(nodes: &[Node<'_>]) -> FakeFolderSource {
        FakeFolderSource::new(&root(), nodes).unwrap()
    }

    mod negative {
        use super::*;

        // Failures first: an unreadable folder, a cancelled run, a missing cursor, an operation never requested.
        // `ModuleHarness` options: `.cursor(name)`, `.select(&[names])`, `.setting(key, value)`, `.clock(secs)`,
        // `.cancelled()` and `.listing_fails(SourceError)`. A listing that fails is passed through, not worded:
        // `run(..)` is still `Ok(HarnessRun)`, and its `run.result` is `Err(ModuleError::Source(SourceError::Gone))`.
        #[test]
        fn an_unknown_action_is_refused() {
            let module = <Module>::new().unwrap();
            let harness = ModuleHarness::new(&module, source(&[]), &root());
            assert!(harness.run("nothing").is_err());
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_module_keeps_its_contract() {
            assert_eq!(check_module(&<Module>::new().unwrap()), []);
        }

        #[test]
        fn the_action_shows_its_text() {
            let module = <Module>::new().unwrap();
            let run = ModuleHarness::new(&module, source(&[]), &root()).run("<action>").unwrap();
            assert!(run.result.is_ok());
            assert_eq!(run.outcomes.len(), 1);
        }
    }
}
```

Every test goes through `ModuleHarness::run()`: it builds the `Target` the engine would, runs the action and applies
the contract checks of the engine (every text in the module's own namespace, core keys refused; every navigated
location inside the zone root), and returns `HarnessError` for a run that breaks them. Use `run_unchecked` only to look
at a module that is meant to break the contract. `HarnessRun::report()` is a stable plain-text report for golden
tests. Negative tests go first, in `mod negative`; positive ones in `mod positive`.

### `modules/<id>/locales/en.json`

```json
{
  "<id>.action.<action>.name": "Name of the action",
  "<id>.action.<action>.description": "One sentence for the list of actions.",
  "<id>.<action>.title": "A title",
  "<id>.<action>.body": "A line of text with {placeholders}."
}
```

The action's name and description keys follow the convention `<id>.action.<action>.name` and `.description`; a
setting's label is `<id>.<setting>.label`; every other key the module shows is listed in `TEXTS`. A translation is
added with `Locales::new(..).with(Locale::parse("ru")?, include_str!("../locales/ru.json"))` and must hold the same
keys and placeholders as English. Every key of `en.json` must be shown somewhere: `check_module` reports a key that
is neither a declared action's or setting's key nor listed in `TEXTS` as `ContractProblem::UnusedText`.

### `fixtures/sandboxes/<id>.toml`

The case file of a module `<id>`: `feature = "<id>"`, then the `[[case]]` tables, negatives first, each with its
entries under `home/`, its steps (`run` with the action `<id>.<name>`; a module that asks has `answer` steps that
answer its questions, secrets written `<secret>` in the goldens) and its `[case.expect]`. Its golden report is
`fixtures/sandboxes/golden/<id>.txt`, and what the core answered, for the UI's tests to play,
`fixtures/sandboxes/golden/<id>.json`, both written by `UPDATE_GOLDEN=1 npm run test:e2e:core`; its test is a line in
`sandboxes.rs`'s list of tested features; `npm run dev:sandbox -- <id>` tries it by hand. A case may also simulate a
volume (`[case.volume]`: its file system, case sensitivity, name length, file size bits, read only, Trash), lock a
file (`locked = true`), make a FIFO (`[[case.fifo]]`) and expect the permission bits (`mode`) or the lock (`locked`) of
a path. The rule and the runner:
[`testing.md`](../testing.md), "Sandboxes".

## Registering

Two lines, nothing else:

- `app/tauri/Cargo.toml`: `commander-module-<id> = { path = "../../modules/<id>" }`
- `app/tauri/src/compose.rs`, in `registry()`: `registry.register(Box::new(commander_module_<id>::<Module>::new()?))?;`

An action declares its default keys in `default_keys`, in order: several keys may run one action (the Trash on `F8`
and the forward `Delete` key), each becomes one binding of the keymap, and the action bar shows the first. The registry
refuses a module whose id is taken, whose texts fail the check, or that owns the keymap when another module already
does (one module owns it). A default key already bound (by the core's keymap, another module or an earlier key) is not
refused: the engine's merge does not use it.

An action also declares where it sits: `menu`, a `MenuPlace` (a menu of the closed `MenuId`, a group, an order in the
group), or `None` to stay out of the menu bar (the palette still lists it); and `context`, the right-click places it is
in (`ContextPlace`: `Entry`, `Selection`, `Background`). The core lays out the bar and the context menus from these,
the merged keymap and what the active panel allows. A right-click moves the cursor to its entry and makes that panel
the active one first, so a chosen item acts on the active panel, as its key does.

A module that owns the keymap (`hotkeys`, the only one) has no actions and declares `ModuleDescriptor::with_keymaps`
beside them: its presets, the reserved chords and the three settings (the preset choice, the hidden changes and the
hidden notice); `check_module` does not report `NoActions` for it. A provision is data only: the engine merges the
keymap, edits the lists and runs the user commands; the module's `run` is never called. An action's default key is
used only when the chosen preset and the user's changes leave it free. The options of a choice setting are texts of the
module's own (`<key>.option.<value>`, listed in `texts`), and a value that is a plural category (`one`, `other`) cannot
be an option, as the dictionary reads it as a plural form.

A module that owns the user commands (`commands`, one per app, as `hotkeys` owns the keymap; declared with
`ModuleDescriptor::with_user_commands`, `UserCommands`) has no actions and names four
of its own settings: the hidden list of commands (`Shape::UserCommands`), the hidden buttons (`Shape::Buttons`), the
hidden trusted definitions (`Shape::Trusted`) and the shown toggle of the button bar. Each is checked when the
descriptor is built, and `Shape::check` decodes the stored list, so a list with one bad entry is refused whole;
`check_module` does not report `NoActions` for it. The engine edits the list (`Engine::edit_user_commands`); the module
runs nothing.

A module for development only (such as `demo`) is registered under `#[cfg(debug_assertions)]`, so a release build does
not carry it; a shipped module is registered unconditionally. Today `hotkeys`, `file-operations` and `commands` are
registered in every build, then `demo` in a debug build (`module_ids()`:
`["hotkeys", "file-operations", "commands", "demo"]` in a debug build, `["hotkeys", "file-operations", "commands"]` in a
release one). A registered module needs its case file and its goldens (`every_registered_module_has_a_case_file`):
`file-operations` was registered by the step that added `file-operations.toml`.

## The checklist

- [ ] the id is kebab-case and is not `core`; the crate is `commander-module-<id>` in `modules/<id>/`;
- [ ] every key the module shows, fails with or declares lies in the namespace `<id>.*`; no `core.*` key;
- [ ] `check_module(&module)` is empty, in a test;
- [ ] no default key of an action is taken by the core, another module or another key of its own (the merge leaves
  a taken key out, so the action has fewer keys than it declares);
- [ ] the tests go through `ModuleHarness::run()`, the negative ones first, in separate blocks;
- [ ] the module's case file, negatives first, with its golden report and its line in `sandboxes.rs`;
- [ ] a failing port is passed through as `ModuleError::Source`, and `Cancelled` as `ModuleError::Cancelled`;
- [ ] no third-party crate outside the guard's list (serde, serde_json, thiserror, toml, tracing);
- [ ] the dictionary of every shipped locale passes `check_translation` (`check_module` runs it);
- [ ] `[lints] workspace = true`, `#![forbid(unsafe_code)]`, public items documented;
- [ ] the architecture's crate table gets no row: modules share the row `commander-module-<id>`;
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` and `npm run check:crate-deps` pass.
