# 002/06/02 — The demo module

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** modules

`commander-module-demo`, a made-up feature for development only: one action that shows a `List` view of the entries
under the cursor and requests nothing destructive. It is the first crate under `modules/` and the model the template
of plan 07 is written from. The design: [`../00-design.md`](../00-design.md), "The module kit", "A module".

## Consumes

Step 01: `ModuleHarness`, `check_module`, `check_outcome_texts`; plan 01: `Module`, `ModuleDescriptor`,
`ActionDescriptor`, `Applies`, `KeyChord`, `Locales`, `ModuleView`, `ViewBody`, `ListItem`, `Text`, `TextArg`,
`ModuleError`, `SourceError`; plan 02/01: `FakeFolderSource`.

## Files

- Root `Cargo.toml` — `members = ["app/tauri", "crates/*", "modules/*"]`.
- `modules/demo/Cargo.toml` — `commander-module-demo`, description "A made-up module that proves the path from a key
  to a view (development only)."; workspace fields; `[lints] workspace = true`; dependency `commander-core` only (no
  third-party crate: the module guard allows `serde`, `serde_json`, `thiserror`, `toml`, `tracing`, and it needs none);
  dev-dependency `commander-testing`.
- `modules/demo/src/lib.rs` — `#![forbid(unsafe_code)]`, `DemoModule`.
- `modules/demo/locales/en.json` — `demo.action.peek.name` ("Peek"), `demo.action.peek.description`,
  `demo.peek.title` (`{name}`), `demo.peek.item` (`{name}`), `demo.peek.item-with-size` (`{name}`, `{size}`),
  `demo.peek.empty`, `demo.peek.not-a-folder`.

## Produces

```rust
/// Peeks into the folder under the cursor.
pub struct DemoModule { descriptor: ModuleDescriptor }
impl DemoModule {
    /// The id `demo`, one action `demo.peek` (applies to an `Entry`, default key `F2`), no settings, its texts.
    pub fn new() -> Result<Self, DescriptorError>;
}
impl Module for DemoModule { .. }
```

`run`: the cursor's entry a folder → list it through `cx.folders` (cancel-checked) and show
`ModuleView { title: demo.peek.title, body: List }` (each entry `demo.peek.item`, a file `demo.peek.item-with-size`;
an empty folder one item `demo.peek.empty`); a file or a link → `Text` with `demo.peek.not-a-folder`; a source error
→ `ModuleError::Failed` with the source's text; a cancel → `ModuleError::Cancelled`. Never `request`, never
`navigate`.

## Tests

`modules/demo/src/lib.rs` `mod tests`, on the harness:

- Negative: `a_file_under_the_cursor_shows_not_a_folder`, `a_link_under_the_cursor_is_not_followed`,
  `an_unreadable_folder_fails_with_the_source_text` (`FakeFolderSource::disappear`), `a_cancelled_peek_ends_cancelled`,
  `peek_requests_no_operation`.
- Positive: `the_module_keeps_its_contract` (`check_module` is empty), `peeks_into_the_folder_under_the_cursor`
  (folders first, then files with sizes), `an_empty_folder_shows_empty`, `every_shown_text_is_its_own`.

## Checks

- `cargo nextest run -p commander-module-demo`
- `cargo clippy --workspace --all-targets -- -D warnings`, `npm run check:crate-deps` (a module: core only, no build
  script, no `std::process` or `std::env`), `npm run check:machete`

## Docs

- [`../../../architecture/README.md`](../../../architecture/README.md), "Crates": `commander-module-demo` built (dev
  only), under the `commander-module-<id>` row.

## Commit

`feat(modules): the demo module`

## Notes from the implementation

- The not-a-folder view names the entry (`demo.peek.title` with its name).
- A failed listing is passed through as `ModuleError::Source` and worded by the engine with `core.source.*`; the planned
  `demo.peek.failed` key was dropped, since it would have shown the raw error code. The demo has five texts.
