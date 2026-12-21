# 010/04/02 — Completion

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, app, ui, docs

The Go to folder field completes as typed: each change asks the core, which lists the folder of the text on a worker
and answers the folders whose name starts with the rest; the field shows them under it and Tab takes their common
start. A later text overtakes an earlier one, which is never sent. The design: [`../00-design.md`](../00-design.md),
`complete_folder`, `FolderCompletions`, `FieldViewKind::Text.completes`, "The UI" (`use-completions.ts`), "Limits".

**After this step** the user completes a path with Tab and the list under the field, as in Finder's Go to Folder.

## Consumes

- 04/01: `GO_TO_FIELD`, `expand_path`, `TextRule::Folder`, `Asker::GoTo(GoToAsk { panel, folder })`, `go_to_question`.
- 01/01: `NavigationState` (`State.navigation`), which gains the completion's token here.
- As built: `ZoneTable::zone_at`, `ports.zones.source(key)`, `inner.readers.enter`, `inner.workers.spawn`,
  `CancelToken`, `fold_name`, `QuestionQueue::shown`, the question kit's suggestion list (`question-fields.tsx`,
  `mk-field-suggestions`).

## Files

- `crates/core/src/form.rs` (`FieldViewKind::Text.completes`), `crates/core/src/event.rs`, `crates/core/src/go_to.rs`
  (`COMPLETIONS`, `completion_of`), every literal `FieldViewKind::Text { .. }` with all its fields (core tests,
  `crates/engine/tests/it/{lists,select_by_mask}.rs`, `crates/operations/tests/it/rename.rs`, `crates/control/src/
  {tools/reads.rs,player/values.rs}`, `modules/demo/src/ask.rs`, `crates/e2e/tests/it/lines/mod.rs` where it builds
  one).
- `crates/engine/src/navigation/go_to.rs` (`complete_folder`, the worker), `crates/engine/src/navigation.rs`
  (`NavigationState.completion`), `crates/engine/src/engine.rs`, `crates/engine/tests/it/go_to.rs`.
- `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json`, `app/tauri/tests/bindings.rs`,
  `app/ui/src/ipc/bindings.generated.ts` (regenerated).
- `app/ui/src/ipc/{commands,index}.ts`, `app/ui/src/state/{core-state,reduce}.ts` and `reduce.test.ts`,
  `app/ui/src/logic/use-completions.ts` (new) and its test, `app/ui/src/logic/{models,question-model}.ts`,
  `app/ui/src/logic/use-question.ts`, `app/ui/src/kit/contract.ts` (no new component: the field's props),
  `app/ui/src/themes/modern/question-fields.tsx` and its test, `app/ui/src/test/{questions,fixtures}.ts`,
  `app/ui/src/test/plain-kit/index.tsx`, `app/ui/src/locales/en.json`, `app/ui/e2e/go-to-folder.spec.ts`,
  `app/ui/e2e/fixtures/questions.ts`.

## Produces

```rust
// crates/core/src/form.rs, FieldViewKind::Text
        /// The field completes a folder's path as typed (`complete_folder`): true for `TextRule::Folder` alone.
        completes: bool,

// crates/core/src/go_to.rs
/// The most completions sent for one text.
pub const COMPLETIONS: usize = 50;

/// Pure: the text before and after its last `/` (`("", text)` without one).
pub fn split_completion(text: &str) -> (&str, &str);

/// Pure: of `names` (the folders of the listed folder), those whose folded name starts with the folded `rest`, a name
/// starting with `.` only when `rest` does, in name order (folded, then exact), the first `COMPLETIONS`, each written
/// `head` + name + `/`; and their longest common start when it is longer than `head` + `rest` (in chars).
pub fn completion_of(head: &str, rest: &str, names: &[String]) -> (Vec<String>, Option<String>);

// crates/core/src/event.rs, Event
    /// The answer to `complete_folder` for `text` (a later text overtakes it: the UI drops one whose `text` is not
    /// the field's).
    #[serde(rename_all = "camelCase")]
    FolderCompletions { question: QuestionId, text: String, items: Vec<String>, common: Option<String> },
// → {"type":"folder-completions","question":4,"text":"~/Do","items":["~/Documents/","~/Downloads/"],"common":"~/Do"}

// crates/engine/src/navigation.rs, NavigationState
    /// The token of the running completion; a new one cancels it.
    pub(crate) completion: Option<CancelToken>,

// crates/engine/src/engine.rs
impl Engine {
    /// Lists, on a worker, the folder of `text` (what is before its last `/`) and answers `FolderCompletions`: the
    /// folders whose name starts with the rest, case folded, in name order, at most 50, written whole with a `/`.
    /// `UnknownQuestion` when `question` is not a shown Go to folder.
    pub fn complete_folder(&self, question: QuestionId, text: String) -> Result<(), CommandError>;
}
```

- **Under the lock**: `UnknownQuestion` unless `state.questions.shown()` is `(question, _, Asker::GoTo(ask))`. The
  folder is `expand_path(head, &ask.folder, home)` (`head` empty → `ask.folder`); a problem, or no `zone_at`, answers
  `FolderCompletions` with no items at once, no worker. Else the old token is cancelled, a new one kept in
  `navigation.completion`, and the worker `commander-completion` started after the lock.
- **The worker**: `source.list(folder, token, sink)` inside `readers.enter(&key)`, `catch_unwind` as a listing does;
  the names of `EntryKind::Folder` entries (a link is no folder) to `completion_of`. Then under the lock, only while
  the token is the one kept, not cancelled, and the same question is shown: `FolderCompletions` queued, the token
  dropped. A listing that fails answers no items. A cancelled one sends nothing.
- `Field::view` sets `completes` from the rule (`matches!(rule, TextRule::Folder { .. })`).
- **IPC**: `complete_folder(question, text)` (`allow-complete-folder`, `COMMANDS.completeFolder`, `completeFolder`).
- **The UI**: `CoreState.completions: { question, text, items, common } | null`, set by `folder-completions`, dropped
  by `question-closed`. `useCompletions(field, question)` calls `completeFolder` on each change of a `completes` field
  and returns `{ items, common }` only for the field's current text. `FieldModel` (`kind: 'text'`) gains
  `completions: readonly string[]` and `complete: (() => void) | null` (Tab: the field's value becomes `common`;
  `null` without one). The kit's text field draws `completions` in the list under it (as the suggestions, labelled
  `ui.question.completions`); a click or Enter on one sets the value; Tab calls `complete` when it is not `null`, else
  moves the focus as today.

