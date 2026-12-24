# 013/01/05 — The viewer on screen

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** ui, docs

The viewer over the two panels: its name, the tabs of its modes, its notes, and the info. The panels stay mounted below,
inert, and get the focus back. The design: [`../00-design.md`](../00-design.md), "The UI", "Behaviour"; decision 2.

**After this step** F3 shows the info of a file, a folder or a link, and Escape goes back.

## Consumes

- 01/03: `ViewerView`, `ViewerBody`, `FactView`, `ViewerMode`, `Snapshot.viewer`, `ipc.viewer`, `core.viewer.mode.*`.
- 01/04: `useViewerKeys`, `Snapshot.viewer_keymap`.
- As built: `FrameProps.settings` and `covered`, `useFocusReturn`, `useSend`, `useI18n().tText`, `ThemeKit`, `mockCore`.

## Files

- `app/ui/src/kit/{contract,index}.ts`; `src/logic/{models,index}.ts`, new `logic/use-viewer.ts`.
- New `src/themes/modern/{viewer,viewer-info}.tsx`, `viewer.css`; `themes/modern/{frame.tsx,index.ts,modern.css}`.
- `src/test/plain-kit/index.tsx`, `src/test/fixtures.ts`, `src/app/screen.tsx`, `src/locales/en.json`.
- Tests beside each; `src/kit/kit-context.test.tsx`, `src/app/screen.test.tsx`.
- `e2e/viewer.spec.ts`, `e2e/fixtures/viewer.ts` (new), `e2e/core-mock.ts`, `e2e/screenshots/`.

## Produces

```ts
// src/logic/models.ts
export type ViewerTabModel = { readonly label: string; readonly mode: ViewerMode; readonly select: () => void; readonly selected: boolean };
export type ViewerFactModel = { readonly label: string; readonly value: string };
export type ViewerBodyModel =
  | { readonly kind: 'failed'; readonly reason: string }
  | { readonly kind: 'info' }
  | { readonly kind: 'opening' };
export type ViewerModel = {
  readonly body: ViewerBodyModel;
  readonly close: () => void;
  readonly facts: readonly ViewerFactModel[];
  readonly name: string;
  readonly notes: readonly string[];
  readonly tabs: readonly ViewerTabModel[];
  /** The number of the file shown: what is kept for one file is dropped when it changes. */
  readonly viewer: number;
};
// src/logic/use-viewer.ts
/** The open viewer in the user's words; `null` while it is closed. */
export const useViewer: () => null | ViewerModel;

// src/kit/contract.ts
export type ViewerProps = { readonly model: ViewerModel };
export type ViewerInfoProps = { readonly facts: readonly ViewerFactModel[] };
// ThemeKit gains Viewer and ViewerInfo; FrameProps gains:
/** The viewer while it is open, drawn in place of the panels and the action bar; `null` while closed. */
readonly viewer: ReactNode;
```

| Key (`app/ui/src/locales/en.json`) | English          |
| ---------------------------------- | ---------------- |
| `ui.viewer.label`                  | Viewer           |
| `ui.viewer.modes`                  | Show as          |
| `ui.viewer.close`                  | Close the viewer |
| `ui.viewer.opening`                | Reading…         |

- **The frame**: `covered` is `settings !== null || viewer !== null`. The slot `mk-frame-viewer` has the place of
  `mk-frame-settings`; with both, the settings are drawn (the viewer is closed before they open, `runWith`). The
  operation's strip, the agent's mark and the question stay visible and live.
- **`kit.Viewer`**: a `section` with `aria-label` "Viewer"; a header with the name (`h2`, cut in the middle, the whole
  in `title`), the tabs (`role="tablist"`, arrows between them, one in the tab order) and a close button; the notes
  (`role="status"`); the body, `tabindex="0"`, `role="document"`, which has the focus when the viewer opens. With one
  mode no tabs are drawn.
- **Failed** shows the reason (`role="alert"`) and the facts under it: they are known whatever the content.
- **`ViewerInfo`** is a `dl`; it scrolls by the arrows, Page Up and Page Down, Home and End, as the browser does it.
- **Opening** draws nothing for a moment and "Reading…" only by CSS delay (200 ms), so a quick file does not flash.
- **The focus** goes back to the panel by `useFocusReturn(open)`; an `Open` over an open viewer moves no focus.
- The mode's label is `core.viewer.mode.<mode>` of the dictionary. No text of a file is put in a `title` or a log.
- Every class is of the theme's tokens; no inline style. The animations follow `prefers-reduced-motion`.

`mockCore` gains `viewer(request)`: it answers `open` with `viewer-changed` of the fixture for the entry, `close` with
`null`, `set-mode` with the mode changed. `fixtures/viewer.ts`: `infoOfFile`, `infoOfFolder`, `failedFile`,
`openingFile`.

## Tests

- `use-viewer.test.tsx`, negative: `is null while nothing is open`, `a refused request shows the core's notice`;
  positive: `words the facts, the notes and the modes`, `a tab asks for its mode`, `close asks the core to close`.
- `themes/modern/viewer.test.tsx`, negative: `draws no tabs for one mode`, `a failed file shows why and its facts`,
  `an opening file has no body`; positive: `the body has the focus when it opens`, `the arrows go through the tabs`,
  `the close button closes`. `viewer-info.test.tsx`: `an empty list of facts draws nothing`,
  `each fact is a term and its value`.
- `app/screen.test.tsx`, negative: `the panels are inert under the viewer`; positive: `the focus returns to the panel`,
  `a question is drawn over the viewer`.
- `kit-context.test.tsx`: the two components are in the plain kit.
- `e2e/viewer.spec.ts`, negative: `a file that is gone says so`, `F8 under the viewer deletes nothing` (the mock has no
  `run_action` call), `Escape in a question over the viewer closes the question alone`; positive:
  `F3 shows the info of the file`, `Escape goes back with the cursor where it was`,
  `F3 on a folder shows what it holds`, `a close by the button`. Screenshots `viewer-info`, `viewer-failed`, light and
  dark.

## Checks

- `npm run test:ui`; `npm run test:e2e:ui`; `npm run lint:ts`; `npm run lint:code`; `npm run knip`
- `npm run check:crate-deps` is not needed: no Rust changes.
  `cargo nextest run -p commander-app --test bindings --locked`

## Docs

- `docs/architecture/README.md`: the kit's `Viewer` and `ViewerInfo`, the frame's slot.

For 09/02's `viewer.md` (a real window): F3 on a MacBook's keyboard with the media keys on and off; `⌘Y` opens and
closes and the native bar does not run it twice; `⌘⌫` and `F8` under the viewer do nothing; `⌘Q` quits; VoiceOver reads
the facts.

## Pre-flight

- `FrameProps.viewer` is a slot of its own beside `settings`, as the settings may open while the viewer closes.
- `ViewerModel` gains `quick` with 08/01 part B; nothing here says it yet.
- Texts of a file are drawn as text; no `title`, log or live region repeats them, but the name.

## Commit

`feat(ui): the viewer over the panels, with the info`
