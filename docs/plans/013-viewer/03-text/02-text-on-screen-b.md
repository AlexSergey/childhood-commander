# 013/03/02b — Text on screen, part B: the line numbers, the encoding and the wrap

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, modules, control,
app, ui, docs

The number of each line and the line endings come from an index built on a thread of its own; the encoding is chosen by
hand; long lines wrap or run to the side. The design: [`../00-design.md`](../00-design.md), "The engine" (Threads), "The
core" (`TextBody`), "Settings", "The keys", "Limits"; agent's calls 4 and 36.

**After this step** a text has its numbers as soon as the index has passed them, whatever its size, and a wrong guess of
the encoding is one key from right.

## Consumes

- 03/02 part A: `Show`, `ViewerPlace`, `TextBody`, `TextRow`, `text_body`, `TextShown`, the session's place and request
  numbers, `useTextRows`, `TextRows`, `viewer_text.rs`, `viewer-text.spec.ts`.
- 03/01: `ENCODINGS`, `TextEncoding::named`, `LineIndex::{take, finish, line_at, offset_of, lines, read_to, endings}`,
  `INDEX_BLOCK`, `LineEndings`.
- 01/03: `FactView`, `Held` and `Viewers.away`, the rule for `Changed`. 01/04: `ViewerAct`, the table of the presets,
  `NOT_EXPOSED`, `viewerCommand`.
- 02/04: `CoreSection::Viewer`. As built: `Throttle` (`crates/engine/src/sizes.rs`), `updateSetting`.

## Files

- `crates/core/src/viewer/{request,view}.rs`, `crates/core/src/{texts,commands,keymap}.rs`,
  `crates/core/src/settings/{mod,core_settings}.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer.rs`, `crates/engine/src/viewer/{session,worker,info,text}.rs`, `viewer/lines.rs` (new, the
  index's thread); `crates/engine/tests/it/viewer_text.rs`.
- `modules/hotkeys/src/presets.rs`; `crates/control/src/tools.rs`, `crates/e2e/tests/it/agent/reads.rs` (its list).
- `app/tauri/tests/bindings.rs`, the bindings; the goldens that hold the keymap or the settings.
- `app/ui/src/logic/{use-text-rows,use-viewer,use-viewer-keys,viewer-command,models}.ts`, `kit/contract.ts`,
  `themes/modern/{text-rows.tsx,text-rows.css}`, `test/plain-kit/index.tsx`, `locales/en.json`, their tests;
  `app/ui/e2e/{viewer-text,settings}.spec.ts`, `e2e/fixtures/viewer.ts`, `core-mock.ts`, the screenshots.

## Produces

```rust
SetEncoding { viewer: ViewerId, encoding: Option<String> },                 // `None` guesses again
ViewerPlace::Line { line: u64 }                                             // from 1; past the last one: the last row
TextBody { …, pub endings: LineEndings, pub encodings: Vec<String> }        // `ENCODINGS`, for the list
TextRow { …, pub line: Option<u64> }                                        // `None` until known, and on a row that goes on
ViewerAct::{Wrap, Encoding}
pub const VIEWER_WRAP_SETTING: &str = "core.viewer.wrap";                   // toggle, on, section Viewer
```

- **The index's thread** (`commander-viewer-index`, `viewer/lines.rs`) starts when the text is first shown. It reads a
  block with no lock held, then gives it to the `LineIndex` under the index's own lock; it looks at its token before and
  after each read. It goes on while another mode is shown and ends with the session.
- **It tells the worker twice at most**: when it has passed the end of the window shown, and when it is done. The worker
  then fills in `line`, `endings` and the facts and publishes the same window, its anchor unchanged; nothing jumps.
- `Line` waits in the worker until the index has the line or its end; a newer `Show` takes its place.
- **`Viewers.away`** counts a closed session until the last of its threads is back: this one takes a clone of `Held`.
- Its body is in `catch_unwind`: a panic ends the index as a failed read does.
- **A failed read** of the index ends it: no numbers, no failure on screen. `Changed` is told to the worker, which looks
  at the file again by 01/03's rule and starts the index anew.
- **SetEncoding**: a name that is not in `ENCODINGS` changes nothing. The place stays: the row that holds the old
  anchor. The index starts anew on the same thread.
- **Facts**, after 01/03's: Encoding (`encoding.guessed` when guessed, else `fact.value`), Line endings (LF, CRLF and CR
  as they are, `Text`), Lines (a `Count`, when the index is done).
- **Keys**, the same in both presets: `viewer-wrap` `w`, `viewer-encoding` `e`. Both in `NOT_EXPOSED` (now 24): the
  window's own.
- **UI.** `wrap` turns the setting over (`updateSetting`); without it `white-space: pre` and a sideways scroll. The
  number stands in a column of its own, `aria-hidden`, as wide as the largest shown. Under the rows a line says the
  encoding and the endings; the encoding is a `<select>` with "Detect" first, and `e` puts the focus in it; Escape gives
  it back.

