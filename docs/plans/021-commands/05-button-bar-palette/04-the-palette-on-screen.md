# 021/05/04 — The palette on screen

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** ui, e2e, docs

The command palette drawn by every kit: ⇧⌘P (`open-palette`), Commands › Find a command… or a line of the palette
itself opens it in the frame's `question` slot; the field sends `findCommands` on every change and the last answer
wins; ↑ ↓ move the highlight, Enter runs the highlighted line's command when it is enabled (the palette closes first,
then the command runs through `runCommand`, as its key would), Escape closes it; a greyed line runs nothing; the
matched letters are marked from the core's `marks`; the focus goes back to where it was on close. The keymap is paused
while it is open. No IPC change. The design: [`../00-design.md`](../00-design.md), "Goals" 6, "Implementation" ("The
UI": `use-palette.ts`, the kit's `Palette`; "Dictionary keys": `ui.palette.*`; "End to end": `palette.spec.ts`,
`screens.spec.ts`); decisions 8 and 14.

## Consumes

- 05/03: `PaletteEntry` (generated), `findCommands(query)` in `app/ui/src/ipc/index.ts`.
- 02/03: `runCommand(command: KeyCommand): void` of `app/ui/src/logic/use-keymap.ts` (dropped while paused); the
  native menu's `menu-activated` → `runCommand`; `keyLabel` (`logic/key-label.ts`) for a chord.
- 01/02, 02/01: `KeyCommand::OpenPalette` and its place, Commands group 0 "Find a command…"; the presets' ⇧⌘P.
- The UI as built: `app/screen.tsx` (the `question` slot, `useKeymap({ onOpenSettings, onShowKeys, paused, menu })`),
  `logic/use-keymap.ts` (`KeymapOptions`, `commandFor`), `logic/use-send.ts`, `kit/contract.ts`, `kit/focus-trap.ts`,
  `themes/modern/{index.ts, dialogs.css, icons.tsx}`, `test/plain-kit/index.tsx`, `app/kit-swap.test.tsx`,
  `locales/en.json`; e2e `open-browse.ts`, `core-mock.ts` (`answering`, `inSequence`, `coreCalls`, `pushEvent`),
  `fixtures/questions.ts` (`asked`), `screens.spec.ts`.

## Files

