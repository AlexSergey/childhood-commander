# 013/08/02b — Quick Look, part B: the panel

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, macos, modules, testing,
control, app, ui, docs

Space opens the system's own Quick Look panel on the file shown. The design: [`../00-design.md`](../00-design.md), "The
two ports", "The keys", "The agent", "Risks"; agent's calls 2 and 9.

**After this step** Space on a PDF opens it whole. **Whether the panel opens in our window is not verified** (design,
"Risks"): 09/03 looks. Nothing else depends on this part, so it can be taken out alone.

## Consumes

- 08/02 part A: `ViewerInfo` with its preview, `ffi/desktop.rs` as it is. 01/03: `ViewerBody::Info { quick_look }`, the
  worker and the mailbox, `ViewerId`. 01/04: `ViewerAct`, `KeyContext::Viewer`, `NOT_EXPOSED`.
- 03/04: `Desktop`, `DesktopError`, `MacDesktop`, `AppDesktop` (the main thread, at most 2 s), `FakeDesktop`,
  `ViewerView.said`, `objc2-app-kit`. 08/01: which requests the quick view takes.

## Files

- `Cargo.toml`, `crates/macos/Cargo.toml`: `objc2-quick-look-ui` `=0.3.2`, `default-features = false`, only the features
  used; the features of `objc2-app-kit` it needs; `Cargo.lock`.
- `crates/core/src/{desktop.rs,viewer/request.rs,keymap.rs,commands.rs,texts.rs}`, `locales/en.json`.
- `crates/engine/src/viewer.rs`, `viewer/{info,session,worker,quick}.rs`, `engine.rs`;
  `crates/engine/tests/it/viewer.rs`.
- `crates/macos/src/desktop.rs`, `ffi/desktop.rs`, `ffi/quick_look.rs` (new), `ffi.rs`;
  `crates/testing/src/fake_desktop.rs`; `app/tauri/src/desktop.rs`.
- `modules/hotkeys/src/presets.rs`; `crates/control/src/tools.rs`, `player/calls.rs`, its tests;
  `crates/e2e/tests/it/agent/reads.rs` (its list).
- `app/ui/src/themes/modern/viewer-info.tsx`, `logic/{use-viewer,use-viewer-keys,use-keymap}.ts`, `kit/contract.ts`,
  `locales/en.json`, `test/`, `app/ui/e2e/viewer.spec.ts`, `core-mock.ts`; the bindings and the goldens that hold the
  keymap.
- `docs/dependencies.md`, `docs/architecture/README.md`.

## Produces

```rust
// ViewerRequest
    QuickLook { viewer: ViewerId },
// ViewerAct
    QuickLook,
// trait Desktop
    /// Opens the system's Quick Look panel on `path`, or shows `path` in the open one.
    fn show_quick_look(&self, path: &Path) -> Result<(), DesktopError>;
    /// Closes the panel when it is open.
    fn close_quick_look(&self);
```

`{"kind":"quick-look","viewer":7}`. The command `viewer-quick-look`, context `Viewer`, key `Space` in both presets, no
menu.

| Key                                          | English                                                           |
| -------------------------------------------- | ----------------------------------------------------------------- |
| `core.command.viewer-quick-look.name`        | Quick Look                                                        |
| `core.command.viewer-quick-look.description` | Opens the file shown in the Quick Look panel of macOS.            |
| `core.viewer.quick-look.failed`              | Quick Look could not be opened.                                   |
| `core.viewer.quick-look.phone`               | Quick Look does not read a phone. Copy the file to the Mac first. |
| `ui.viewer.quick-look`                       | Quick Look                                                        |

- `quick_look` of `Info` is true for a file or folder on a disk: `ViewerInfo` draws the button. Space works in every
  mode.
- The request goes to the session's worker, which calls the port: so no command waits for the main thread, and **a disk
  that does not answer never brings the panel, and its reads on the main thread, into the window**. Before the call the
  worker asks `facts` again; a file that is gone is said as `failed.gone` in `said`.
- `Refused` and `Failed` are `quick-look.failed` in `said`; a phone's file is `quick-look.phone`. With the quick view's
  id it is `UnknownViewer`. The panel shows a file in the cloud after downloading it, as Finder does: it is the user's
  own press.
- **The panel goes with the viewer**: `Close`, `Browse`, `Follow`, `Back`, a new `Open`, the end of the zone and
  `shutdown` call `close_quick_look` when this session opened it, after the lock is released. An eject calls it before
  it waits for the readers: the panel holds the file open.
- The user closes it by its own Space or Escape; the engine is not told, and a second close does nothing.