| Key                                                 | English                                                                              |
| --------------------------------------------------- | ------------------------------------------------------------------------------------ |
| `core.viewer.fact.encoding`, `.endings`, `.lines`   | Encoding · Line endings · Lines                                                      |
| `core.viewer.encoding.guessed`                      | {encoding}, detected                                                                 |
| `core.viewer.endings.mixed`, `.none`                | Mixed · None                                                                         |
| `core.viewer.wrap.label`, `.description`            | Wrap long lines · A line wider than the viewer goes on below instead of to the side. |
| `core.command.viewer-wrap.name`, `.description`     | Wrap Long Lines · Wraps long lines in the viewer, or lets them run to the side.      |
| `core.command.viewer-encoding.name`, `.description` | Encoding… · Chooses the encoding the text is read in.                                |
| `ui.viewer.encoding`, `ui.viewer.detect`            | Encoding · Detect                                                                    |

## Tests

`crates/engine/tests/it/viewer_text.rs`, negative: `an_unknown_encoding_changes_nothing`,
`the_index_stops_at_the_close`, `a_disk_that_holds_the_index_gets_no_second_thread` (five encodings set while the gate
is closed), `a_closed_session_is_away_until_its_index_is_back`, `a_failed_index_leaves_the_text`,
`a_line_past_the_last_is_the_last_row`, `a_line_waited_for_is_dropped_by_a_newer_place`,
`numbers_that_come_keep_the_anchor`, `rows_do_not_wait_for_a_number_that_has_to_be_read`,
`a_window_inside_one_line_is_neither_read_nor_told_again_for_its_number`, `no_block_is_begun_while_rows_are_read`.
Positive: `numbers_come_with_the_index`, `the_number_of_rows_that_overlap_those_shown_is_not_read`,
`a_row_that_goes_on_has_no_number`,
`goes_to_a_line`, `another_encoding_keeps_the_place`, `detects_again`, `the_facts_tell_encoding_endings_and_lines`.
Core: the setting's place in `core_settings()`; the control's test of `NOT_EXPOSED`; the presets' test.

UI, negatives first: `use-text-rows.test.tsx` (numbers that come move nothing), `text-rows.test.tsx` (the column of the
numbers is hidden from a reader; Escape in the list of encodings gives the focus back), `viewer-command.test.ts` (`wrap`
turns the setting). Playwright, `viewer-text.spec.ts`: the encoding by the keyboard; `w`; the row at the top stays when
the window slides without the wrap; the bar below, its keys and its place; a right-to-left line; one screenshot wrapped,
one not.

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-core -p commander-engine -p commander-control -p commander-app -p
  commander-module-hotkeys --locked`
- `UPDATE_GOLDEN=1 npm run test:e2e:core` (the keymap of the viewer and its setting, nothing else), then without the
  variable
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run test --workspace app/ui`, `npm run test:e2e --workspace app/ui -- viewer-text settings`, `npm run lint`,
  `npm run knip`

## Docs

- `docs/architecture/README.md`: the index's thread `commander-viewer-index`, in the threads' table too; the setting.

## Pre-flight

- The index keeps 8 bytes for each MiB and one question reads one block. The thread reads with no lock held and gives
  the block to the index under the index's own lock.
- At most one such thread a session: a new encoding is taken up by it once it has seen the old token, so a dead disk
  holds no second one.
- The index reads the whole file once, from a network volume too, and stops at the close (agent's call 36).

## Notes from the implementation

- **The worker is told a third time** when a line that is waited for is counted: `Line` waits there, and nothing else
  could wake it. Without one it is told twice at most, and once for a file of one block.
- **The thread begins no block while rows are read** (`Lines::rows_first`): a slow disk serves the user first.
- **The same rows with their numbers** come unasked and end no wait for a jump: `TextBody.answers` says what they answer
  (03/03 part B, "Notes").
- **A file that changes under each count** is looked at again once; the second time in a row the text stays and the
  count is given up, so nothing is read for ever. `Show`, `SetEncoding` and `Reload` allow one more.
- **The encoding chosen** outlives a `Reload` and a change of the file, as the place does; the next file is guessed.
- **`End::Viewed`** of the agent's player is judged by what is shown now, not by the event: the numbers come after the
  text, so an event of before a `Reload` could end the wait for it.
- **The list of encodings keeps its keys** (`passesList`, `use-viewer-keys.ts`): a letter goes to the encoding it
  begins, so only chords and function keys are the viewer's there. The guessed encoding is named in the first choice,
  "windows-1251, detected".
- **The section's description** says texts too, as the wrap is no picture's setting. The setting is its first.
- **The column of the numbers** has room for four digits at least, wider than the largest shown at times: numbers that
  come would else break the lines of most files anew.
- **Rows are shown before a number that needs a read** (the ruling after the review): the number follows from the rows
  shown where the windows overlap, from the line that was asked for, or is 1 at the start; else it comes after the rows.
- **A bar below** shows while the rows are wider than the view; `⌥→` and `⌥←` go to the end and the start of the widest
  row in sight. No text lies under a bar. The place to the side stays while the window slides, not in the next file.
- **A right-to-left line** begins at the edge of the others; one wider than the view begins out of sight
  ([known issue](../../../known-issues/ui-long-right-to-left-line-not-wrapped.md)).
- **`SetEncoding` ends for the agent's player** once the rows shown are of the encoding that the facts say.

## Commit

`feat(engine): line numbers, encodings and wrap in the viewer`
