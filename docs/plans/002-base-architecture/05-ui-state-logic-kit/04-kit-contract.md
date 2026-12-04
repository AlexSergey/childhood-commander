# 002/05/04 — The kit contract

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

`src/kit/`: the TypeScript types of every component a theme must provide, each with props that say what, never how;
`useKit()` to reach the mounted kit. A kit that misses or mistypes a component does not compile. The design:
[`../00-design.md`](../00-design.md), "Themes: the kit"; decision 3.

## Consumes

Step 03: the models (`PanelModel`, `EntryModel`, `ZoneTabModel`, `ActionModel`, `ModuleViewModel`, `ViewBodyModel`,
`OperationModel`).

## Files

- `app/ui/src/kit/contract.ts` — `ThemeKit` and every prop type.
- `app/ui/src/kit/kit-context.tsx` — `KitProvider`, `useKit`.
- `app/ui/src/kit/theme-name.ts` — `ThemeName` (`'modern'`, the shipped themes; it mirrors the core's `THEMES`, and
  step 06/05's `app/tauri/tests/config.rs` compares the two).
- `app/ui/src/kit/index.ts` — the folder's exports (types only, and the provider).
- `app/ui/src/kit/kit-context.test.tsx`.

## Produces

```ts
export type FrameProps = {                 // the kit lays out the screen; every slot is drawn
  readonly title: string;                // the app's name and version
  readonly left: ReactNode; readonly right: ReactNode; readonly actionBar: ReactNode;
  readonly operation: ReactNode; readonly views: ReactNode;
  readonly notice: string | null;        // the core's text of a refused command or a failed action, drawn by every kit
};
export type ZoneTabsProps = { readonly tabs: readonly ZoneTabModel[]; readonly freeSpace: string | null };
export type PanelProps = { readonly panel: PanelModel; readonly zoneTabs: ReactNode };
export type EntryRowProps = { readonly entry: EntryModel; readonly panelActive: boolean;
                              readonly onPoint: () => void; readonly onOpen: () => void };
export type StatusBarProps = { readonly text: string };
export type ActionBarProps = { readonly actions: readonly ActionModel[] };
export type DialogProps = { readonly title: string; readonly onClose: () => void; readonly children: ReactNode };
export type ModuleViewProps = { readonly view: ModuleViewModel };
export type ConfirmProps = { readonly question: string; readonly items: readonly string[]; readonly confirm: string;
                             readonly tone: Tone; readonly onConfirm: () => void; readonly onCancel: () => void };
export type ProgressProps = { readonly label: string; readonly done: number; readonly total: number | null;
                              readonly onCancel: (() => void) | null };

export type ThemeKit = {
  readonly name: ThemeName;
  readonly ActionBar: ComponentType<ActionBarProps>;
  readonly Confirm: ComponentType<ConfirmProps>;
  readonly Dialog: ComponentType<DialogProps>;
  readonly EntryRow: ComponentType<EntryRowProps>;
  readonly Frame: ComponentType<FrameProps>;
  readonly ModuleView: ComponentType<ModuleViewProps>;
  readonly Panel: ComponentType<PanelProps>;
  readonly Progress: ComponentType<ProgressProps>;
  readonly StatusBar: ComponentType<StatusBarProps>;
  readonly ZoneTabs: ComponentType<ZoneTabsProps>;
};

export const KitProvider: (props: { readonly kit: ThemeKit; readonly children: ReactNode }) => ReactElement;
export const useKit: () => ThemeKit;                     // throws outside a provider
```

A kit's `Panel` draws its rows with its own `EntryRow`, its `ModuleView` draws a `confirm` body with its own `Confirm`
and a `progress` body with its own `Progress`: a kit is complete in itself.

## Tests

- Negative: `useKit throws outside a KitProvider`.
- Positive: `useKit gives the provided kit`.
- The type check is the test of completeness: the test's fixture kit is a small inline object written
  `satisfies ThemeKit` (the plain test kit comes in step 05/06), and removing one of its components fails
  `npm run lint:ts` (tried once by hand, written in the step's notes).

## Checks

- `npx vitest run src/kit` (in `app/ui`)
- `npm run lint:ts`, `npm run lint:code`

## Docs

None (plan 07 documents the kit in the architecture).

## Commit

`feat(ui): the theme kit contract`

## Notes from the implementation

- Proven by hand: a kit without `ZoneTabs` fails `tsc`. The props are in alphabetical order (a lint rule), not the
  step's order.
