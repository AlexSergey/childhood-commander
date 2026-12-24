# 013/03/03a — Find and go to, part A: find

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, modules,
control, app, ui, docs

`⌘F` finds a text or a regular expression, forward and back, in a file of any size, a block at a time on a thread of its
own; what is found is marked. The design: [`../00-design.md`](../00-design.md), "`commander-content`" (`Finder`), "The
core" (`FindView`), "The engine" (Threads), "The keys", "Limits"; agent's call 21.

**After this step** a text is found at the end of 2 GB while the viewer is scrolled, and Escape stops the search.

## Consumes

- 03/01: `RawRow`, `rows_from`, `rows_before`, `row_start`, `Blocks`, `TextEncoding`. 03/02: `text_body`, the session's
  place and request numbers, `ViewerPlace`, `viewer/lines.rs` as the model of a thread, `useTextRows` with its jump.
- 01/03: `ViewerView`, the mailbox, `Held`. 01/04: `ViewerAct`. As built: `Throttle`.

## Files

- `Cargo.toml`, `crates/content/Cargo.toml` (`regex` `=1.13.2`), `Cargo.lock`; `crates/content/src/find.rs` (new),
  `find/pattern.rs` (new), `lib.rs`.
- `crates/core/src/viewer/{request,view}.rs`, `lib.rs`, `texts.rs`, `commands.rs`,
  `keymap.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer.rs`, `viewer/{session,worker,text}.rs`, `viewer/find.rs` (new);
  `crates/engine/tests/it/viewer_find.rs` (new), `main.rs`. `modules/hotkeys/src/presets.rs`,
  `crates/control/src/tools.rs`, `crates/e2e/tests/it/agent/reads.rs` (its list).
- The bindings. `app/ui/src/logic/use-find.ts` (new), `use-viewer.ts`, `use-viewer-keys.ts`, `models.ts`;
  `kit/contract.ts`; `themes/modern/find-bar.tsx`, `find-bar.css`, `row-text.tsx` (new), `text-rows.tsx`, `tokens/`;
  `test/plain-kit/index.tsx`; `locales/en.json`; `e2e/viewer-find.spec.ts` (new), `e2e/fixtures/viewer.ts`; the goldens.

## Produces

```rust
// crates/core/src/viewer/request.rs
Find { viewer: ViewerId, query: FindQuery, back: bool, asked: u32 },         // `asked`: part B, "Notes"
EndFind { viewer: ViewerId },
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]                  // `Debug` by hand: no text
pub struct FindQuery { pub text: String, pub how: FindHow, pub match_case: bool, pub whole_words: bool }
pub enum FindHow { Text, Regex }                                             // `Bytes` with 04/01
/// A place in the text shown: the row's offset and the UTF-16 units before it in the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TextPoint { pub offset: u64, pub column: u32 }

// crates/core/src/viewer/view.rs
ViewerView { …, pub find: Option<FindView> }
TextRow { …, pub marks: Vec<[u32; 2]> }                                      // UTF-16 units, from and to
pub struct FindView { pub query: FindQuery, pub state: FindState }
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FindState { Searching { done: u16 }, Found { offset: u64, column: u32 }, NotFound, Invalid { reason: Text } }  // `done` of 10 000

// crates/content/src/find.rs
pub const FIND_BLOCK: u64 = 1024 * 1024;
pub const REGEX_SIZE: usize = 16 * 1024 * 1024;
/// How much of the rows beside it a row that was cut is searched with, in characters.
const CARRY: usize = 1024;
/// Marks sent for one window.
pub const WINDOW_MARKS: usize = 2_000;
pub struct Finder;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindProblem { Empty, BadPattern, NotInEncoding }                    // `BadBytes` with 04/01
pub enum FindStep { Found { from: TextPoint, to: TextPoint }, GoOn { from: TextPoint }, End }
impl Finder {
    pub fn text(query: &FindQuery, encoding: TextEncoding) -> Result<Self, FindProblem>;
    /// Looks through the rows of about one `FIND_BLOCK`: forward the first match at `from` or after it, back the last one
    /// that starts before it.
    pub fn step(&self, bytes: &dyn Bytes, from: TextPoint, back: bool) -> Result<FindStep, ContentError>;
    /// The matches of each row. `before` and `after`: the rows beside them, when there are.
    pub fn row_marks(&self, before: Option<&RawRow>, rows: &[RawRow], after: Option<&RawRow>) -> Vec<Vec<[u32; 2]>>;
    /// The matches of one text by itself, in UTF-16 units; the table and the trees use it (05).
    pub fn marks(&self, text: &str) -> Vec<[u32; 2]>;
}
```