`ffi/quick_look.rs`: one `NSResponder` subclass (`define_class!`, main thread only) that answers
`acceptsPreviewPanelControl` with true, gives itself as the data source in `beginPreviewPanelControl` and takes itself
back in `endPreviewPanelControl`; as `QLPreviewPanelDataSource` it has one item, the file's `NSURL`. It is placed after
the main window in the responder chain once, and **keeps what was there as its own `nextResponder`**. `show_quick_look`
sets the URL, then `makeKeyAndOrderFront`, or `reloadData` when the panel is visible; after it `Failed` when the panel's
current controller is not ours. Each `unsafe` block holds one operation with its `// SAFETY:`; the main thread is proved
by a `MainThreadMarker`. The panel is never made by `close_quick_look`: it asks `sharedPreviewPanelExists` first.

In the page, Space reaches the keymap of the viewer unless a button or a field has the focus. `viewer-quick-look` joins
`ONCE_PER_PRESS` and `NOT_EXPOSED`, "opens a panel of macOS in front of the user" (now 32); `plays` is false.

## Tests

`crates/engine/tests/it/viewer.rs`, negative: `quick_look_is_refused_with_the_quick_views_id`,
`quick_look_of_a_phones_file_says_so`, `a_panel_that_fails_is_said`,
`a_disk_that_does_not_answer_never_opens_the_panel`. Positive: `the_panel_is_closed_with_the_viewer` (each way),
`an_eject_closes_the_panel_first`.

The panel is **not** opened in any test: it needs a logged-in session and would come before the user's eyes.

`crates/control`: `viewer-quick-look` among `the_windows_own_commands_do_not_play` and in `NOT_EXPOSED`'s own test.
`crates/core`: `quick_look_is_tagged`. `presets.rs`: `Space` in `Viewer` in both.

UI, negative: no button when `quickLook` is false. Positive: the button and Space send `quick-look`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-macos -p commander-testing -p commander-control
  -p commander-module-hotkeys -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, `UPDATE_GOLDEN=1 npm run test:e2e:core`, the
  diff read, then both without the variable
- `npm run check:deny`, `npm run check:machete`, `npm run check:crate-deps`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run` on the changed tests, `npm run test:e2e:ui -- viewer.spec.ts`, `npm run lint`

## Docs

- `docs/dependencies.md`: the crate, version, licence, why.
- `docs/architecture/README.md`: `Desktop`'s two methods, `ffi/quick_look.rs`.

For 09/02's `viewer.md` (a real window): the panel opening, its Space and Escape, the keyboard back in the viewer after
it; the panel closing with the viewer and before an eject.

## Pre-flight

- `unsafe` is in `ffi/quick_look.rs` alone, on the main thread, proved by a `MainThreadMarker`; the responder keeps the
  one that stood after the window, so no other key is lost.
- An eject closes the panel before it waits for readers, as the panel holds the file open.
- `quick_look` is `false` since 01/03 and becomes true here, with the request that answers it.
- An agent cannot open it: `NOT_EXPOSED`, and `plays` is false.

## Commit

`feat(app): the Quick Look panel on the file shown`

## Notes from the implementation

- **For 09/02's `viewer.md`**, besides the list above:
  - Space held down: its repeats reach the panel, which may close at once.
  - The second use: close the viewer, open another file, press Space; the panel shows that file and is not empty. The
    same with the panel still open.
  - The panel in full screen closed by an eject.
  - When a press says `quick-look.failed`, two things to look at. `currentController` is asked right after
    `updateController`, and nothing in the system's header promises that it is ours by then. And the `WKWebView` stands
    before our responder in the chain and has `acceptsPreviewPanelControl:` too: should it accept, ours is never asked.
- The tests of the engine are in `viewer_quick_look.rs`, beside the other `viewer_*.rs`.
- `ONCE_PER_PRESS` holds the kinds of the panels' commands. The viewer's own keys act once a press already
  (`useViewerKeys`), so nothing joins it; a test holds a held Space.
- Space on a focused `<summary>` opens the details, as it presses a button, and is no Quick Look.
- `quick_look` is `false` in the quick view, whose keyboard is the panel's.
- `ViewerModel.said` is new: without it a panel that failed over the info, a picture or a page would be silent.
- The thread that asks for the panel counts as a reader of the zone, so an eject waits for a panel being opened.
- A close is never given up. A quit may wait about 4 s, twice `DESKTOP_WAIT`, when a panel is open and another is being
  asked for as it begins: the show is given up after 2 s, then the close is waited for 2 s more. That is within the
  engine's limit for a quit (5 s) and takes from it. The second wait stays: an eject needs it.
- A panel that takes its file from us is always told to ask for it again: macOS may keep our control while the panel is
  hidden, and then asks for nothing when it is back.
- Space no longer scrolls the viewer by a page; Page Down does.
