# 021/05/02 — The button bar on screen

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** ui, e2e, docs

The bar drawn by every kit: `ThemeKit.ButtonBar` in a new frame slot `FrameProps.buttonBar` above the panels, `null`
while the bar is hidden; a button runs its command through `runCommand` (the keymap's own path, dropped while the
keymap is paused), a greyed one does nothing; an arranging mode ("Arrange the buttons") moves a button by dragging or by
⇧← and ⇧→ and sends `move-button`; the buttons' part of the commands' settings section (new, label, icon, runs, save,
remove, up, down) on `useUserCommands`. No IPC change. The design: [`../00-design.md`](../00-design.md), "The button
bar", "Implementation" ("The UI": `use-button-bar.ts`, the kit; "Dictionary keys": `ui.buttons.*`; "End to end":
`button-bar.spec.ts`, `screens.spec.ts`); agent's call 14.

## Consumes

- 05/01: `ButtonBarView`, `ButtonView`, `ButtonDraft`, `RunnableView`, `UserCommandsView.buttons`, `.runnable`,
  `UserCommandsEdit`'s `save-button`, `remove-button`, `move-button`, the store's `snapshot.buttons`, the
  `buttons-changed` reduction, `commandFor`'s `toggle-button-bar`.
- 02/03: `runCommand(command: KeyCommand): void` of `app/ui/src/logic/use-keymap.ts` (the pause rule); the native
  menu's ids (`m:` and the command) and its `menu-activated` handling in `use-native-menu.ts`, the `set_menu` call.
- 04/05: `useUserCommands` (`app/ui/src/logic/use-user-commands.ts`) and its model type in `logic/models.ts`, the
  kit's `CommandsEditor` (`CommandsEditorProps { model }`, modern and plain), `editUserCommands`, `getUserCommands`;
  the `invalid-fields` display under a field as the question model does.
- The UI as built: `kit/contract.ts` (`FrameProps`, `ThemeKit`), `app/screen.tsx`, `themes/modern/{frame.tsx,
  icons.tsx, index.ts, modern.css}`, `test/plain-kit/index.tsx`, `app/kit-swap.test.tsx`, `logic/models.ts`,
  `logic/index.ts`, `locales/en.json`, e2e `open-browse.ts`, `core-mock.ts` (`answering`, `pushEvent`, `coreCalls`),
  `screens.spec.ts`.

## Files

- `app/ui/src/logic/models.ts` — `ButtonModel`, `ButtonBarModel`, `ButtonDraftModel`; the user commands' model gains
  `buttons`, `newButton`.