| Key | English |
| --- | --- |
| `ui.question.completions` | Folders |

## Tests

`crates/core/src/go_to.rs`, negative: `no_name_starts_with_the_rest_gives_nothing`,
`a_dot_name_is_offered_only_for_a_dot`, `no_more_than_fifty_are_given`. Positive:
`completions_are_written_whole_with_a_slash`, `the_common_start_is_given_when_it_is_longer`,
`a_text_without_a_slash_completes_from_the_start`.

`crates/core/src/form.rs`: `only_a_folder_field_completes`.

`crates/engine/tests/it/go_to.rs`, negative: `a_completion_overtaken_is_not_sent` (`FakeFolderSource::with_held` on the
first folder; a second text answered; the gate opened; one `FolderCompletions`, the second's),
`a_completion_for_a_question_not_shown_is_refused` (`UnknownQuestion`), `a_text_outside_every_zone_completes_nothing`,
`files_and_links_are_never_completions`. Positive: `completions_are_folders_starting_with_the_rest` (`~/d` →
`~/docs/`, case folded, in name order), `a_relative_text_completes_from_the_panels_folder`.

`app/ui/src/logic/use-completions.test.tsx`, negative: "an answer for another text is dropped", "a field that does not
complete asks nothing"; positive: "each change asks the core", "Tab takes the common start". `reduce.test.ts`:
`folder-completions` is kept, `question-closed` drops it. `question-fields.test.tsx`: the completions are listed under a
completing field. `app/ui/e2e/go-to-folder.spec.ts`, positive: "typing lists the folders, Tab completes".

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-control -p commander-operations -p
  commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read: `completes`,
  `folder-completions`
- `npm run test:e2e:core` (every golden unchanged)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/state src/logic src/themes src/kit` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only, then `npm run test:e2e:ui`

## Docs

`docs/architecture/README.md`: "Events and commands" — `complete_folder` (`question`, `text`) and `FolderCompletions`;
the engine's threads — `commander-completion` (one at a time, a new text cancels the old; never under the lock).

## Commit

`feat(engine): the path of Go to folder completed as typed`

## Pre-flight

- The worker holds no lock while it lists; it takes the lock once, to queue its answer.
- A completion lists the folder's whole listing, never the panel's rows: the filter and the hidden setting do not
  apply (a hidden folder is offered when its name matches; a dot name only for a dot, as the rest asks).
- A network volume's listing goes through `LimitedSource` and its limit, as a panel's does.
- No sandbox step asks a completion, so no golden records `FolderCompletions` and `lines/mod.rs` needs no line for it.
- The worker's body is inside `catch_unwind(AssertUnwindSafe(..))`, as a listing's is; it waits on nothing but its
  listing and its cancel token.
