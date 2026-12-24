# 013/03/04 — Select and copy

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, macos,
modules, control, testing, app, ui, docs

A text is selected by the mouse over any number of rows, also those that scroll away, or as a whole, and copied to the
clipboard by the core, which reads it from the file. The design: [`../00-design.md`](../00-design.md), "The two ports"
(`Desktop`), "The core" (`CopyWhat`), "The UI" (The selection), "Safety and privacy", "Risks" (`⌘C`).

**After this step** `⌘A`, `⌘C` copies a text of up to 16 MiB.

## Consumes

- 03/02: `TextShown`, `rows_from` through `Blocks`, `useTextRows`. 03/03: `TextPoint`, `row-text.tsx`.
- 01/03: the worker's mailbox. 01/04: `ViewerAct`. As built: `Ports` (`crates/engine/src/engine.rs`), `Host`, `Mode` and
  `compose` (`app/tauri/src/compose.rs`), the setup in `app/tauri/src/lib.rs`.

## Files

- `crates/core/src/desktop.rs` (new), `viewer/{request,view}.rs`, `lib.rs`, `texts.rs`, `commands.rs`, `keymap.rs`,
  `crates/core/locales/en.json`.
- `Cargo.toml`, `crates/macos/Cargo.toml` (`objc2-app-kit` `=0.3.2`, no default features, `std`, `NSPasteboard`),
  `Cargo.lock`; `crates/macos/src/desktop.rs`, `ffi/desktop.rs` (new), `ffi.rs`, `lib.rs`.