- `app/ui/src/logic/models.ts` — `PaletteModel`, `PaletteLineModel`.
- `app/ui/src/logic/use-palette.ts` (new), `use-palette.test.tsx` (new); `logic/index.ts` exports it.
- `app/ui/src/logic/use-keymap.ts`, `use-keymap.test.tsx` — `KeymapOptions.onOpenPalette`; `commandFor`'s
  `open-palette` (and `runCommand`'s) calls it.
- `app/ui/src/app/screen.tsx` — the palette's open state, the slot (`question ?? outcomeDialog ?? palette`), `paused`
  includes it, a question shown closes it; `screen.test.tsx` — those rules.
- `app/ui/src/kit/contract.ts` — `PaletteProps`, `ThemeKit.Palette`.
- `app/ui/src/themes/modern/palette.tsx` (new), `palette.test.tsx` (new), `dialogs.css` (the palette's rules),
  `icons.tsx` — `chevron-right`; `index.ts` — `Palette`.
- `app/ui/src/test/plain-kit/index.tsx` — `Palette`; `app/ui/src/app/kit-swap.test.tsx`.
- `app/ui/src/locales/en.json` — `ui.palette.placeholder` Find a command, `ui.palette.none` No command matches.
- `app/ui/e2e/fixtures/palette.ts` (new), `app/ui/e2e/palette.spec.ts` (new).
- `app/ui/e2e/screens.spec.ts` — one screen; `app/ui/e2e/screenshots/screens.spec.ts/modern/palette-{chromium,
  webkit}.png` (new, looked at before the commit).

## Produces

```ts
// app/ui/src/logic/models.ts
// The title's pieces reuse the settings search's `TextPart { mark, text }` (marked when the core matched it).
export type PaletteLineModel = {
  /** A stable key: the JSON of the line's command. */
  readonly key: string;
  readonly title: readonly TextPart[];
  /** The chord as written on a keyboard (`keyLabel`), `null` without one. */
  readonly chord: null | string;
  /** The menu and submenu titles, outermost first. */
  readonly place: readonly string[];
  readonly enabled: boolean;
  readonly highlighted: boolean;
  /** Runs the line when enabled (as Enter on it). */
  readonly choose: () => void;
};
export type PaletteModel = {
  readonly query: string;
  readonly setQuery: (query: string) => void;
  readonly lines: readonly PaletteLineModel[];
  /** `ui.palette.none` when the query matched nothing; `null` otherwise. */
  readonly empty: null | string;
  readonly placeholder: string; // ui.palette.placeholder, also the dialog's label
  /** ↑ ↓ (wrapping), Home, End, Enter, Escape; any other key types. */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  readonly close: () => void;
};

// app/ui/src/logic/use-palette.ts
type PaletteOptions = {
  readonly open: boolean;
  /** Closes the palette; the focus goes back to what had it when it opened. */
  readonly close: () => void;
  /** Runs a chosen command once the palette is closed (the screen calls `runCommand` after the re-render). */
  readonly choose: (command: KeyCommand) => void;
};
/** The palette's model, `null` while it is closed. */
export const usePalette = (options: PaletteOptions): PaletteModel | null;

// app/ui/src/logic/use-keymap.ts
type KeymapOptions = {
  readonly menu: NativeMenuApi;          // 02/03
  readonly onOpenPalette: () => void;    // new
  readonly onOpenSettings: () => void;
  readonly onShowKeys: () => void;       // 01/07
  readonly paused: boolean;
};

// app/ui/src/kit/contract.ts
export type PaletteProps = { readonly model: PaletteModel };
export type ThemeKit = { /* … */ readonly Palette: ComponentType<PaletteProps> };
```

The rules of `usePalette`: on open the query is `''` and `findCommands('')` is sent; every change sends
`findCommands(query)` with a sequence number and an answer older than the last sent is dropped; the highlight resets to
the first enabled line on every answer; a refusal empties the lines and goes to the frame's notice (`useSend`). The
title's parts are cut from `marks` over `Array.from(title)` (the core counts characters, not UTF-16 units). Enter on
an enabled line: `close()`, then the screen runs the command on the next render, when the keymap is no longer paused;
Enter on a greyed line does nothing and the palette stays.

The modern `Palette`: a `role="dialog"` labelled by the placeholder, focus-trapped, at the top centre over the
panels; an `<input role="combobox" aria-expanded aria-controls aria-activedescendant>` and a `role="listbox"`, each
line a `role="option"` with `aria-selected` (highlighted) and `aria-disabled` (greyed): the title with its marked
parts in `<mark>`, the place as its titles separated by the `chevron-right` icon, the chord at the end; a click on an
enabled line chooses it. With no line, the `ui.palette.none` text in the list's place.

## Tests

- `app/ui/src/logic/use-palette.test.tsx`, negative: `is null while closed`, `an older answer arriving last is
  dropped`, `Enter on a greyed line runs nothing and keeps it open`, `a refused find_commands empties the lines and
  shows the core's text`, `a query that matches nothing says so`; positive: `opening sends find_commands with an empty
  query`, `typing sends the query and the highlight goes to the first enabled line`, `ArrowDown and ArrowUp move the
  highlight and wrap`, `Enter closes, then the line's command is chosen`, `Escape closes and chooses nothing`, `the
  marks cut the title into parts by characters` (a title with an astral character).
- `app/ui/src/logic/use-keymap.test.tsx`, negative `Shift+Meta+P while paused opens nothing`; positive `open-palette
  calls onOpenPalette`.
- `app/ui/src/app/screen.test.tsx`, positive: `the palette pauses the keymap`, `a question shown closes the palette`.
- `app/ui/src/themes/modern/palette.test.tsx`, negative: `a greyed line is aria-disabled and a click chooses nothing`;
  positive: `draws a labelled dialog with a combobox and a listbox`, `marks the matched parts`, `shows the place and
  the chord`, `aria-activedescendant follows the highlight`.
- `app/ui/src/app/kit-swap.test.tsx`: the plain kit draws the same roles and labels.
- `app/ui/e2e/palette.spec.ts` (`fixtures/palette.ts`: the lines of `''` and of `nf`), `describe('negative cases')`:
  `⇧⌘P does nothing while a question is shown`, `Enter on a greyed line runs nothing and the palette stays`, `Escape
  closes it, nothing runs and the focus is back in the panel`, `a query that matches nothing says so`;
  `describe('positive cases')`: `⇧⌘P opens it and lists the lines of an empty query` (`find_commands` with `{ query:
  '' }`), `typing narrows the lines and marks the matched letters` (`find_commands` `nf`; `inSequence` answers),
  `↓ then Enter runs the line's command and closes` (`run_action` `file-operations.make-folder` on `left`, the same
  call as F7), `a core command runs as its key would` (Settings… opens the settings), `Commands › Find a command…
  opens it` (`menu-activated` of the item's id read from `set_menu`).
- `app/ui/e2e/screens.spec.ts`: `the palette looks the same` (query `nf`, one greyed line).

## Checks

- `npx vitest run src/logic src/themes/modern src/app src/kit` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only (look at both images), then
  `npm run test:e2e:ui` (every other screenshot unchanged)

## Docs

`docs/architecture/README.md`, "UI": the kit's `Palette`, drawn in the frame's `question` slot while open, the keymap
paused; a chosen line runs through the keymap's own path after the palette closes.

## Commit

`feat(ui): the command palette on ⇧⌘P`

## Pre-flight

- `KeymapOptions` keeps every option the earlier steps gave it (`menu`, `onShowKeys`) and gains `onOpenPalette`.
- `runCommand` drops a command while the keymap is paused and the open palette pauses it: the palette closes first
  and the screen runs the chosen command on the next render (no change to 02/03's `runCommand`).
