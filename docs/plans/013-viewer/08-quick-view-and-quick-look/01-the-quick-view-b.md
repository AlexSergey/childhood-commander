# 013/08/01b — The quick view, part B: the command and the screen

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, modules, control, e2e,
app, ui, docs

`⌃⌘V` covers the panel that is not active with the viewer of part A. The covered panel stays as it is below. The design:
[`../00-design.md`](../00-design.md), "Behaviour", "The UI", "The keys", "The agent"; decisions 2 and 3; agent's calls 1
and 14.

**After this step** a person walks down a folder with the arrows and sees each file they stop at in the other panel;
`⌃⌘V`, Tab or Escape gives that panel back with the folder, cursor and scroll it had.

## Consumes

- 08/01 part A: `ViewerRequest::ToggleQuickView`, `Snapshot.quick_view`, `Event::QuickViewChanged`,
  `quick::{toggle, look, end}`, the reducer and the mock.
- 01/04: `CoreCommand.at`, `KeyContext::{Panels, Viewer}`, the table of the presets with a context per row, `CoreCall`'s
  entry of `view` and `End::Viewed` in the player. 01/05: `kit.Viewer`, `logic/use-viewer.ts`. 07/02: the page's frame.
- As built: `toggle_linked` and `menu_bar_of` as the model of a checked command, `ONCE_PER_PRESS`.

## Files

- `crates/core/src/{keymap,commands,texts}.rs`, `crates/core/locales/en.json`; `crates/engine/src/viewer/quick.rs`,
  `engine.rs`, `menus.rs`; `crates/engine/tests/it/quick_view.rs`.
- `modules/hotkeys/src/presets.rs`; `crates/control/src/player/{calls,end}.rs`, `player/calls/tests.rs`.
- The goldens `fixtures/golden/menu-bar-{classic,mac}.json` and those of `fixtures/sandboxes/golden/` that hold the
  keymap.
- `app/ui/src/ipc/bindings.generated.ts` (written by its test),
  `logic/{use-quick-view.ts (new),use-viewer.ts,use-keymap.ts, models.ts,index.ts}`, `kit/contract.ts`,
  `app/screen.tsx`, `themes/modern/{panel.tsx,viewer.css}`, `locales/en.json`, `test/plain-kit/index.tsx`, their tests;
  `app/ui/e2e/{quick-view.spec.ts (new),sandbox-cases.ts}`, `e2e/fixtures/browse.ts`.
- Docs, below.

## Produces

```rust
// core, keymap.rs, KeyCommand
    QuickView,                                                               // {"kind":"quick-view"}
// control, player/end.rs, End
    /// The quick view has something to show, or is off.
    QuickViewed,
```

The command: id `quick-view`, `at: KeyContext::Panels`, `Applies::Anywhere`, `MenuPlace::new(MenuId::View, 4, 0)`, no
context menu, checked while it is on (`menu_bar_of`; a turn on or off queues `MenuChanged`, as `toggle_linked` does).
Keys: both presets `⌃⌘V`; classic also `⇧F3`.

| Key                                   | English                                                                     |
| ------------------------------------- | --------------------------------------------------------------------------- |
| `core.command.quick-view.name`        | Quick View                                                                  |
| `core.command.quick-view.description` | Shows the file under the cursor in the other panel, and follows the cursor. |

`quick::{toggle, look, end}` take the `Registry` too, from now on, to make the menu bar with its check.

### The panel given back

`PanelProps` gains `cover`:

```ts
/** What is drawn over the whole panel; the panel stays mounted and laid out below, `inert` and hidden. `null`: none. */
readonly cover: ReactNode;
```

- `kit.Panel` draws its section as today, with `inert` and `data-covered` while `cover` is not null, and the cover
  beside it in the same place. The section is never unmounted, so its scroll, its focus history and its rows are what
  they were; no `show_rows` is sent on the way in or out.
- `PanelSlot` gives `cover` when `snapshot.quickView` is not null and its panel is the other one: `<kit.Viewer>` with
  the model of `useQuickView()`. The zone tabs, the filter bar and the picker of the covered panel are below it too.
- What a command changes in the covered panel meanwhile (a copy into its folder, "Same folder in the other panel", an
  unplugged disk) changes it as ever: it is seen when the cover goes.

