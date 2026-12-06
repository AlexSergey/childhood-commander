# 008/03/04 — The search field and the notice

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui

Two new kit components. The search field: an input on the window's surface with the search icon at its start and,
while it holds text, a clear button at its end; its border takes the accent while it holds a query; `Escape` clears a
non-empty field and keeps the focus, an empty one lets the key through; `Enter` asks for the first match. The notice:
an amber-tinted block with an amber hairline, the alert icon in amber, a title and an optional text. The settings
screen (plan 05) draws both; the frame's notice line (plan 04) draws the notice. The kit's icons gain `search`,
`chevron-left` (plan 05's Back) and `alert`. The design: [`../00-design.md`](../00-design.md), "The settings screen"
("Search", "Keys": the search field), "Implementation" ("The UI": `search-field.tsx`, `notice.tsx`, `icons.tsx`),
"How the components use them" (search field, notice); review focus 1, 4 and 7.

## Consumes

Plan 01: `--surface-window`, `--border-control`, `--accent-fill-top`, `--accent-text`, `--focus-ring`,
`--text-primary`, `--text-secondary`, `--text-tertiary`, `--notice-warning-surface`, `--notice-warning-border`,
`--notice-warning-icon`, `--size-search-field`, `--size-control-small`, `--size-icon`, `--space-0-5`, `--space-1`,
`--space-1-5`, `--space-2`, `--space-3`, `--space-4`, `--radius-4`, `--radius-5`, `--type-body-*`,
`--type-callout-*`, `--duration-2`. Step 03/01: `mk-icon-button`.

## Files

- `app/ui/src/themes/modern/search-field.tsx` (new) — `SearchField`.
- `app/ui/src/themes/modern/notice.tsx` (new) — `Notice`.
- `app/ui/src/themes/modern/icons.tsx` — `IconName` + `'alert'`, `'chevron-left'`, `'search'`.
- `app/ui/src/themes/modern/controls.css` — the rules below.
- `app/ui/src/themes/modern/{search-field,notice}.test.tsx` (new), `icons.test.tsx` — tests.

## Produces

```ts
// search-field.tsx — not part of the kit's contract; plan 05's sidebar draws it
export type SearchFieldProps = { readonly clearLabel: string; readonly label: string;
  readonly onChange: (value: string) => void; readonly onEnter: () => void; readonly value: string };
export function SearchField(props: SearchFieldProps): ReactElement;
  // <div class="mk-search" data-filled={value !== '' ? '' : undefined}>
  //   <Icon name="search" /> (class mk-search-icon)
  //   <input type="search" class="mk-search-input" aria-label={label} placeholder={label} value={value}
  //          autoComplete="off" spellCheck={false} />
  //   {value !== '' && <button type="button" class="mk-icon-button mk-search-clear" data-size="small"
  //                            aria-label={clearLabel}><Icon name="close" /></button>}
  // Escape in the input: value '' -> nothing (the key goes on); else preventDefault, stopPropagation, onChange(''),
  //   the focus stays in the input. Enter in the input: preventDefault, onEnter(). The clear button: onChange('')
  //   and the focus back to the input (Enter or Space on it clears, never calls onEnter).

// notice.tsx — the frame's notice line (plan 04) and the settings file's notice (plan 05)
export type NoticeProps = { readonly text: null | string; readonly title: string; readonly tone: 'warning' };
export function Notice(props: NoticeProps): ReactElement;
  // <div class="mk-notice" data-tone="warning" role="status"> <span class="mk-notice-icon"><Icon name="alert" /></span>
  //   <div class="mk-notice-body"><p class="mk-notice-title">{title}</p>
  //   {text !== null && <p class="mk-notice-text">{text}</p>}</div></div>
```

```css
.mk-search            /* position relative; flex; align-items center */
.mk-search-icon       /* position absolute; inset-inline-start --space-2; --text-tertiary; pointer-events none */
.mk-search-input      /* width 100%; height --size-search-field; appearance none; padding-inline
                         calc(--space-2 + --size-icon + --space-1-5) calc(--size-control-small + --space-1);
                         1px --border-control; radius --radius-4; --surface-window; --text-primary; body type;
                         border-color transition --duration-2; ::placeholder --text-tertiary, opacity 1;
                         ::-webkit-search-cancel-button and ::-webkit-search-decoration appearance none;
                         :focus-visible border --accent-text and --focus-ring */
.mk-search[data-filled] .mk-search-input   /* border --accent-fill-top */
.mk-search-clear      /* position absolute; inset-inline-end --space-0-5 */
.mk-notice            /* flex; align-items flex-start; gap --space-3; padding --space-3 --space-4;
                         1px --notice-warning-border; radius --radius-5; background-color --notice-warning-surface;
                         --text-primary */
.mk-notice-icon       /* flex none; --notice-warning-icon */
.mk-notice-body       /* grid; gap --space-0-5; min-width 0 */
.mk-notice-title      /* margin 0; callout type */
.mk-notice-text       /* margin 0; body type; --text-secondary */
```

## Tests

`search-field.test.tsx`:

- Negative: `the clear button is not shown for an empty query`, `Enter on the clear button clears and opens nothing`
  (`onChange('')`, `onEnter` not called), `Escape in an empty field goes through` (a `keydown` listener on
  `window`, as plan 05's screen listens, sees it; `onChange` not called), `the field is not marked filled while empty`.
- Positive: `typing calls onChange`, `Enter calls onEnter`, `Escape in a non-empty field clears it and stops there`
  (`onChange('')`, the `window` listener does not see it (a native listener on an element inside React's root would run
  before React's handler and prove nothing), the input keeps the focus), `the clear button is named by clearLabel and
  gives the focus back to the input`, `a field with a query is marked filled` (`data-filled`).

`notice.test.tsx`:

- Negative: `a notice without a text draws its title only`.
- Positive: `a notice has its title, text and icon` (`role="status"`, the title and the text, one hidden `svg`).

`icons.test.tsx`: `names` gains `alert`, `chevron-left` and `search`.

## Checks

- `npx vitest run src/themes` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip` (both components are
  reached by their tests until plans 04 and 05 draw them: knip reads test files as entries, agent's call 8 of [the
  plan](./readme.md))
- `npm run test:e2e:ui` (no screenshot changes)

## Docs

None (plan 06 describes the kit).

## Commit

`feat(ui): the search field and the warning notice of the modern kit`
