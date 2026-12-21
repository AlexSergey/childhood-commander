# 010/05/02 — The picker on screen

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** ui, docs

Each theme's kit draws the open picker over its panel's rows, as the breakdown is drawn: the title, the typed text, the
rows with their letter, label, detail and state, greyed for `missing` and `zone-absent`, the current one marked. The
logic hook sends what is typed and picks; the highlight is the UI's own. The design:
[`../00-design.md`](../00-design.md), "The UI" (`Picker`, `use-picker.ts`), "The keys" (in a picker).

**After this step** the user opens History (⌥↓), Recent folders (⇧⌘R) and Places, filters by typing, picks with Enter,
a letter, or ⌘ for the other panel.

## Consumes

- 05/01: `PickerView`, `PickerItemView`, `PickerKind`, `PickTarget`, `PickerRequest`, `PlaceState`, the IPC `picker`,
  `snapshot.picker` kept by `reduce.ts`.
- As built: the breakdown's way on screen — `BreakdownModel`, `useBreakdown` (keys on the window while it is open, the
  keymap paused, a command from a menu closes it first), `PanelModel.breakdown` drawn by the kit's `Panel` in place of
  its rows; the plain kit of the tests; `virtual-range`.

## Files

- `app/ui/src/logic/models.ts` (`PickerModel`, `PickerRowModel`, `PanelModel.picker`), `app/ui/src/logic/use-picker.ts`
  (new) and `use-picker.test.tsx`, `app/ui/src/logic/use-panel.ts` and its test, `app/ui/src/logic/use-keymap.ts`
  (paused while a picker is open), `app/ui/src/logic/use-native-menu.ts` (a menu command closes the picker first),
  `app/ui/src/logic/index.ts`.
- `app/ui/src/kit/contract.ts` (`PickerProps`, `Kit.Picker`), `app/ui/src/kit/index.ts`,
  `app/ui/src/test/plain-kit/index.tsx`, `app/ui/src/test/fixtures.ts`.
- `app/ui/src/themes/modern/picker.tsx`, `picker.css`, `picker.test.tsx` (new), `panel.tsx`, `index.ts`.
- `app/ui/src/locales/en.json`.
- `app/ui/e2e/pickers.spec.ts`, `app/ui/e2e/fixtures/pickers.ts` (new), its screenshots.

## Produces

```ts
// app/ui/src/logic/models.ts
export type PickerRowModel = {
  readonly id: PickerItemId;
  readonly label: string;
  readonly detail: null | string;
  readonly letter: null | string;
  readonly state: PlaceState;
  /** `ui.picker.state.missing` / `.zone-absent`; `null` for `here`. */
  readonly stateText: null | string;
  readonly current: boolean;
  readonly highlighted: boolean;
};

/** The picker open over a panel; its keys are taken by `usePicker` on the window: a kit binds no key. */
export type PickerModel = {
  readonly title: string;
  readonly typed: string;
  /** `ui.picker.filter`, the field's placeholder and label. */
  readonly placeholder: string;
  /** `ui.picker.empty` when no item is shown; `null` otherwise. */
  readonly empty: null | string;
  readonly rows: readonly PickerRowModel[];
  readonly pick: (id: PickerItemId) => void;
  readonly close: () => void;
};

// PanelModel
  /** The picker open over this panel; `null` when none is. */
  readonly picker: PickerModel | null;

// app/ui/src/kit/contract.ts
export type PickerProps = { readonly model: PickerModel };
// Kit: readonly Picker: ComponentType<PickerProps>;
```

**`usePicker`** (on the window, while `snapshot.picker` is not `null`; the keymap is paused, as for the breakdown):

| Key | Sends |
| --- | --- |
| a printable key, no ⌘ / ⌃ | `typed` with the key appended, `this-panel` |
| Backspace | `typed` without its last character (nothing when empty) |
| ⌘ and a letter, while nothing is typed | `typed` with the letter, `other-panel` (the core picks or does nothing) |
| ↑ / ↓ | nothing: the highlight moves (wrapping), the UI's own |
| Enter / ⌘Enter | `pick` of the highlighted row, `this-panel` / `other-panel` |
| Escape | `close` (07/04 makes it leave a group first) |

The highlight goes back to the first row when the rows change; a click on a row picks it for this panel. A refused
pick shows its refusal as every refusal is shown (the notice), the picker staying open.

| Key | English |
| --- | --- |
| `ui.picker.filter` | Type to filter |
| `ui.picker.empty` | Nothing here |
| `ui.picker.state.missing` | Not there now |
| `ui.picker.state.zone-absent` | Its disk is not connected |

The modern kit: a list (`role="listbox"`, labelled by the title) over the panel's rows, the typed text in a line
above it, each option with its letter in a key cap, its label, its detail dimmer and its state; a greyed row for
`missing` and `zone-absent`, the current one with the panel's cursor mark. No logic in the component.

## Tests

`app/ui/src/logic/use-picker.test.tsx`, negative: "⌘ with a letter after typing sends nothing", "Backspace with nothing
typed sends nothing", "keys reach no command while the picker is open"; positive: "typing sends the whole text", "Enter
picks the highlighted row for this panel", "⌘Enter picks it for the other panel", "Escape closes", "the highlight
returns to the first row when the rows change".

`app/ui/src/themes/modern/picker.test.tsx`, negative: "a missing row is greyed and says why", "an empty list says so";
positive: "the rows show letter, label and detail", "the current row is marked". `use-panel.test.tsx`: the picker is
the panel's while it is open over it.

`app/ui/e2e/pickers.spec.ts` (mocked core, keyboard only, negatives first): "a refused pick keeps the list open",
"Escape closes the list and gives the keys back to the panel"; then "⌥↓ shows the history, ↓ and Enter pick", "a
letter picks a place", "⌘ with a letter picks for the other panel"; screenshots of the places and the history (a
missing row).

## Checks

- `npx vitest run src/logic src/kit src/themes src/app` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`, `npm run lint:css` where the repository runs it
- `npm run test:e2e:update --workspace app/ui` for the new screenshots only (look at each), then `npm run test:e2e:ui`
  (every other screenshot unchanged)

## Docs

`docs/architecture/README.md`, "UI": the kit's `Picker`, drawn by a kit's `Panel` in place of its rows; the keymap
paused while it is open; the highlight is the UI's own.

## Commit

`feat(ui): the pickers drawn over the panel`