- `app/ui/src/logic/use-button-bar.ts` (new), `use-button-bar.test.tsx` (new); `logic/index.ts` exports it.
- `app/ui/src/logic/use-user-commands.ts`, `use-user-commands.test.tsx` — the buttons' drafts.
- `app/ui/src/kit/contract.ts` — `ButtonBarProps`, `FrameProps.buttonBar`, `ThemeKit.ButtonBar`.
- `app/ui/src/app/screen.tsx` — `buttonBar={bar === null ? null : <kit.ButtonBar model={bar} />}`.
- `app/ui/src/themes/modern/button-bar.tsx` (new), `button-bar.test.tsx` (new), `button-bar.css` (new, imported by
  `index.ts`); `frame.tsx` — the slot between the banner and `main`; `icons.tsx` — `copy`, `move`, `trash`,
  `terminal`, `star`, `play` (the 16 px grid; `folder` and `gear` exist), `iconForSymbol`; `index.ts` — `ButtonBar`;
  the commands editor (04/05's file) — the buttons' part.
- `app/ui/src/test/plain-kit/index.tsx` — `ButtonBar` (a `toolbar` of plain buttons), the frame's slot, the buttons'
  part of `CommandsEditor`.
- `app/ui/src/app/kit-swap.test.tsx` — the bar's roles and labels compared.
- `app/ui/src/locales/en.json` — the keys below.
- `app/ui/e2e/fixtures/buttons.ts` (new), `app/ui/e2e/button-bar.spec.ts` (new).
- `app/ui/e2e/screens.spec.ts` — two screens;
  `app/ui/e2e/screenshots/screens.spec.ts/modern/{button-bar,button-bar-arranging}-{chromium,webkit}.png` (new, looked
  at before the commit).

## Produces

```ts
// app/ui/src/logic/models.ts
export type ButtonModel = {
  readonly id: number;
  /** The user's label, or the command's title when the label is empty. */
  readonly label: string;
  /** The command's title: the tooltip. */
  readonly title: string;
  readonly symbol: ButtonSymbol | null;
  readonly enabled: boolean;
  /** Runs the command through `runCommand`; does nothing when not enabled or while arranging. */
  readonly run: () => void;
};
export type ButtonBarModel = {
  readonly buttons: readonly ButtonModel[];
  readonly arranging: boolean;
  readonly startArranging: () => void;
  readonly stopArranging: () => void;
  /** `editUserCommands({ kind: 'move-button', id, to })`; a refusal goes to the frame's notice (`useSend`). */
  readonly move: (id: number, to: number) => void;
  readonly label: string; // ui.kit.buttons
  readonly arrangeLabel: string; // ui.buttons.edit
  readonly doneLabel: string; // ui.buttons.done
  readonly arrangeHint: string; // ui.buttons.arrange-hint
};
/** One button in the commands' section; `problems` by field id (`runs`) from an `invalid-fields` refusal. */
export type ButtonDraftModel = {
  readonly id: number | null;
  readonly label: string;
  readonly symbol: ButtonSymbol | null;
  readonly runs: string; // the key of the chosen line of `runnable`: JSON of its KeyCommand
  readonly runnable: readonly { readonly key: string; readonly title: string }[];
  readonly symbols: readonly { readonly symbol: ButtonSymbol; readonly label: string }[];
  readonly problems: Readonly<Record<string, string>>;
  readonly setLabel: (label: string) => void;
  readonly setSymbol: (symbol: ButtonSymbol | null) => void;
  readonly setRuns: (key: string) => void;
  readonly save: () => void; // edit save-button
  readonly remove: () => void; // edit remove-button (nothing for a new one)
  readonly up: () => void; // move-button to index - 1
  readonly down: () => void; // move-button to index + 1
};

// app/ui/src/logic/use-button-bar.ts
/** The bar of `snapshot.buttons`, `null` while it is hidden or before the snapshot. */
export const useButtonBar = (runCommand: (command: KeyCommand) => void): ButtonBarModel | null;

// app/ui/src/kit/contract.ts
export type ButtonBarProps = { readonly model: ButtonBarModel };
export type FrameProps = { /* … */ readonly buttonBar: ReactNode; /* above the panels; null when hidden */ };
export type ThemeKit = { /* … */ readonly ButtonBar: ComponentType<ButtonBarProps> };
```

The modern `ButtonBar`: a `role="toolbar"` labelled `ui.kit.buttons`, one `<button>` per model (the symbol's icon,
then the label; `title` the command's title; `aria-disabled` when not enabled, so a greyed button keeps its focus and
does nothing), ← → move the focus along the bar (the toolbar pattern), then the "Arrange the buttons" button. While
arranging: each button is `draggable` (a drop on another button's place sends `move(id, index)`), ⇧← and ⇧→ on a
focused button send `move(id, index ∓ 1)` (handled and `preventDefault`: they never reach the keymap), a click runs
nothing, the hint is shown, "Done" and Escape end it. The arranging mode ends by itself when the bar is hidden.

The buttons' part of the commands' section: the list of `ButtonDraftModel` (label field, icon select with "none",
runs select of `runnable`, Save, Remove, Move up, Move down), then "New button" adding an empty draft (`id: null`,
`runs` the first line of `runnable`).

UI dictionary keys (`app/ui/src/locales/en.json`): `ui.kit.buttons` Buttons, `ui.buttons.new` New button,
`ui.buttons.label` Label, `ui.buttons.symbol` Icon, `ui.buttons.symbol.none` None, `ui.buttons.symbol.folder` Folder,
`ui.buttons.symbol.copy` Copy, `ui.buttons.symbol.move` Move, `ui.buttons.symbol.trash` Trash,
`ui.buttons.symbol.terminal` Terminal, `ui.buttons.symbol.star` Star, `ui.buttons.symbol.gear` Gear,
`ui.buttons.symbol.play` Play, `ui.buttons.runs` Runs, `ui.buttons.edit` Arrange the buttons, `ui.buttons.done` Done,
`ui.buttons.arrange-hint` Drag a button, or move it with ⇧← and ⇧→.; Save, Remove, Move up and Move down reuse
`ui.commands.save`, `.remove`, `.up`, `.down`.

## Tests

- `app/ui/src/logic/use-button-bar.test.tsx`, negative: `is null while the bar is hidden`, `a greyed button runs
  nothing`, `a click while arranging runs nothing`, `a refused move leaves the order and shows the core's text`;
  positive: `a button without a label shows its command's title`, `run hands the button's command to runCommand`,
  `move sends move-button with the id and the place`, `hiding the bar ends the arranging`.
- `app/ui/src/logic/use-user-commands.test.tsx`, negative: `a refused button save shows the problem under Runs`,
  `Remove on a new button sends nothing`; positive: `New button adds a draft running the first runnable line`,
  `Save sends save-button with id null for a new button`, `Move up sends move-button to the place before`.
- `app/ui/src/themes/modern/button-bar.test.tsx`, negative: `a greyed button is aria-disabled and a click does
  nothing`, `Shift+ArrowRight outside the arranging mode moves nothing`; positive: `draws a toolbar labelled
  Buttons`, `ArrowRight moves the focus to the next button`, `Shift+ArrowRight while arranging moves the button`,
  `Escape ends the arranging`.
- `app/ui/src/app/kit-swap.test.tsx`: the plain kit draws the same toolbar and labels.
- `app/ui/e2e/button-bar.spec.ts` (`fixtures/buttons.ts`: a bar of New folder, a user command "Open in editor" and an
  Entry action greyed on the parent row; `buttonsShown`, the `buttons-changed` event), `describe('negative cases')`:
  `with the bar hidden no toolbar is drawn`, `a greyed button sends nothing`, `a button pressed while a question is
  shown sends nothing`; `describe('positive cases')`: `View › Show the button bar shows the bar` (the item's id read
  from the `set_menu` call by its title, `menu-activated` pushed, `update_setting` sent with `{ key:
  'commands.button-bar', value: true }`, the mocked answer pushes `buttons-changed` shown, the toolbar appears), `a
  click runs its command` (`run_action` `file-operations.make-folder` on `left`), `Enter on a focused button runs
  it`, `a user command's button runs it` (`run_user_command`), `arranging moves a button with ⇧→ and Done ends it`
  (`edit_user_commands` with `{ kind: 'move-button', id: 1, to: 1 }`).
- `app/ui/e2e/screens.spec.ts`: `the button bar looks the same`, `the button bar while arranging looks the same`.

## Checks

- `npx vitest run src/logic src/themes/modern src/app src/kit` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`,
  `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the two new screenshots only (look at both images of each), then
  `npm run test:e2e:ui` (every other screenshot unchanged: the bar is hidden in them)

## Docs

`docs/architecture/README.md`, "UI": the kit's `ButtonBar` and the frame's `buttonBar` slot (above the panels, `null`
when hidden); a button runs through the keymap's own path.

## Commit

`feat(ui): the button bar and its arranging`

## Pre-flight

- With the bar shown there are two `role="toolbar"` elements: every spec that shows the bar names the one it means
  (`getByRole('toolbar', { name: 'Buttons' })`, the action bar by its own label); the sandboxes' replay keeps the bar
  hidden, so its unnamed lookup stays strict.
- The buttons run through 02/03's `runCommand` from the screen's one `useKeymap`; nothing here calls `invoke`.
