# 009/04/02 — The breakdown on screen

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** app, ui, e2e, docs

The one IPC command of the breakdown and everything drawn: `breakdown { request }` from the UI to `Engine::breakdown`;
the keymap's `show-breakdown`; the model of the open breakdown (`use-breakdown.ts`: the title, the total, the lines
with their size and share, the highlighted line, ↑ ↓ Enter Backspace Escape); the kit's new `Breakdown`, drawn by a
kit's `Panel` in place of its rows while it is open; the keymap paused meanwhile; the UI e2e and its screenshot. The
design: [`../00-design.md`](../00-design.md), "Implementation" ("The shell", "The UI", "Dictionary keys", "End to
end"); decision 17; agent's call 16.

## Consumes

- 04/01: `BreakdownRequest`, `BreakdownView`, `BreakdownLine`, `BreakdownOthers`, `Engine::breakdown`,
  `Snapshot.breakdown`, `breakdown-changed` in the reducer, `breakdownView` and `events.breakdownChanged` in
  `app/ui/src/test/fixtures.ts`.
- 01/01: `KeyCommand::ShowBreakdown` (`{ kind: 'show-breakdown' }` on the wire), the command `show-breakdown` (View
  1, 3; context `Entry`; no default key).
- 02/01: `sizeText(size: SizeView, i18n: Pick<I18n, 'locale' | 't'>): string` (`app/ui/src/logic/size-text.ts`:
  `bytes`/`counted` by `formatSize`, `counted` partial as `ui.size.at-least`, `counting` as `ui.size.counting`,
  `unknown` empty).
- The stack as built: `app/tauri/src/commands.rs`, `lib.rs`, `build.rs`, `capabilities/default.json`,
  `tests/bindings.rs`, `tests/config.rs`; `app/ui/src/ipc/{commands,index}.ts`, `logic/use-keymap.ts` (`commandFor`),
  `logic/use-panel.ts`, `logic/models.ts` (`PanelModel`), `logic/use-palette.ts` (the model's `onKeyDown` and the
  focus given back on close: the pattern followed), `app/screen.tsx` (`paused`), `kit/contract.ts` (`ThemeKit`),
  `themes/modern/{index,panel}.tsx`, `test/plain-kit/index.tsx`; e2e `open-browse.ts`, `core-mock.ts`,
  `fixtures/browse.ts`, `screens.spec.ts`.

## Files

- `app/tauri/tests/config.rs` — `handler().len()` 36.
- `app/tauri/src/commands.rs` — `breakdown` and its tests; `app/tauri/src/lib.rs` — `commands::breakdown` last in
  `generate_handler!`; `app/tauri/build.rs` — `"breakdown"` last; `app/tauri/capabilities/default.json` —
  `"allow-breakdown"` last; `app/tauri/tests/bindings.rs` — `listed::<BreakdownRequest>` before `BreakdownView`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `app/ui/src/ipc/commands.ts` — `breakdown: 'breakdown'`; `app/ui/src/ipc/index.ts` — `breakdown`;
  `app/ui/src/ipc/index.test.ts` — its test.
- `app/ui/src/i18n/format.ts` — `formatShare`; `app/ui/src/i18n/index.ts` — exported; `app/ui/src/i18n/format.test.ts`
  — its tests.
- `app/ui/src/logic/models.ts` — `BreakdownModel`, `BreakdownLineModel`, `BreakdownOthersModel`;
  `PanelModel.breakdown`.
- `app/ui/src/logic/use-breakdown.ts` (new) — `useBreakdown`; `app/ui/src/logic/use-breakdown.test.tsx` (new); not
  exported from `app/ui/src/logic/index.ts`: only `use-panel.ts` uses it.
- `app/ui/src/logic/use-panel.ts` — `breakdown: useBreakdown(panel)`; `app/ui/src/logic/use-panel.test.tsx` — its tests.
- `app/ui/src/logic/use-keymap.ts` — `case 'show-breakdown'`; `app/ui/src/logic/use-keymap.test.tsx` — its tests (the
  mocked core gains `breakdown`).
- `app/ui/src/app/screen.tsx` — `paused` also while a breakdown is open; `app/ui/src/app/screen.test.tsx` — its test.
- `app/ui/src/kit/contract.ts` — `BreakdownProps`, `ThemeKit.Breakdown`; `app/ui/src/kit/index.ts` — the type exported.
- `app/ui/src/themes/modern/breakdown.tsx` (new), `breakdown.css` (new, imported in `index.ts`, semantic tokens only),
  `index.ts` (`Breakdown` in `modernKit`), `panel.tsx` (the breakdown in place of the column headers and the list),
  `breakdown.test.tsx` (new).
- `app/ui/src/test/plain-kit/index.tsx` — `Breakdown`; its `Panel` draws it in place of its list.
- `app/ui/src/locales/en.json` — the UI keys below.
- `app/ui/e2e/fixtures/breakdown.ts` (new) — the views below; `app/ui/e2e/breakdown.spec.ts` (new);
  `app/ui/e2e/screens.spec.ts` — `the breakdown looks the same`;
  `app/ui/e2e/screenshots/screens.spec.ts/modern/breakdown-{chromium,webkit}.png` (new, looked at before the commit).

## Produces

```rust
// app/tauri/src/commands.rs
/// Opens, enters, leaves or closes the breakdown.
#[tauri::command(async)]
pub(crate) fn breakdown(engine: State<'_, Engine>, request: BreakdownRequest) -> Result<(), Refusal> {
    engine.breakdown(request).map_err(|error| error.refusal())
}
```

The app has 36 commands from this step: the handler, `build.rs`, the capability and the UI's `COMMANDS` agree
(`tests/config.rs`).

```ts
// app/ui/src/ipc/index.ts
/** Opens, enters, leaves or closes the breakdown; the view comes by `breakdown-changed`. */
export const breakdown = (request: BreakdownRequest): Promise<void> => call('breakdown', { request });

// app/ui/src/i18n/format.ts
/** A share given in per mille as a percentage of the locale, at most one decimal: 600 → "60%", 4 → "0.4%". */
export const formatShare = (perMille: number, locale: Locale): string => …; // Intl.NumberFormat percent, cached

// app/ui/src/logic/models.ts
export type BreakdownLineModel = {
  readonly folder: boolean;
  readonly highlighted: boolean;
  readonly line: number;
  readonly name: string;
  /** Goes into the line's folder; `null` for a file's or a link's line. */
  readonly open: (() => void) | null;
  /** `ui.breakdown.share` with the share by `formatShare`. */
  readonly share: string;
  /** The share in per mille, for the bar. */
  readonly shareValue: number;
  /** `sizeText` of the line's size. */
  readonly size: string;
};
export type BreakdownOthersModel = { readonly name: string; readonly share: string; readonly shareValue: number;
  readonly size: string };
export type BreakdownModel = {
  /** Back a folder; `null` at the first one. */
  readonly back: (() => void) | null;
  readonly close: () => void;
  readonly lines: readonly BreakdownLineModel[];
  readonly others: BreakdownOthersModel | null;
  /** ↑ ↓ (clamped), Home, End, Enter (into a folder's line), Backspace (back), Escape (close). */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  /** The core's title, resolved. */
  readonly title: string;
  /** `ui.breakdown.counting` while counting, else `ui.breakdown.total` with the whole by `sizeText`. */
  readonly total: string;
};
export type PanelModel = { /* … as today, then: */
  /** The breakdown open over this panel; `null` when none is. */
  readonly breakdown: BreakdownModel | null;
};

// app/ui/src/logic/use-breakdown.ts
/** The model of the breakdown open over `panel`; `null` when none is, or it is the other panel's. */
export const useBreakdown = (panel: PanelId): BreakdownModel | null;

// app/ui/src/logic/use-keymap.ts, commandFor
case 'show-breakdown': {
  return (): Promise<void> => breakdown({ kind: 'show', panel: active });
}

// app/ui/src/kit/contract.ts
/** The breakdown, drawn by a kit's `Panel` in place of its rows; its list takes the focus when it is drawn. */
export type BreakdownProps = { readonly model: BreakdownModel };
export type ThemeKit = { /* … */ readonly Breakdown: ComponentType<BreakdownProps> /* … */ };
```

- `useBreakdown`: reads `snapshot.breakdown` (`useCore`); the highlighted line is the UI's own state, kept as
  `{ segments: string, line: number }` (the segments joined by `/`): a new folder (other segments) or a line no
  longer shown highlights the first line. Enter on a folder's line sends `breakdown({ kind: 'into', line })`; on a
  file's or a link's line nothing. Backspace sends `{ kind: 'back' }` (also at the first folder: the core does
  nothing), Escape `{ kind: 'close' }`; every send through `useSend`. The element that had the focus when the breakdown
  opened (taken in a layout effect, as the palette does) gets it back when it closes.
- `app/screen.tsx`: `paused: settings.open || covered || paletteShown || breakdownOpen`, `breakdownOpen =
  useCore((state) => (state.snapshot?.breakdown ?? null) !== null)`.
- The modern `Breakdown`: a `section` labelled `ui.kit.breakdown`, a header with the title, the total, a Back button
  (`ui.breakdown.back`, drawn only when `back` is set) and a Close button (`ui.breakdown.close`); a `listbox` (focused
  on mount, `onKeyDown` → `model.onKeyDown(event.nativeEvent)`) of `option`s, `aria-selected` on the highlighted one,
  each with its name (a folder's with the folder icon), size, share and a bar whose width is `shareValue / 10` %; a
  click on a folder's line runs `open`; the others line last, not an option. The plain kit draws the same roles and
  names, no bar.

UI keys (`app/ui/src/locales/en.json`): `"ui.breakdown.back": "Back"`, `"ui.breakdown.close": "Close"`,
`"ui.breakdown.counting": "Counting…"`, `"ui.breakdown.share": "{share}"`, `"ui.breakdown.total": "{size} in all"`,
`"ui.kit.breakdown": "Where the space goes"`.

`app/ui/e2e/fixtures/breakdown.ts`: `DOCS_BREAKDOWN` (left, segments `['docs']`, lines `inner` folder counted 600,
`big.bin` file 300, `notes.txt` file 100, total counted 1000), `INNER_BREAKDOWN` (segments `['docs', 'inner']`, one
line `c.txt` 600), `COUNTING_BREAKDOWN` (as `DOCS_BREAKDOWN` with `inner` counting and the total counting),
`breakdownSnapshot(view)` (`browseSnapshot` with `breakdown: view`).

## Tests

- `app/tauri/src/commands.rs`, negative `breakdown_into_without_one_is_refused_unknown_line` (`Err` with code
  `unknown-line`); positive `breakdown_close_without_one_is_ok`.
- `app/ui/src/ipc/index.test.ts`, positive `sends breakdown with the request` (`{ request: { kind: 'into', line: 3 } }`
  to `breakdown`).
- `app/ui/src/i18n/format.test.ts`, negative `a share of nothing is 0%`; positive `a share is a percentage with at most
  one decimal` (600 → `60%`, 4 → `0.4%`, 1000 → `100%`).
- `app/ui/src/logic/use-breakdown.test.tsx`, negative `is null without a breakdown`, `is null on the other panel`,
  `Enter on a file's line sends nothing`; positive `the lines carry the core's order, sizes and shares`, `the total
  says counting until it is counted`, `↓ and ↑ move the highlight and stop at the ends`, `Enter on a folder's line sends
  into`, `Backspace sends back and Escape sends close`, `a new folder highlights its first line again`.
- `app/ui/src/logic/use-panel.test.tsx`, positive `the panel carries the breakdown open over it`.
- `app/ui/src/logic/use-keymap.test.tsx`, positive `show-breakdown sends breakdown show on the active panel` (the
  command run through `runCommand`: no default key).
- `app/ui/src/app/screen.test.tsx`, negative `no key reaches the keymap while a breakdown is open` (Tab sends no
  `activate_panel`).
- `app/ui/src/themes/modern/breakdown.test.tsx`, negative `a file's line opens nothing on a click`, `the first folder
  has no Back button`; positive `draws the title, the total and the lines with their bars`, `the list takes the focus`.
- `app/ui/e2e/breakdown.spec.ts` (keyboard only, the mocked core; opened on `breakdownSnapshot(DOCS_BREAKDOWN)`),
  `describe('negative cases')`: `Enter on a file's line sends nothing` (↓ to `big.bin`, Enter → no `breakdown` call),
  `the keymap is paused while it is open` (Tab → no `activate_panel`); `describe('positive cases')`: `the lines are
  drawn in the core's order with their shares` (`inner` 60%, `big.bin` 30%, `notes.txt` 10%; the list focused), `Enter
  goes into the highlighted folder` (Enter → `breakdown` `{ kind: 'into', line: <inner's id> }`; the answer pushes
  `breakdown-changed` with `INNER_BREAKDOWN` → its title and its line shown), `Backspace goes back` (from
  `INNER_BREAKDOWN` → `{ kind: 'back' }`), `Escape closes and the rows come back` (→ `{ kind: 'close' }`; the answer
  pushes `breakdown-changed` with `null` → the panel's rows shown, the breakdown gone).
- `app/ui/e2e/screens.spec.ts`: `the breakdown looks the same` (`breakdownSnapshot(COUNTING_BREAKDOWN)`: one counting
  line and the total counting, `breakdown.png`).

## Checks

- `cargo nextest run -p commander-app` (after `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`,
  the diff read: `BreakdownRequest` only)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/i18n src/logic src/app src/themes src/kit` (in `app/ui`), `npm run lint:ts`,
  `npm run lint:code`, `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only (look at both images), then
  `npm run test:e2e:ui` (every other screenshot unchanged)

## Docs

`docs/architecture/README.md`: the layer line and "Events and commands" — thirty-six commands, `breakdown` (`request`: show, into, back, close;
the view comes by `BreakdownChanged`); "UI" — the kit's `Breakdown`, drawn by a kit's `Panel` in place of its rows; the
keymap paused while it is open; the highlighted line is the UI's own.

## Commit

`feat(ui): the breakdown drawn in the panel`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- 36 commands after this step, the plan's last IPC change (ruling C3): `tests/config.rs` asserts 36.
- Ruling C6: the title and the others' line are the core's `Text`s, resolved by the UI's `t`; `formatShare` only
  formats the per mille the core gives; the UI sorts, sums and divides nothing.
- `app/ui/e2e/breakdown.spec.ts` and the screenshot `breakdown` are made here once (ruling C8); 05/02 does not repeat
  the breakdown's flow.
- `show-breakdown` has no default key: `sandbox-cases.ts`'s `effective` keeps it in the `null` group, and the runner's
  `command` step calls nothing for it (no case opens a breakdown).