- `crates/testing/src/fake_desktop.rs` (new), `lib.rs`; every place that makes `Ports` or `Host`
  (`crates/engine/src/testing.rs`, `crates/engine/tests/it/support/mod.rs`, `crates/e2e`, the app's tests).
- `crates/engine/src/engine.rs` (`Ports`), `viewer.rs`, `viewer/{session,worker}.rs`, `viewer/copy.rs` (new);
  `crates/engine/tests/it/viewer_copy.rs` (new), `main.rs`.
- `app/tauri/src/desktop.rs` (new), `compose.rs`, `lib.rs`; `modules/hotkeys/src/presets.rs`,
  `crates/control/src/tools.rs`, `crates/e2e/tests/it/agent/reads.rs` (its list).
- The bindings. `app/ui/src/logic/text-selection.ts`, `use-selection.ts` (new), `use-viewer.ts`, `use-viewer-keys.ts`,
  `models.ts`; `kit/contract.ts`; `themes/modern/{text-rows,row-text}.tsx`, `text-rows.css`, `point-at.ts` (new);
  `test/plain-kit/index.tsx`; `e2e/viewer-copy.spec.ts` (new); the goldens.

## Produces

```rust
// crates/core/src/desktop.rs
/// What the viewer asks of the Mac, each on the user's own act. Called off the engine's lock.
pub trait Desktop: Send + Sync {
    /// Puts `text` on the clipboard in place of what is there.
    fn copy_text(&self, text: &str) -> Result<(), DesktopError>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DesktopError {
    /// The system did not do it, or not in time.
    #[error("the system did not do it")]
    Failed,
}                                                                            // `Refused` with 06/03
// Ports gains `pub desktop: Arc<dyn Desktop>`, Host the same field.

// crates/core/src/viewer/request.rs
Copy { viewer: ViewerId, what: CopyWhat },
pub enum CopyWhat { All, Text { from: TextPoint, to: TextPoint } }            // the others: 04/01, 05/01, 05/02
// crates/core/src/viewer/view.rs
ViewerView { …, pub said: Option<Text> }

// crates/engine/src/viewer/copy.rs
pub(super) const COPY_LIMIT: u64 = 16 * 1024 * 1024;
/// The text from one point to the other, line ends as in the file; `None` above `COPY_LIMIT`.
pub(super) fn text_between(bytes: &dyn Bytes, encoding: TextEncoding, from: TextPoint, to: TextPoint, cancel: &CancelToken)
    -> Result<Option<String>, ContentError>;

// crates/macos/src/desktop.rs
pub struct MacDesktop;                                                        // `Desktop` by `NSPasteboard`
// app/tauri/src/desktop.rs
/// Sends each act to the main thread and waits at most `DESKTOP_WAIT` (2 s).
pub struct AppDesktop { … }
// app/tauri/src/compose.rs
pub fn system(app: &AppHandle) -> io::Result<Host>                            // was without an argument
// crates/testing/src/fake_desktop.rs
pub struct FakeDesktop;  // `new()`, `failing()`, `held() -> (Self, Arc<Gate>)`, `copied() -> Vec<String>`
```

- **What is read.** Points in either order. An `offset` that is no row's start is taken to its row's; a `column` past
  the row's text is its end, and one inside a pair of UTF-16 units goes before the pair. From the first row to the last
  a few rows at a time, the token looked at between two reads. A line end inside the selection is copied as the file has
  it; at a cut nothing is added. The byte order mark is never copied. `All`: the whole text.
- **The limit** is looked at before the first read, by the offsets, and again by the text as it grows (bytes of UTF-8):
  `core.viewer.copy.too-large`, and the clipboard stays as it was. An empty selection does nothing.
- **It runs in the viewer's worker**, in its order after the `Show`s sent before it; a newer `Copy` takes the place of a
  waiting one. After `Close` or `Changed` nothing is copied: what was selected is not there any more.
- **`said`** is `copied` only after the port's `Ok`; `copy.failed` for `DesktopError::Failed` or a failed read. The next
  request of the session empties it.
- **`AppDesktop`**: an act that was given up is not done later: the closure looks at a flag first, which the waiting
  side sets when its time is over. Called on the main thread itself it does the act at once, and never waits for itself.
- **In a sandbox and a dry run** the clipboard works as in a release: it is the user's own act and no file is written.
- **The clipboard's text is in no log, no `Debug`, no event.** `viewer-copy` and `viewer-select-all` are in
  `NOT_EXPOSED` (now 30): an agent never writes the user's clipboard.
- **Keys**, both presets: `viewer-select-all` `⌘A`, `viewer-copy` `⌘C`; `ViewerAct::{SelectAll, Copy}`.

**UI**

```ts
// logic/text-selection.ts, pure
export type TextSelection = { readonly all: true } | { readonly from: TextPoint; readonly to: TextPoint };
export const ordered = (a: TextPoint, b: TextPoint): readonly [TextPoint, TextPoint];
/** The part of a row that is selected, in UTF-16 units; null for none. `lineEnd`: the row's end is selected too. */
export const selectedIn = (row: TextRow, selection: null | TextSelection):
  null | { readonly from: number; readonly lineEnd: boolean; readonly to: number };
/** The word about a column, for a double click. */
export const wordAt = (text: string, column: number): readonly [number, number];
```

- The selection is kept in the logic by offsets, so it outlives the rows; it goes with a new viewer, another mode,
  another encoding or a file read again. `row-text.tsx` cuts a row by the marks and the selection together.
- `point-at.ts` turns a place on screen into a `TextPoint`: `caretRangeFromPoint`, else `caretPositionFromPoint`, then
  the lengths of the runs before it in the row; above, below and beside the rows the nearest point.
- A drag selects, `⇧` with a click moves its end, a double click selects the word, a triple one the row. Dragged past an
  edge it scrolls, by `requestAnimationFrame`, and slides as any scroll. The web view's own selection is stopped at
  `selectstart` (not by `user-select: none`, under which WebKit may give no caret) and drawn in no colour.
- **`⌘C` twice**: the key and the `copy` event of the Edit menu do the same; an event that comes after a taken key and
  before the key is up is dropped, with no clock. `beforecopy` is answered while something is selected, so the menu's
  item works. In a field of the viewer both are the field's.
- `said` is shown in the line under the rows, a polite live region.

| Key                                                   | English                                       |
| ----------------------------------------------------- | --------------------------------------------- |
| `core.viewer.copied`                                  | Copied.                                       |
| `core.viewer.copy.too-large`                          | The selection is larger than {limit}.         |
| `core.viewer.copy.failed`                             | Nothing was copied.                           |
| `core.command.viewer-select-all.name`, `.description` | Select All · Selects the whole file shown.    |
| `core.command.viewer-copy.name`, `.description`       | Copy · Copies what is selected in the viewer. |

## Tests

`crates/engine/tests/it/viewer_copy.rs`, negative:

- `a_selection_above_the_limit_is_not_read_and_says_so` (no read after the request, `copied()` empty)
- `a_text_that_grows_above_the_limit_as_it_is_decoded_is_not_copied` (one-byte characters of three bytes in UTF-8)
- `nothing_is_copied_after_the_close`, `nothing_is_copied_from_a_file_that_changed`
- `an_empty_selection_leaves_the_clipboard`, `a_clipboard_that_fails_is_said`,
  `a_clipboard_that_does_not_answer_holds_neither_the_engine_nor_the_close` (the gate)
- `no_event_and_no_debug_text_holds_what_was_copied`

Positive: `copies_from_point_to_point_in_either_order`, `copies_over_a_cut_without_a_line_end`,
`keeps_the_line_ends_of_the_file`, `never_splits_a_pair`, `copies_all_without_the_byte_order_mark`,
`copies_rows_that_are_not_in_the_window`, `the_next_request_empties_what_was_said`.

`app/tauri/src/desktop.rs`, over a stand-in for the main thread, negative: `an_act_given_up_is_never_done`,
`a_main_thread_that_does_not_answer_is_a_failure` (the wait injected, zero). Positive:
`an_act_is_done_on_the_main_thread`, `the_main_thread_does_not_wait_for_itself`.

`crates/macos/src/desktop.rs`: positive, `puts_a_text_on_a_pasteboard_of_its_own` (`pasteboardWithUniqueName`, released
at the end). **No test touches the user's clipboard**: `ffi` takes the pasteboard as an argument, and the general one is
named in `MacDesktop::copy_text` alone.

UI, negatives first: `text-selection.test.ts`, `use-selection.test.tsx` (the second `⌘C` dropped, the next one not; a
field's `⌘C` left alone; the selection gone with the mode), `row-text.test.tsx` (a mark inside a selection). Playwright
`viewer-copy.spec.ts`: a drag over wrapped rows and over a slide sends the right points, a double click, `⌘A` `⌘C`,
"Copied."; one screenshot.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-macos -p commander-testing -p commander-control
  -p commander-app -p commander-module-hotkeys`, `npm run test:e2e:core`; the bindings and the goldens as in 03/02
- `npm run test --workspace app/ui`, `npm run test:e2e --workspace app/ui -- viewer-copy`, `npm run lint`,
  `npm run knip`, `npm run check:deny`, `npm run check:machete`, `npm run check:locks`

## Docs

- `docs/dependencies.md`: `objc2-app-kit`, its features. `docs/restrictions/privacy.md`: the clipboard is written by the
  user's own Copy alone, and never read. `docs/testing.md`: `FakeDesktop`, a pasteboard of the test's own.

For 09/02's `viewer.md` (a real window): `⌘C` by the key and by the Edit menu, pasted into another app; `⌘A`; a drag
in WebKit's window.

## Pre-flight

- The one `unsafe` is in `ffi/desktop.rs`, on the main thread, with its `// SAFETY:`; the general pasteboard is named in
  one function, so no test can touch the user's clipboard.
- `Desktop` is made here with one act; 06/03 adds `open_url` and `DesktopError::Refused`, 08/02 the rest. Every place
  that makes `Ports` or `Host` changes in this commit.
- The worker waits for the main thread without the lock and for two seconds at most; an act given up is never done
  later.
- What is copied is in no log, event, journal or answer to an agent.

## Notes from the implementation

- **Selecting and copying end a line waited for**, by the rule that whatever the user does later ends it. A copy ends
  it in the core itself (`Session::end_wish`); a press, a drag and `⌘A` end it in the UI (`endWait` in
  `sliding-text.ts`), which tells the core where the text is.
- **The bytes are decoded in chunks of 64 KiB** between the first and the last row, not row by row: the line ends come
  as they are and a cut needs no rule. The encoding is that of the rows shown.
- **A begun act is waited for.** `DESKTOP_WAIT` is the time until the main thread takes the act: a bound on the act
  itself would say "Nothing was copied." of a text that is on the clipboard a moment later.
- **`said` is emptied by every next request**, a `Show` of a scroll among them, so "Copied." goes as the text slides.
- **`releaseGlobally`** is not in the bindings of `objc2-app-kit`; the test of the pasteboard sends it by `msg_send!`.
- **The selection now is kept beside the one drawn** (`useSelection`): `⌘C` right after `⌘A` came before the drawing,
  and copied nothing.
- **`TextBody.read`** counts the looks that found the file. Another number is another text and takes the selection away,
  also when the size and the note are as before; a file that only grew keeps it.
- **A drag after a double or a triple click** does not extend the selection by words or rows, as it does elsewhere on
  the Mac: the brief asks for none. `⇧` with a click moves the end.
- **`Copy` carries `read`**, of the text the selection was made in. The rows of a file that changed stay until the new
  ones are read, so a copy in between would take the new file at the old places. The core compares it with its own count
  and says `copy.failed`; so it does when the file is found changed while a copy waits.
- **Each line has `dir="auto"` and `unicode-bidi: isolate`**: in WebKit a press at an edge of a right-to-left line gave
  its other end, and with `plaintext` still did in a line with a tab.
- **No browser test reaches the clipboard**: `mockCore` stops `⌘C`, `⌘X` and `⌘V` in every page, frame and window.
- **A selected end of a line** is drawn only for an empty row, so no text moves.

For 09/02's `viewer.md` (a real window, the user's own clipboard): `⌘C` by the key and by the Edit menu, each pasted
into another app once; `⌘A` and Edit ▸ Select All; `⌘C` and `⌘A` in the field that searches; a drag in WebKit's window,
let go outside it, and one past an edge.

## Commit

`feat(engine): select and copy text in the viewer`
