# 013/02/04 — Through the folder

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, modules,
control, e2e, app, ui, docs

The arrows, `n` and `p` go through the pictures of the folder in the panel's order; the next one is loaded ahead; `m`
marks the one shown; `s` starts a slideshow. The design: [`../00-design.md`](../00-design.md), "Behaviour" (Images),
"Settings", "The keys"; decision 8; agent's calls 2 and 5.

**After this step** the viewer replaces a walk through a folder of photos by hand, and leaves the panel's cursor on the
last one.

## Consumes

- 01/02: `detect`. 01/03: `Session`, `Mailbox`, `ViewerId`. 01/04: `ViewerAct`, `viewerCommand`, `CoreCall::Viewer`,
  `End::Viewed`.
- 02/01: `Channel`. 02/02: `ViewerBody::Image`, `address_of`, `picture-view.ts::fits`, `use-picture.ts`. 02/03: `p/<n>`.
- As built: `Panels::{listed_rows, move_cursor, select}`, `SelectRequest::Toggle`, `CursorMove::To`, `core_settings`,
  `CoreSection`, `updateSetting`'s readers in the UI (`use-divider.ts`: a setting's value from `state.settings`).

## Files

- `crates/content/src/detect.rs` (`is_picture_name`), `lib.rs`.
- `crates/core/src/viewer/{request,view}.rs`, `keymap.rs`, `commands.rs`, `settings/{mod,core_settings}.rs`, `texts.rs`,
  `locales/en.json`.
- `crates/engine/src/viewer/browse.rs` (new), `viewer.rs`, `viewer/{session,worker,channel}.rs`, `selection.rs` (a mark
  made elsewhere).
- `crates/engine/tests/it/viewer.rs`; `modules/hotkeys/src/presets.rs`; `crates/control/src/{tools.rs,player/calls.rs}`,
  `player/calls/tests.rs`; `crates/e2e/tests/it/agent/reads.rs`; the bindings and their test; goldens with the settings
  or `keymap-changed`.
- `app/ui/src/logic/{use-slideshow,use-next-picture}.ts` (new),
  `logic/{models,use-viewer,use-viewer-keys,viewer-command,use-picture}.ts`, `kit/contract.ts`,
  `themes/modern/{viewer,picture}.tsx`, `test/plain-kit/index.tsx`, `src/locales/en.json`, their tests;
  `e2e/{viewer-pictures,settings}.spec.ts`, `e2e/{core-mock.ts,fixtures/viewer.ts}`.

## Produces

```rust
// crates/content/src/detect.rs
/// Whether a name is a picture's, by its extension; no file is read.
pub fn is_picture_name(name: &str) -> bool;

// crates/core/src/viewer/request.rs
pub enum ViewerRequest { /* … */
    Browse { viewer: ViewerId, step: BrowseStep },
    Mark { viewer: ViewerId },
}
#[serde(rename_all = "kebab-case")] pub enum BrowseStep { Next, Previous }

// crates/core/src/viewer/view.rs
pub struct ViewerView { /* … */ pub browse: Option<BrowseView> }
/// The place among the folder's pictures, from 1, how many there are, and whether the one shown is selected in the panel.
pub struct BrowseView { pub at: u32, pub of: u32, pub marked: bool }
// ViewerBody::Image gains
    /// The address of the next picture, to be loaded ahead; `None` when there is none or macOS decodes it.
    next: Option<String>,

// crates/core/src/keymap.rs
pub enum ViewerAct { /* … */ Next, Previous, Mark, Slideshow }
// crates/core/src/settings: CoreSection::Viewer, after `Confirmations`; "viewer" as its id
```

`is_picture_name`:
`jpg jpeg jpe jfif png gif webp bmp svg heic heif avif tif tiff icns psd jxl dng cr2 cr3 nef arw raf orf rw2 pef srw`,
in any case.

| Command `viewer-…` | Name             | Description                                                    | Classic       | Mac |
| ------------------ | ---------------- | -------------------------------------------------------------- | ------------- | --- |
| `next`             | Next Picture     | Shows the next picture of the folder.                          | `n`           | `n` |
| `previous`         | Previous Picture | Shows the picture before it in the folder.                     | `p`           | `p` |
| `mark`             | Mark the Picture | Selects the picture shown in its panel, or takes the mark off. | `m`, `Insert` | `m` |
| `slideshow`        | Slideshow        | Shows the pictures of the folder one after the other.          | `s`           | `s` |

An agent plays `next`, `previous` and `mark` (`CoreCall::Viewer`; `Browse` ends at `End::Viewed`, `Mark` at
`End::Nothing`); `viewer-slideshow` is in `NOT_EXPOSED`: a state of the window.

