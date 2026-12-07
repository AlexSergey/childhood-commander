# 004/03/03 — The banner

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** ui, e2e, docs

Every development build says on screen how it reaches the disk: a one-line strip under the window's title strip,
"Development build · nothing is written outside a sandbox" in a dry run, "Sandbox · <path>" inside a sandbox, nothing
in a release build. The text is chosen in `logic/` from `AppInfo.build` and worded by two `ui.app.banner.*` keys;
each kit only draws the string it is given. The design: [`../00-design.md`](../00-design.md), "Sandbox mode of the
app" (the banner), "Implementation" ("The banner"); agent's call 20 of the design; agent's call 6 of
[the plan](./readme.md).

## Consumes

Step 03/02: `AppInfo.build` (`BuildMode`), the fixtures' `appInfo` with `build: { kind: 'release' }`. Plan 003/008:
`useCore` (`state.appInfo`), `useI18n` (`t`, `TextArg` of kind `path`), `FrameProps` (`app/ui/src/kit/contract.ts`),
the modern `Frame` (`themes/modern/frame.tsx`, `modern.css`: `.mk-frame`'s grid, `.mk-titlebar`), the plain kit
(`src/test/plain-kit/index.tsx`), `Screen` (`src/app/screen.tsx`), the tokens `--notice-warning-surface`,
`--notice-warning-border`, `--text-primary`, `--space-*` and the caption type scale (`--type-caption-*`), the e2e
`openBrowse` (`e2e/open-browse.ts`) and `screens.spec.ts`.

## Files

- `app/ui/src/logic/use-build-banner.ts` (new), `use-build-banner.test.tsx` (new); `logic/index.ts` exports
  `useBuildBanner`.
- `app/ui/src/locales/en.json` — `ui.app.banner.dry-run`, `ui.app.banner.sandbox`.
- `app/ui/src/kit/contract.ts` — `FrameProps.banner`.
- `app/ui/src/themes/modern/frame.tsx` — the banner under the title strip.
- `app/ui/src/themes/modern/modern.css` — `.mk-frame`'s grid gains the row `banner`; `.mk-build-banner`.
- `app/ui/src/test/plain-kit/index.tsx` — the banner first in its frame.
- `app/ui/src/app/screen.tsx` — `banner={useBuildBanner()}`.
- `app/ui/src/themes/modern/modern.test.tsx` — every `<Frame` gains `banner={null}`; the tests below.
- `app/ui/src/app/kit-swap.test.tsx`, `app/ui/src/app/screen.test.tsx` — the tests below.
- `app/ui/e2e/screens.spec.ts` — two screenshots;
  `app/ui/e2e/screenshots/screens.spec.ts/modern/banner-dry-run-{webkit,chromium}.png` and
  `banner-sandbox-{webkit,chromium}.png` (new), every image looked at.

## Produces

```ts
// logic/use-build-banner.ts
/**
 * The development build's banner: `ui.app.banner.dry-run` in a dry run, `ui.app.banner.sandbox` with the sandbox's
 * path in a sandbox; null in a release build and until the app's info is known.
 */
export function useBuildBanner(): null | string;
// sandbox: t('ui.app.banner.sandbox', { path: { kind: 'path', value: build.path } })

// kit/contract.ts, FrameProps
/** The development build's banner, drawn by every kit under the window's strip; null in a release build. */
readonly banner: null | string;
```

| Key                     | English                                                  |
| ----------------------- | -------------------------------------------------------- |
| `ui.app.banner.dry-run` | Development build · nothing is written outside a sandbox |
| `ui.app.banner.sandbox` | Sandbox · {path}                                         |

- **The modern kit**: `.mk-frame`'s `grid-template-areas` become
  `'titlebar' 'banner' 'panels' 'notice' 'operation' 'actions'` and its rows
  `var(--size-titlebar) auto 1fr auto auto auto`; with `banner` null nothing is drawn and the row is empty, so every
  existing screenshot stays as it is. With a banner:
  `<p className="mk-build-banner" role="note" title={banner}>{banner}</p>` right after the `<header>`, outside the drag
  region; one line (`white-space: nowrap`, `overflow: hidden`, `text-overflow: ellipsis`), the whole width, the caption
  type scale, `background: var(--notice-warning-surface)`, `color: var(--text-primary)`, a
  `1px solid var(--notice-warning-border)` bottom border, padding from `--space-*`. No new colour and no length but
  `1px`.
- **The plain kit**: `{banner === null ? null : <p role="note">{banner}</p>}` first inside its frame.

## Tests

- `logic/use-build-banner.test.tsx`:
  - Negative: `no banner before the app's info`, `no banner in a release build`.
  - Positive: `a dry run says nothing is written outside a sandbox` ("Development build · nothing is written outside a
    sandbox"), `a sandbox names its path` (`/Users/me/repo/sandbox/demo`: "Sandbox · /Users/me/repo/sandbox/demo").
- `themes/modern/modern.test.tsx` (the frame):
  - Negative: `no banner is drawn for null` (no `role="note"`).
  - Positive: `the banner is a note under the title strip with the whole path in its title` (the note is the header's
    next sibling, its `title` the whole text, it holds no `data-tauri-drag-region`;
    `nothing outside the title strip is a drag region` still holds with a banner).
- `app/kit-swap.test.tsx`, in each kit's `positive cases`: `draws the banner of a sandbox` (the store's `appInfo` with
  `build: { kind: 'sandbox', path: '/s' }`: a `note` "Sandbox · /s").
- `app/screen.test.tsx`, positive: `the screen passes the build's banner to the frame` (a dry-run `appInfo`: the
  note's text); negative: `draws no banner in a release build`.
- `e2e/screens.spec.ts`, positive: `the dry run's banner looks the same`
  (`openBrowse(page, { appInfo: { ...appInfo, build: { kind: 'dry-run' } } })`, `banner-dry-run.png`),
  `a sandbox's banner looks the same`
  (`build: { kind: 'sandbox', path: '/Users/me/Projects/childhood-commander/sandbox/demo' }`, `banner-sandbox.png`);
  each waits for the note to be visible, never a fixed delay. Every other screenshot unchanged.

## Checks

- `npx vitest run src/logic/use-build-banner.test.tsx src/themes/modern/modern.test.tsx src/app` (in `app/ui`), then
  `npx vitest run src`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npx playwright test e2e/screens.spec.ts --update-snapshots=all` (in `app/ui`), the four new images looked at in
  both engines and `git status` showing no other changed image; then `npm run test:e2e:ui`
- The CSS guard and the contrast test of `src/test/` pass (`npx vitest run src/test src/themes`)

## Docs

`docs/architecture/README.md`: "Development builds and sandboxes" (owned by 03/01) — the banner, worded in `logic/`
from `AppInfo.build`; "UI" — `FrameProps.banner`, drawn by every kit.

## Commit

`feat(ui): a development build's banner says how it reaches the disk`
