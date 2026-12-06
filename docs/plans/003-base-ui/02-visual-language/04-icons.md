# 003/02/04 — The icons

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The modern kit's own icons, drawn for this app as inline SVG on a 16 px grid: a folder, a file, a link, the parent
row, the startup disk, a volume, the settings gear and a close mark. They take the text's colour and are hidden from
assistive technology (the row or button around them carries the name). No icon font, no npm package. The existing
rows, zone tabs and dialog use them at once, so no icon waits unused. The design:
[`../00-design.md`](../00-design.md), agent's call 10.

## Consumes

Step 01/01 and 01/03: `EntryKind` with `parent`; plan 002: `ZoneKind`, `EntryRow`, `ZoneTabs`, `Dialog`.

## Files

- `app/ui/src/themes/modern/icons.tsx` (new) — `Icon`, `iconForEntry`, `iconForZone`.
- `app/ui/src/themes/modern/icons.test.tsx` (new).
- `app/ui/src/themes/modern/entry-row.tsx` — the entry's icon before its name.
- `app/ui/src/themes/modern/zone-tabs.tsx` — the zone's icon before its name.
- `app/ui/src/themes/modern/dialog.tsx` — the close button draws the close icon; its accessible name stays
  `ui.kit.close`.
- `app/ui/src/themes/modern/modern.css` — `.mk-icon`: `width` and `height` `var(--size-icon)`, `flex: none`.

## Produces

```ts
export type IconName = 'close' | 'file' | 'folder' | 'gear' | 'link' | 'parent' | 'startup-disk' | 'volume';
export function Icon({ name }: { readonly name: IconName }): ReactElement;
      // <svg class="mk-icon" viewBox="0 0 16 16" aria-hidden="true" focusable="false"> with paths that use
      // `currentColor` (stroke 1.5, round joins) and no other colour, no <title>, no text
export const iconForEntry: (kind: EntryKind) => IconName;   // folder, file, link, parent
export const iconForZone: (kind: ZoneKind) => IconName;     // startup-disk; volume, phone and remote → volume
```

- The gear is used by the settings button (plan 04); it lives in the same file and is drawn by the tests.
- Each icon is a small fixed `ReactElement` in a `Record<IconName, ReactElement>`: no string of SVG markup, no
  `dangerouslySetInnerHTML` (the content security policy and the review both refuse it).

## Tests

`icons.test.tsx`:

- Negative: `an icon is hidden from assistive technology` (every name: `aria-hidden="true"`, `focusable="false"`),
  `an icon carries no colour of its own` (every `fill` and `stroke` attribute is `currentColor` or `none`),
  `an icon has no title and no text`, `the close button is still named Close` (`getByRole('button', { name })`).
- Positive: `draws every icon on a 16 px grid` (one `svg`, `viewBox="0 0 16 16"`, at least one shape),
  `maps every entry kind to an icon`, `maps every zone kind to an icon`, `a row shows its kind's icon before its
  name`, `a zone tab shows its kind's icon`.

## Checks

- `npx vitest run src/themes` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`
- `npm run test:e2e:ui`; the changed screenshots rewritten with `npm run test:e2e:update --workspace app/ui`, each
  one looked at

## Docs

None (plan 05 describes the kit).

## Commit

`feat(ui): the modern kit's own icons`

## Notes from the implementation

- `.mk-entry-name` got `flex: 1` and `.mk-zone` became `inline-flex` with a gap, so the icon sits before the name.
- `icons.test.tsx` disables two testing-library rules for the file: an icon is a hidden svg with no role to query.
- The six screenshots of the smoke and demo specs were rewritten (the icons show in rows and zone tabs).