| Setting                         | Kind, default     | Label                                 | Description                                                                          |
| ------------------------------- | ----------------- | ------------------------------------- | ------------------------------------------------------------------------------------ |
| `core.viewer.keep-zoom`         | toggle, off       | Keep the zoom on the next picture     | The next picture is shown at the same zoom and place, not fitted again.              |
| `core.viewer.around`            | toggle, off       | Go from the last picture to the first | After the last picture of the folder comes the first, and before the first the last. |
| `core.viewer.slideshow-seconds` | number 1 to 60, 5 | Seconds per picture in a slideshow    | How long each picture stays before the next one.                                     |

The section's title is the core's text beside the other sections': "Viewer". The UI's: `ui.viewer.at` "{at} of {of}",
`ui.viewer.marked` "Selected", `ui.viewer.slideshow` "Slideshow", `ui.viewer.slideshow-stop` "Stop the slideshow".

### Browsing, in the engine

- **What is gone through**: the rows of the viewer's panel as it shows them now (its order, its filter), the files and
  links whose name is a picture's, and the shown one whatever its name. `browse` is `None` when the shown file is no
  picture, when the panel is in another folder by now, or when the shown row is not in it. The folder is not read again:
  the rows are the panel's.
- **`Browse`** takes the place among them; at an end it does nothing, or goes around by `core.viewer.around`; `Ok`
  either way. With `browse: None` it is `UnknownViewer`. **The panel's cursor moves with it at once** (`CursorMove::To`,
  one `PanelChanged`), so it is on the last one shown however the viewer ends: Escape, an eject or a quit.
- **The session goes on**: its thread, its channel and its token stay, as the picture loaded ahead has their address;
  the `ViewerId` is a new one, as for every file shown. A request with the old number is `UnknownViewer`, and one that
  waits in the mailbox with it is dropped when its turn comes. The view is published at once with the new name and
  `Opening`, the facts emptied.
- **A held key**: a newer `Browse` takes the place of one that waits in the mailbox, counted from the picture asked for
  last, not from the last one drawn; the read under way is dropped after its block. 50 steps read far fewer than 50
  pictures.
- **One that cannot be shown** (gone, no permission, not decoded) says so in its place, and the next step goes on from
  it.
