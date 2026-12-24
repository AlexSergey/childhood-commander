# 013/03/03b — Find and go to, part B: go to

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, modules, control, app,
ui, docs

`⌘L` goes to a line, a part or an offset of the text shown. The design: [`../00-design.md`](../00-design.md), "The keys"
(Go to), "The engine" (Errors), "Dictionary keys".

**After this step** `120`, `50%` and `0x1F00` typed after `⌘L` show that place; anything else is refused in words, and
the field stays.

## Consumes

- 03/02: `ViewerPlace::{Line, Offset, Fraction}`, `Show`, the jump of `useTextRows`. 03/03 part A: `kit.FindBar`,
  `FindBarModel`, `logic/use-find.ts`, `viewer_find.rs`, `viewer-find.spec.ts`.
- 01/03: `CommandError`. 01/04: `ViewerAct`, the table of the presets, `NOT_EXPOSED`, `useViewerKeys`.

## Files

- `crates/core/src/viewer/request.rs`, `viewer/place.rs` (new),
  `crates/core/src/{viewer,lib,error,texts,commands,keymap}.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer.rs`; `crates/engine/tests/it/viewer_find.rs`. `modules/hotkeys/src/presets.rs`;
  `crates/control/src/tools.rs`, `crates/e2e/tests/it/agent/reads.rs` (its list).
- The bindings; the goldens that hold the keymap. `app/ui/src/logic/{use-find,use-viewer,use-viewer-keys,models}.ts`,
  `kit/contract.ts`, `themes/modern/find-bar.tsx`, `test/plain-kit/index.tsx`, `locales/en.json`, their tests;
  `app/ui/e2e/viewer-find.spec.ts`.

## Produces

```rust
// crates/core/src/viewer/request.rs, ViewerRequest
GoTo { viewer: ViewerId, text: String, asked: u32 },
// `Show` and `Find` carry `asked` too.

// crates/core/src/viewer/view.rs, TextBody
pub answers: u32, pub gone: u32,                                             // see "Notes"

// crates/core/src/viewer/place.rs
/// `120`: a line (an offset when `offsets`); `50%`, `12.5%`: a part; `0x1F00`: an offset. Spaces about it are dropped.
/// `None` for anything else, for line 0, for more than 100 % and for a number above `u64`.
pub fn read_place(text: &str, offsets: bool) -> Option<ViewerPlace>;
```

**GoTo** is read before anything else: `read_place(text, mode is Hex)`; `None` is `CommandError::GoToRefused`. What it
gives is a `Show` with `before: 96`.

In a mode without rows it is `GoToRefused` too. The text typed is in no log and no `Debug`.

`CommandError::GoToRefused`, code `go-to-refused`, has the words of `core.viewer.go-to.refused`.

**Key**: `viewer-go-to` `⌘L` in both presets, `ViewerAct::GoTo`, in `NOT_EXPOSED` (now 28).

**UI**: `⌘L` opens the bar of 03/03 part A with one field; Enter sends `GoTo`; a refusal is said under it
(`go-to-refused`), and the bar stays. Escape closes the bar, and only then the viewer.

| Key                                              | English                                                       |
| ------------------------------------------------ | ------------------------------------------------------------- |
| `core.viewer.go-to.refused`                      | Type a line, a part such as 50%, or an offset such as 0x1F00. |
| `core.command.viewer-go-to.name`, `.description` | Go To… · Goes to a line, a part or an offset of the file.     |
| `ui.viewer.go-to`                                | Line, part or offset                                          |

## Tests

`crates/core/src/viewer/place.rs`, negative: `refuses_words_line_zero_and_more_than_the_whole`,
`refuses_a_number_too_large`. Positive: `reads_a_line_a_part_and_an_offset`, `a_number_is_an_offset_in_hex`.

`crates/engine/tests/it/viewer_find.rs`, negative: `a_place_that_is_no_place_is_refused`,
`go_to_without_rows_is_refused`; positive: `goes_to_a_line_a_part_and_an_offset`. `crates/core`: `error.rs` (the code is
in `CODES`), `go_to_is_tagged`.

UI, negatives first: `find-bar.test.tsx` (a refusal is said and the field stays; Escape closes the bar before the
viewer), `use-find.test.tsx` (one bar at a time). Playwright `viewer-find.spec.ts`: `⌘L` refused and then a line.

## Checks

- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-core -p commander-engine -p commander-control -p commander-module-hotkeys -p
  commander-app --locked`
- `UPDATE_GOLDEN=1 npm run test:e2e:core` (the keymap of the viewer, nothing else), then without the variable
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run test --workspace app/ui`, `npm run test:e2e --workspace app/ui -- viewer-find`, `npm run lint`,
  `npm run knip`

## Docs

- `docs/architecture/README.md`: `GoTo` and its refusal in the viewer's part.

## Pre-flight

- A line past the index is waited for by the worker, not by the command: `GoTo` returns at once (03/02 part B, `Line`).
- 04/01 calls `read_place` with `offsets` true.

## Commit

`feat(engine): go to a line, a part or an offset in the viewer`

## Notes from the implementation

- **Every request for a place has a number** (`asked` of `Show`, `GoTo` and `Find`), the UI's own and rising. The rows
  say in `TextBody.answers` the last one they answer, also when they are the rows held already, or a newer request took
  its place. The UI guesses nothing from the rows: a request ends with a number not below its own, or a refusal, and the
  text moves only to rows that hold the place: they may be those of a later go to that was left. The numbers of the
  core's mailbox could not serve: a command gives none back, and rows may come before it returns.
- **`TextBody.gone`** is the number of the last `GoTo` or `Find` that moved the text and is shown. Rows alone do not
  move the UI, as its rule is to keep the row at the top. The number also tells a place gone to from one found, and one
  that the user left from one still wanted.
- **A request that comes late** (the commands run side by side, so a newer one may overtake it) is dropped: its number
  is below the last one heard. It is answered at once when no rows are waited for that would. A request that only fills
  the view makes no go to late: the user moved nothing.
- **The bar goes once the core takes the place**; a refusal keeps it. A line that is still counted is shown later, and
  not at all if the user did anything else meanwhile.
- **A line waited for is one wish** (`Session::end_wish` in the core, `Goings` in `logic/goings.ts`). A scroll, a key, a
  search, another accepted go to, another mode or encoding and a reload end it; a refused go to leaves it. The wrap and
  a choice of the encoding end it too.
- **What only tells the core where the text is** waits for no answer. `Show` has `fills`: rows that only fill the view
  (it grew as a bar closed or the window did) keep the wish. The core cannot tell them from those of a scroll itself.
- **The whole is played** (`test/played-text.ts` over `test/made-core.ts`): random acts of a user, with answers late,
  equal, replaced, overtaken and refused. Once the acts end few places are asked for. Then the last jump is in its
  place, nothing moves or is asked for at rest, and every row is reached. A fixed set of seeds runs with the unit tests.
- `FindBarModel` has `label` and `search` (`null` for the field of Go To).
- A part with more than two decimals is cut to two; anything above 100 is refused all the same.