**What a match is**

- It is found in a line, never across a line end. `step` goes by whole rows, so **no border of a block falls inside a
  row**; a block ends at the first row's end past `FIND_BLOCK`.
- **A line that was cut** into rows: a row is searched together with the last `CARRY` characters of the row it goes on
  from and the first `CARRY` of the one that goes on from it (of the query's length, when that is longer), and only the
  matches that start in the row count. So a match over a cut is found and marked in both rows, `^` and the edge of a
  word are not seen at a cut, and only a match of a regular expression longer than that may be missed.
- One function gives a row's matches to `step` and to `row_marks`, so what is found is always marked. An empty match
  (`a*`) is none. Going on: the first match that starts at or after the end of the found one; back: the last that starts
  before it.
- `Text` is the escaped text, `Regex` the pattern; both compiled once with `size_limit` and `dfa_size_limit` of
  `REGEX_SIZE`, Unicode on, `case_insensitive` unless `match_case`, in `\b{start-half}(?:…)\b{end-half}` for whole
  words. The engine of `regex` takes a time that grows with the text alone, so no pattern hangs. Texts are compared as
  written, not normalised.
- `Empty` for no text. `NotInEncoding`: a `Text` that `encoding` cannot write, so it cannot be in the file.

**The search** (`commander-viewer-find`, `viewer/find.rs`)

- It begins at the found place when the query is the same one, else at the session's place. **The session's place is
  that of the last `Show` taken, not of the last answered**; a `Show` waiting in the mailbox is done first.
- At the end of the file it goes on from the other end, once, and stops where it began: `NotFound` only when the whole
  file has none.
- One thread a session: a new `Find` cancels the running one and is taken up when that has seen its token, between two
  steps. `EndFind`, `Close`, another mode and another encoding cancel it; `EndFind` also takes the marks and `find`
  away.
- `Searching` is published through a `Throttle`, `done` by the bytes gone through. A search that ends at once shows
  none.
- **Found**: when the row is in the window, the window stays and only its marks change; else a window about it, 96 rows
  before. The marks of a window end after `WINDOW_MARKS`, but the found match is always marked.
- A failed read is `NotFound` with 01/03's note or failure; after `Changed` the file is looked at again and the search
  begins anew, once.
- Marks are made again for each window while `find` is there.

Its thread takes a clone of `Held` (01/03) and its body is in `catch_unwind`: a panic is `NotFound`.

**Keys**: `viewer-find` `⌘F`, classic also `F7`; `viewer-find-next` `⌘G`; `viewer-find-previous` `⇧⌘G`. All in
`NOT_EXPOSED` (now 27). `ViewerAct::{Find, FindNext, FindPrevious}`.

**UI**

- `kit.FindBar` (`FindBarProps = { readonly model: FindBarModel }`): over the rows, a field (at most 1 024 characters),
  the switches Regular expression, Match case, Whole words, Next, Previous, Close, and the state in a polite live
  region. Enter finds the next, `⇧`Enter the previous; Escape closes the bar (`EndFind`), and only then the viewer. A
  change of the text or a switch does nothing until Enter: a search in 2 GB is the user's act.
- Before the first `Find` of a query, when the row at the top is not the anchor, the UI sends
  `Show { Offset(top), before: 96 }`, so the search begins at what the user sees.
- A new `Found` place brings its row into view, a third from the top, only when it is not seen already.
- `row-text.tsx` cuts a row's text into runs by its marks: `<mark>`, the found one with `data-current`. Colours are
  tokens (`--find-mark`, `--find-mark-current`), in `contrast.test.ts` at 4.5:1.

| Key                                                            | English                                                           |
| -------------------------------------------------------------- | ----------------------------------------------------------------- |
| `core.viewer.find.empty`, `.bad-pattern`                       | Type what to find. · Not a valid regular expression.              |
| `core.viewer.find.not-in-encoding`                             | This text cannot be written in {encoding}.                        |
| `core.command.viewer-find.name`, `.description`                | Find in the File… · Finds a text in the file shown.               |
| `core.command.viewer-find-next.name`, `.description`           | Find Next · Goes to the next place where the text is found.       |
| `core.command.viewer-find-previous.name`, `.description`       | Find Previous · Goes to the place before where the text is found. |
| `ui.viewer.find.text`, `.regex`, `.match-case`, `.whole-words` | Find · Regular expression · Match case · Whole words              |
| `ui.viewer.find.next`, `.previous`, `.close`                   | Next · Previous · Close                                           |
| `ui.viewer.find.searching`, `.not-found`                       | Searching… {done} · Not found                                     |

## Tests

`crates/content/src/find.rs`, negative:

- `an_empty_query_is_refused`, `a_pattern_that_does_not_compile_is_refused`, `a_pattern_too_large_is_refused`
- `a_text_the_encoding_cannot_write_is_refused`, `an_empty_match_is_none`, `a_match_never_crosses_a_line_end`
- `the_start_of_a_line_is_not_seen_at_a_cut`, `the_edge_of_a_word_is_not_seen_at_a_cut`
- `a_step_reads_little_more_than_a_block` (from the middle of a line of 2 GB), `a_failed_read_is_the_callers_error`
- `half_of_a_character_is_never_found` (Shift_JIS, a second byte that is `\`)

Positive: `a_match_over_a_blocks_border_is_found` and `a_match_over_a_cut_is_found_and_marked_in_both_rows`, each
forward and back, in UTF-8, UTF-16LE and Shift_JIS, the match shifted over every place about the border;
`ignores_case_unless_asked` (Cyrillic too), `finds_whole_words`, `finds_a_regular_expression`,
`columns_are_utf_16_units` (an emoji before the match). Properties: `forward_and_back_meet_the_same_matches`,
`what_is_found_is_marked`.

`crates/engine/tests/it/viewer_find.rs`, negative:

- `a_new_search_replaces_the_running_one`, `a_search_that_ends_after_the_close_publishes_nothing`
- `a_disk_that_holds_a_search_gets_no_second_thread`, `another_mode_ends_the_search`
- `a_bad_pattern_is_said_and_reads_nothing`
- `not_found_only_after_the_whole_file`, `a_file_that_changed_is_searched_again_once`
- `no_window_has_more_marks_than_the_limit_but_the_found_one_is_marked`
- `no_debug_text_holds_the_query`

Positive: `finds_the_next_and_the_previous`, `goes_on_from_the_other_end_once`,
`a_search_begins_at_the_last_place_asked_for`, `a_match_in_the_window_does_not_move_it`,
`scrolling_goes_on_while_a_search_runs` (the search held by the gate), `ending_the_search_takes_the_marks_away`.

UI: `use-find.test.tsx`, `find-bar.test.tsx`, `row-text.test.tsx`, negatives first (Escape closes the bar before the
viewer; nothing is sent while typing; runs of overlapping and touching marks; a mark past the text). Playwright
`viewer-find.spec.ts`: a find, next and previous, not found, a bad pattern; one screenshot.

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-content -p commander-core -p commander-engine -p commander-control -p
  commander-module-hotkeys -p commander-app --locked`
- `UPDATE_GOLDEN=1 npm run test:e2e:core` (the keymap of the viewer, nothing else), then without the variable
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run test --workspace app/ui`, `npm run test:e2e --workspace app/ui -- viewer-find`, `npm run lint`,
  `npm run knip`, `npm run check:deny`, `npm run check:machete`, `npm run check:locks`

## Docs

- `docs/dependencies.md`: `regex` and `regex-syntax` (in the lock already). `docs/architecture/README.md`: the search's
  thread `commander-viewer-find`, in the threads' table too.

## Pre-flight

- `FindState::Found` has the `column`; in the table and the trees (05) it is 0, in hex (04) too.
- The compiled pattern has a limit on its size and `regex` a time that grows with the text alone, so no pattern hangs or
  eats the memory; the token is looked at between two blocks.
- The query is in no `Debug`, log, journal or answer to an agent.
- One thread a session: a dead disk that holds a search gets no second one.

## Notes from the implementation

- **Two forms of a pattern** (`find/pattern.rs`): where a row goes on after what is searched, the pattern must be
  followed by one more character, so neither `$` nor the edge of a word is seen at a cut.
- **What is found stays in another mode**, for the way back; a search under way ends there.
- **The same place found again** is gone to again: `TextBody.gone` is the number of the new search (part B, "Notes").
- **The keys and the menus reach the bar** by an event of the window (`logic/find-acts.ts`), as they reach the list of
  the encodings. Its answer says whether a bar was there to close, so Escape knows whose it is.
- **A third token**, `--find-mark-current-text`: the text of the rows is not read on the colour of the current place.
- **`deleteToStart`** moved out of `use-filter.ts` to a file of its own: both fields use it.
- **How far a search is** is not said aloud, only how it ended.
- **An expression that may match nothing** is started again at each character. The engine of the expressions tells no
  next start after an empty match without another run, so the cost stays; the search and the marking look at their
  tokens before each run, and the marks of a window have a budget of work (`MARKS_WORK`). A side effect: a large one in
  a window full of very long lines may mark only the place found.
- **The size of an expression** is counted in pieces, over its form as `regex-syntax` parses it (`find/size.rs`), the
  parser of `regex` itself. The size of the compiled expression does not follow the cost: `\w` alone takes 50 KB and is
  as fast as a letter, `(a?){200}` is small and as slow as `.{500}`. A small reader of our own came first and was
  deceived in five ways (`(?x: )#`, `[^^]`, a comment inside a class, `+*+*`), so the marks of a window took more than
  15 s. A text is charged by how often its first character is in it. A wrong count could change only how many marks a
  window gets, never a match.
- **How far a run looked** is known from the same form: up to the first character that no part of the expression
  matches, or as far as its longest match goes. A run is charged for no more, so ordinary queries keep their marks in a
  line of 1 MiB too.
- **An expression of more than 4 KiB, of more than 2 048 pieces or nested more than 200 deep** is refused as too large
  before anything is compiled. Each class is built from its tables even where it is repeated no times; the field takes
  1 024 characters. One run over a row takes as long as the expression has pieces and is not broken off: up to 0.2 s
  for the slowest of 2 048, 0.4 s for one of 8 000.
- **`REGEX_SIZE` is 16 MiB**, by measurement: the first one, 1 MiB, refused `\w{1,30}`. A `\w` takes 50 KB each time it
  is repeated. `\w{1,30}` and `\p{L}{2,40}` fit in 4 MiB, `[\w.+-]{1,64}@[\w-]{1,255}\.[a-z]{2,}` in 16, not in 12:
  about 0.1 s to compile, 40 MB for the two forms of the pattern and 20 to 30 MB more while it searches, until the
  search ends. The limit of the engine's cache is the same: with 8 MiB that address is searched for in 0.25 s a MiB,
  with 12 MiB or more in 1 ms.
- **The end of the match found** is told too (`FindState::Found.to`), for the colour of its part after a cut.
- **The count of the lines and the numbers of the rows are asked for at one moment** (`Lines::told`): a count that ended
  between two questions was told beside rows without numbers.

## Commit

`feat(engine): find in the viewer`