- **The next one**: after a picture is shown, the neighbour in the direction last gone (at first the next) is looked at
  with one head of `PICTURE_HEAD`; when the web view draws it (02/02's rule), the channel's served set becomes the shown
  and that one, and the view is published with `next`. For one macOS decodes `next` is `None`: a decode ahead would hold
  the thread. Nothing is looked at ahead on a phone.
- **Links** are gone through as F3 opens them: the target is shown, with `note.link`. A target in another folder has
  another root, and `next` is `None` before a link.
- **`Mark`** is `SelectRequest::Toggle` on the shown row: the cursor stays; `BrowseView.marked` follows. A selection
  changed by anything else while the viewer is open is seen by `marked` at the next view.
- A rename, a delete or a new file in the folder changes the rows: `at` and `of` are counted again at the next step, and
  a shown file that is gone from the rows goes on from the place it had.

### In the window

- `←` and `→` send `Browse` while `fits` is true, and move the picture otherwise; `Home` and `End` do nothing. `n` and
  `p` always browse.
- `use-next-picture.ts` keeps one `Image()` on `next` and calls `decode()`; the shown `<img>` takes the new address,
  which the web view has decoded.
- `core.viewer.keep-zoom`: the `PictureView` stays from picture to picture, kept inside by `panBy`; off, `FITTED`. The
  turn is always dropped.
- `use-slideshow.ts` sends `Browse { next }` the set seconds after a picture is **drawn**, so a slow one is not cut. It
  stops at the last picture (unless around), at any act of the user on the viewer but `mark`, when the viewer closes,
  and while a question is open. The timer is injected: tests turn it by vitest's fake timers. Running, a button "Stop
  the slideshow" is drawn, and the place is not said aloud at each step.
- The header shows "{at} of {of}" and "Selected" (`role="status"`).

### As built

- **The session is reused** (V41): a step is never refused `viewer-busy`. A thread at a work is left behind and counted
  in `away`: always when it decodes, otherwise while fewer than `HUNG_VIEWERS` are away; from then on the step waits for
  it (V63). So a step goes past a read that hangs, a link to a dead share too.
- **Decodes by permit** (V61, `viewer/decodes.rs`): at most two in the whole engine. The permit is taken in `draw` after
  the bytes are read, without a lock or a reader. A cancel, or a change to Info, ends the read and the wait at once and
  the bytes go; the session is looked at again after the wait. A held arrow over 50 decoded photos starts decodes only
  for steps that are still current.
- **The arrows go on from a file that is no picture** though its name says so: its info is its only mode. In the info of
  a picture they do nothing.
- **The next one is loaded** once the one shown is drawn or failed: the window knows it, the engine only knows what it
  gave out.
- **Two roots, two exact names**: beside a link's target in another folder the channel serves the panel's next file.
- **The token** stays for a step to the picture loaded ahead alone; any other step, a replaced file and a reload have a
  new one, and no name is given twice under one token. Around a folder of two, the one ahead is loaded the first time
  round only.
- **The place** follows the panel at once, not at the next view. A shown file gone from the rows, or filtered out, keeps
  its place and is no longer marked; `Mark` is then refused `unknown-viewer`.
- **The slideshow** waits, rather than ends, under a question, the settings or the palette and while the window is
  hidden, and has all of its seconds
  again after it. A picture that could not be shown has its time too.
- **The settings screen draws a number** as a stepper (`setting-control.tsx`): the first shown setting of that kind.
- The engine's tests are in `crates/engine/tests/it/viewer_browse.rs`.

## Tests

`crates/content/src/detect.rs`: negative `a_text_name_is_no_pictures`, `a_name_without_an_extension_is_no_pictures`;
positive `every_picture_name_in_any_case`.

`crates/engine/tests/it/viewer.rs`, negative: `next_at_the_last_picture_stays`,
`browse_on_a_text_is_refused_unknown_viewer`, `browse_after_the_panel_left_the_folder_is_refused`,
`a_request_with_the_number_of_the_picture_before_is_refused`,
`a_picture_that_is_gone_says_so_and_the_next_step_goes_on`, `a_filtered_picture_is_not_gone_through`,
`only_two_pictures_are_served_at_a_time`, `the_token_dies_when_the_viewer_closes_after_browsing`; positive:
`the_pictures_come_in_the_panels_order`, `around_goes_from_the_last_to_the_first`,
`the_cursor_is_on_the_picture_shown_after_the_close`, `mark_selects_the_shown_picture_and_leaves_the_cursor`,
`many_steps_in_a_row_read_few_pictures` (a held `FakeContent`, `reads()`),
`the_next_picture_has_an_address_and_is_served`, `going_back_loads_the_one_before_ahead`,
`a_picture_macos_decodes_is_not_prepared_ahead`.

`core_settings.rs`: `the_three_settings_of_the_viewer`, `the_viewers_section_is_after_the_confirmations`. `request.rs`,
`view.rs`: the wire forms. `presets.rs`, `commands.rs`: the tables. `player/calls/tests.rs`: negative
`next_without_a_viewer_is_refused`; positive `next_waits_for_the_picture`. `agent/reads.rs`: the list, now 22.

UI. `use-slideshow.test.tsx`, negative: `stops at the last picture`, `stops when the user zooms`,
`waits while a question is open`, `sends nothing after the viewer closes`; positive: `goes on after the set seconds`,
`counts from the picture drawn`. `use-viewer-keys.test.tsx`: negative
`an arrow moves a zoomed picture and does not browse`; positive `an arrow browses while the picture fits`.
`use-next-picture.test.tsx`: `one picture is held ahead`. `use-picture.test.tsx`: `keep-zoom keeps the place`,
`the turn is dropped`. `viewer-command.test.ts`: the four acts. `e2e/viewer-pictures.spec.ts`: negative
`→ at the last picture stays`; positive `→ shows the next and says its place`, `m selects`,
`the slideshow goes on and stops` (Playwright's clock), `Escape leaves the cursor on the last picture`.
`e2e/settings.spec.ts`: the section Viewer.

## Checks

- `cargo nextest run -p commander-content -p commander-core -p commander-engine -p commander-module-hotkeys -p
  commander-control --locked`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then
  `cargo nextest run -p commander-app --locked`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the changes read (the keys and the settings alone), then without
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run test:ui`; `npm run test:e2e:ui`; `npm run lint:ts`; `npm run lint:code`; `npm run knip`

## Docs

- `docs/architecture/README.md`: browsing (whose rows, the cursor, the picture ahead), the section of settings.
  `docs/restrictions/shown-files.md`: the shown picture and the next.

For 09/02's `viewer.md` (a real window): `→` held down through a folder of 200 photos keeps up and stops with the key;
no flash between two pictures; a slideshow over a sleeping display.

## Pre-flight

- The channel serves two pictures at most, both named by the engine; the token dies with the session, however long it
  browsed.
- `Mark` changes the selection alone, on the user's own act; nothing is written.
- The held key: one waiting `Browse`, counted from the picture asked for last.
- `NOT_EXPOSED` goes from 21 to 22 (`viewer-slideshow`). `CoreSection::Viewer` is made here; 03/02 adds to it.
- The slideshow's timer is the UI's and injected; no test waits by the clock.

## Commit

`feat(engine): through the pictures of a folder, and a slideshow`
