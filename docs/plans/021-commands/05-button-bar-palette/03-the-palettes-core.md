# 021/05/03 — The palette's core

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, app, ui

The palette's matching and its one command, whole in this commit (an IPC change): the pure `rank` (letters in order,
case ignored, a run at a word's start above one inside a word, fewer runs above more) and `PaletteEntry` in the core;
`Engine::find_commands` lists every described command and every user command, titles resolved in the current locale,
ranked, ties broken by the recent list (04/03's `State.recent`, read here), then menu order; the command
`find_commands(query)` through the shell, the bindings and the UI's `ipc/`. Nothing is drawn yet (step 04). The design:
[`../00-design.md`](../00-design.md), "Goals" 6, "Implementation" ("The core: menus and the palette": `palette.rs`; "The
engine": the palette; "The shell": 29 commands); decisions 8 and 14; agent's call 19.

## Consumes

- 01/03: the merged keymap in `State.keys` (`MergedKeymap.bindings`).
- 02/01: `Described { command, title, description, applies, menu, context }`, `MenuPlace`, `MenuId`, the menu titles
  `core.menu.*`, `Availability::allows`; `Registry::described()` (the key editor's order).
- 02/02: the active panel's `Availability` (`crates/engine/src/menus.rs`).
- 04/01: `UserCommand { id, name, group, … }`, `UserCommand::applies()`, `KeyCommand::RunUserCommand`.
- 04/03: `State.recent: Vec<KeyCommand>` (newest first, at most `RECENT_RUNS` = 20, in memory), written by
  `start_action` and `start_user_command` through `State::remember_run`; `programs::user_commands_of`.
- 04/04: the user commands read from `commands.list`.
- The stack as built: `crates/engine/src/actions.rs` (`start_action`), `state.rs` (`State`), `engine.rs`
  (`Engine::dictionary`), `dictionary.rs` (`merged`), `crates/core/src/dictionary.rs` (`Dictionary::get`),
  `text.rs` (`Text`, `TextArg`); `app/tauri/src/{commands.rs, lib.rs}`, `build.rs`, `capabilities/default.json`,
  `tests/bindings.rs`, `tests/config.rs` (handler = manifest = capability = UI `COMMANDS`);
  `app/ui/src/ipc/{commands,index,mock}.ts`, `index.test.ts`.

## Files

- `crates/core/src/palette.rs` (new) — `rank`, `Ranked`, `PaletteEntry`; tests. `crates/core/src/lib.rs` — `mod
  palette;` and its exports.
- `crates/core/src/dictionary.rs` — `Dictionary::words`; tests.
- `crates/engine/src/palette.rs` (new) — `find_commands`; tests. `crates/engine/src/lib.rs` — `mod palette;`.
- `crates/engine/src/engine.rs` — `Engine::find_commands`; the merged dictionary of a locale factored out of
  `Engine::dictionary` into `fn dictionary_of(inner: &Inner, locale: &Locale) -> Result<Dictionary, CommandError>`,
  used by both.
- `app/tauri/src/commands.rs` — `find_commands` and its test; `lib.rs` — the handler after `run_user_command`;
  `build.rs` — `"find_commands"`; `capabilities/default.json` — `"allow-find-commands"`; `tests/bindings.rs` —
  `listed::<PaletteEntry>`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `app/ui/src/ipc/commands.ts` — `findCommands: 'find_commands'`; `index.ts` — `findCommands`; `index.test.ts` — its
  test; `mock.ts` — answers `[]`.

## Produces

```rust
// crates/core/src/palette.rs
/// One line of the palette.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PaletteEntry {
    pub command: KeyCommand,
    pub title: Text,
    /// The first chord the merged keymap binds to the command.
    pub chord: Option<KeyChord>,
    /// The titles of the menu and submenu it sits in, outermost first; empty when it has no menu place.
    pub place: Vec<Text>,
    /// Whether the active panel lets it run now.
    pub enabled: bool,
    /// The matched runs of the resolved title, `[start, end)` in characters (Unicode scalar values).
    pub marks: Vec<(u32, u32)>,   // [[0,1],[4,5]] on the wire, `Array<[number, number]>` in TypeScript
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ranked { pub score: u32, pub marks: Vec<(u32, u32)> }

/// Pure: whether `query`'s letters appear in `name` in order, and how well; `None` when they do not.
/// - Both are compared a character at a time in lower case (`char::to_lowercase`, its first character, so the indices
///   stay those of `name`); the query's whitespace is ignored. An empty query matches with score 0 and no marks.
/// - Each query character, in order, takes: the character right after the previous match when it is the same (the
///   run goes on); else the first word start after the previous match that is the same; else the first such
///   character after the previous match; else there is no match. A word start is index 0 or a character after one
///   that is not alphanumeric.
/// - `score = 1000 + 15 × (runs starting a word) − 10 × runs − min(first match's index, 50)`, saturating at 0.
pub fn rank(query: &str, name: &str) -> Option<Ranked>;

// crates/core/src/dictionary.rs
impl Dictionary {
    /// The text in words: its key's value with each `{name}` filled from its arguments (`Text` and `Path` as they
    /// are, `Count` as its digits, a nested `Text`… the `List` items' words joined by ", "); the key itself when the
    /// dictionary lacks it. Plural forms and units are the UI's; the palette's titles have none.
    pub fn words(&self, text: &Text) -> String;
}

// crates/engine/src/palette.rs (new)
/// The palette's lines for `query`; reads `State.recent` (04/03), never writes it.
pub(crate) fn find_commands(inner: &Inner, query: &str) -> Result<Vec<PaletteEntry>, CommandError>;

// crates/engine/src/engine.rs
impl Engine {
    /// The palette's lines for `query`, best first.
    pub fn find_commands(&self, query: &str) -> Result<Vec<PaletteEntry>, CommandError>;
}

// app/tauri/src/commands.rs
/// The command palette's lines for what the user typed.
#[tauri::command(async)]
pub(crate) fn find_commands(engine: State<'_, Engine>, query: String) -> Result<Vec<PaletteEntry>, Refusal> {
    engine.find_commands(&query).map_err(|error| error.refusal())
}
```

What `find_commands` lists, read under the lock, the dictionary resolved outside it:

- Every `Described` of `Registry::described()` (the core's commands, then every action), then every user command in
  the user's order (`title` `core.command.user.name { name }`, `applies` from `UserCommand::applies()`). The
  `RunAction` and `RunUserCommand` lines are the commands themselves; no line for `MoveCursor` is left out (the
  cursor moves are commands too).
- `chord`: the first binding of the merged keymap whose command is the line's; `enabled`: `Availability::allows` of
  the active panel for its `applies`; `place`: `[core.menu.<menu>]` for a described command with a `MenuPlace`,
  `[core.menu.commands, core.menu.user-commands]` for a user command at the user menu's top, then
  `core.command.user.name { name: group }` when it has a group; empty without a place.
- `marks` and the order: `rank(query, words(title))` in the current locale's merged dictionary; unmatched lines left
  out; best score first; a tie, the recently run first (by their place in `State.recent`), then menu order. An empty
  query: the recent list first, newest first, then every other line in menu order.
- **Menu order**: the described commands with a `MenuPlace` by `MenuId`'s order, then `group`, then `order`, then the
  title key; then those without a place in `described()` order; then the user commands in the user's order.

```ts
// app/ui/src/ipc/index.ts
export const findCommands = (query: string): Promise<readonly PaletteEntry[]> => call('findCommands', { query });
```

## Tests

- `crates/core/src/palette.rs`, `mod negative`: `letters_out_of_order_do_not_match`,
  `a_letter_the_name_lacks_does_not_match`, `a_query_longer_than_the_name_does_not_match`; `mod positive`:
  `an_empty_query_matches_with_no_marks`, `case_is_ignored`, `whitespace_in_the_query_is_ignored`,
  `a_run_at_word_starts_scores_above_one_inside_a_word` (`nf`: "New folder" 1010 above "Unfold" 989),
  `fewer_runs_score_above_more`, `a_run_goes_on_before_it_jumps_to_a_word_start`,
  `the_marks_are_the_runs_in_characters` (`nf` in "New folder" → `[(0, 1), (4, 5)]`),
  `marks_count_characters_not_bytes` (`ü` in "Über ü"), `the_entry_is_camel_case_with_marks_as_pairs`.
- `crates/core/src/dictionary.rs`, negative `a_missing_key_gives_the_key`; positive
  `words_fill_text_path_and_count_arguments`, `words_join_a_list`.
- `crates/engine/src/palette.rs`, negative: `an_unmatched_query_lists_nothing`,
  `an_entry_action_is_listed_disabled_without_a_cursor`, `a_refused_action_is_not_remembered`; positive:
  `an_empty_query_lists_the_recent_first_then_menu_order`, `a_tie_puts_the_recently_run_first`,
  `a_line_carries_its_first_chord_and_its_menu_place`, `a_command_without_a_place_has_an_empty_place`,
  `a_user_command_is_listed_by_its_name_under_commands_user_commands_and_its_group`,
  `a_user_command_run_comes_first_in_the_empty_query`, `the_title_is_matched_in_the_current_locale` (a test module
  with a second locale).
- `app/tauri/src/commands.rs`, positive `find_commands_lists_the_palette` (a ready engine, `""` → lines, the first
  `open-settings`… in menu order).
- `app/ui/src/ipc/index.test.ts`, positive `sends find_commands with the query`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:core` (no golden changes: the palette sends no event)

## Docs

`docs/architecture/README.md`: "Events and commands" — `find_commands` (`query`; the palette's lines, best first, the
recent list in memory only).

## Commit

`feat(core): the palette's matching and find_commands`

## Pre-flight

- `State.recent` and its writers are 04/03's (the controller's ruling): this step reads the list and adds no
  `remember`; the recent list's own tests (twenty kept, a repeat moved first) are 04/03's.
- The matching ignores case only (`char::to_lowercase`); diacritics are not folded (no new dependency). The design's
  `rank` text says so; `Dictionary::words` as added here is accepted.
- The command is the twenty-ninth.