`ViewerModel` gains `quick: boolean`. With it a kit draws the tabs of the modes, the body and the notes in a
`role="region"` named `ui.viewer.quick` ("Quick view of {name}"; "Quick view" without a name), and no find bar, no
field, no link that can be pressed, no Back.

**The keyboard stays the panel's**: the keymap's context stays `Panels`; the region takes no focus when it appears; a
press on its body prevents the default. An `<iframe>` takes the focus on a click whatever its parent does: when `window`
loses the focus to one inside the region, the hook blurs it and gives the focus back to the window. The wheel scrolls
all modes; the keys of the viewer do nothing.

`use-keymap.ts`: `quick-view` sends `viewer({ kind: 'toggle-quick-view' })`; `quick-view` joins `ONCE_PER_PRESS`. Tab
and Escape need nothing: `switch-panel` and `cancel-sizing` do it in the core. The quick search, an open picker and the
breakdown take their Escape first, as today.

`sandbox-cases.ts`: `quick-view` among the commands of `effective` that answer `null`.

### The agent

`plays(QuickView)` is true: `CoreCall::QuickView` calls `Engine::viewer(ToggleQuickView)`. Turned on it ends at
`End::QuickViewed`: the snapshot has a quick view whose body is not `Opening`; turned off at `End::Nothing`. It follows
the active panel, whatever `panel` the call names, as in the window.

## Tests

`crates/engine/tests/it/quick_view.rs`, positive: `the_menu_is_checked_while_it_is_on`. `presets.rs`: both presets'
rows. `player/calls/tests.rs`: `QuickView` among `the_core_calls_play`; negative
`a_quick_view_still_opening_has_not_ended`.

UI, negative: `use-quick-view.test.tsx` (`null` for the active panel's
side; no model without it), `panel.test.tsx` (`a covered panel stays mounted and inert`,
`sends no row request when the cover goes`), `viewer.test.tsx` (`the quick view has no field and no link to press`).
Positive: the cover on either side; the mode's tab sends `set-mode` with the quick view's id; `kit-swap.test.tsx` over
both kits.

`app/ui/e2e/quick-view.spec.ts`, on the mock, negative: Tab after a click in the quick view still goes to the panels;
the scroll of the covered panel is the same to the pixel after it. Positive: on by `⌃⌘V`, a `quick-view-changed` drawn,
off by each key; a screenshot in the light and the dark appearance.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-control -p commander-module-hotkeys`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, `UPDATE_GOLDEN=1 npm run test:e2e:core`, the
  diff read, then both without the variable
- `npx vitest run` on the changed tests, `npm run test:e2e:ui -- quick-view.spec.ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run lint:ts`,
  `npm run lint:code`, `npm run knip`, `npm run check:crate-deps`

## Docs

- `docs/architecture/README.md`: `PanelProps.cover`, the command and its menu item.

For 09/02's `viewer.md` (a real window): the focus after a click in the quick view's page, the wheel over it, `⌃⌘V` and
`⇧F3` on a real keyboard, the cursor held down on a real folder, a file in iCloud not downloaded.

## Pre-flight

- Classic's `⇧F3` and both presets' `⌃⌘V` are free in the tables of today; the presets' own test of doubles holds it.
- The covered panel stays mounted, `inert`, and sends no request of rows; Tab and Escape stay the core's.
- The keyboard never enters the quick view, a page's frame included.
- `End::QuickViewed` is made here; 09/01 only uses it. `NOT_EXPOSED` stays at 31: the command plays.

## Commit

`feat(ui): the quick view over the other panel`

## Notes from the implementation

- **The encoding is words, not a list**: a list would take the keyboard. `SetEncoding` of the quick view stays the
  core's, with no caller in the window.
- `quick::{look, zones_changed, end}` take the `Registry`, and so do `zone_acts::accept` and `close`: `MenuChanged`
  is queued where the view ends, whichever way it ended.
- `useQuickView` takes the panel it would cover and is `null` for the one the view follows.
- The modern kit's body, notes and tabs moved to `viewer-body.tsx`, which both viewers draw from.
- The footnotes' marks of a document stay buttons: they scroll the quick view and lead nowhere.
