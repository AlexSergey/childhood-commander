# 009/05/02 — End to end

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** e2e, ui, docs

The flows the earlier steps did not cover, end to end. In Rust, the core on the real local source over fixture trees:
a folder's size with a hard link (counted each time it is listed), a link to a folder (never followed) and a folder
that cannot be read (partial), and the breakdown of a tree, largest first, in and back. In the UI, with the mocked
core and the keyboard only: ⌘A outside a field and inside one (ruling C2), the keypad's `*`, ⇧↓, Restore and the
status line's size; the last two screenshots, a counting size cell and the Panels settings section. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("End to end"); decisions 7, 11, 12; the plan's agent's call 4
([`readme.md`](./readme.md)).

## Consumes

01/04: the keys (⌘A → `{ kind: 'all' }`, `*` → `{ kind: 'invert' }`, ⇧↓ → `{ kind: 'sweep', to: { kind: 'next' } }`,
⌃⌘R → `{ kind: 'restore' }`), `KEYMAP` of `app/ui/e2e/fixtures/browse.ts`. 01/05: `Ports.recent`, the mask dialog's
fixture `questions.selectByMask`. 02/01: `SizeView` (`counting`, `counted`), `ui.size.counting`, `ui.size.at-least`.
02/02: `Engine::size_folders`, `SizeScope`, `core.panel.summary.sized`, `.at-least`. 02/04: `app/ui/e2e/selection.spec.ts`
(created there with Space through a folder and Escape). 03/03: `Ports.content` in the e2e support. 04/01:
`Engine::breakdown`, `BreakdownRequest`, `BreakdownView`, `Event::BreakdownChanged`. The e2e support as built:
`support::engine`, `settle`, `wait_for`, `GUARD` (`crates/e2e/tests/support/mod.rs`), `FixtureTree`, `Node`; the
mode guard of `crates/e2e/tests/browse.rs` (`Mode`, put back on drop). The UI's e2e helpers: `openBrowse`,
`pushEvent`, `commandNames`, `argsOf`, `rowsOf`, `regionOf`, `openAsking` (`app/ui/e2e/open-browse.ts`,
`fixtures/questions.ts`), `screens.spec.ts`'s `openSettings` and `settled`.

## Files

- `crates/e2e/tests/selection.rs` (new) — the Rust tests below, each on its own `FixtureTree`.
- `app/ui/e2e/selection.spec.ts` — the UI tests below, after 02/04's and 03/02's.
- `app/ui/e2e/fixtures/screens.ts` — `countingSizes()` (a snapshot: the left panel with `Documents` `counting`,
  `Photos` `counted` partial 2 048 000 bytes and selected, the status `core.panel.summary.at-least`);
  `app/ui/e2e/fixtures/keys.ts` — `panelsSettings()` (the settings view with the Panels section: the two toggles of
  01/01, on).
- `app/ui/e2e/screens.spec.ts` — `a counting size cell looks the same` (`main-window-counting.png`) and `the Panels
  settings section looks the same` (`settings-panels.png`);
  `app/ui/e2e/screenshots/screens.spec.ts/modern/main-window-counting-{chromium,webkit}.png` and
  `settings-panels-{chromium,webkit}.png` (new, all four looked at before the commit).
- `docs/testing.md` — below.

## Produces

The Rust tests' trees (under the fixture's `home/`, both panels there; links and modes made with `std::os::unix::fs`
and `fs::set_permissions` after the tree is built, a mode put back on drop):

- `hard/` holding `a.bin` (1000 bytes) and `b.bin` a hard link to it (`fs::hard_link`): sized → `Counted { bytes:
  2000, partial: false }` (decision 11: no file identity, each listing counts).
- `box/` holding the link `to-big` → `../big`, and `big/` holding `huge.bin` (1048576 bytes): `box` sized →
  `Counted { bytes: <the link's own lstat size>, partial: false }`, never the 1 MiB.
- `box/` holding `a.txt` (10 bytes) and `locked/` (mode `0o000`): `box` sized → `Counted { bytes: 10, partial: true }`;
  skipped with its line where root reads a folder of mode 000 (as `browse.rs` does).
- `top/` holding `big/` (`x.bin` 3000 bytes), `mid/` (`y.bin` 2000 bytes) and `small.txt` (1000 bytes): the breakdown
  of `top` lists `big`, `mid`, `small.txt` with the shares 500, 333 and 167 per mille (rounded, 04/01) and the total
  `Counted { bytes: 6000, partial: false }`; `Into` the line of `big` shows `segments == ["top", "big"]` and its one
  line `x.bin`; `Back` shows `["top"]` again with the same three lines; `Close` publishes `BreakdownChanged {
  breakdown: None }`.

A sizing is awaited as the runner's `End::Settled` is: the `PanelChanged` of the panel `Ready` with no `counting` row;
a breakdown by its `BreakdownChanged` whose `total` is `Counted`.

## Tests

- `crates/e2e/tests/selection.rs`, `mod negative`: `a_link_to_a_folder_is_counted_as_itself_and_never_followed`,
  `a_folder_that_cannot_be_read_makes_the_size_partial`; `mod positive`: `a_hard_link_is_counted_each_time_it_is_listed`,
  `the_breakdown_lists_the_largest_first_and_goes_in_and_back`, `every_folder_sized_at_once_reaches_the_snapshot`
  (`size_folders(Left, All)` on `hard/` and `top/` → both `Counted` in the snapshot, the parent row `Unknown`).
- `app/ui/e2e/selection.spec.ts` (the left panel at home, the cursor on `notes.txt`), `describe('negative cases')`:
  `Meta+A in the mask field selects its text and sends no select` (`+` opens the mask dialog; `Meta+A` in the field →
  the field's whole text selected, no `select` sent), `Space on the parent row sends toggle-by-key and selects nothing`
  (the mock answers the panel with nothing selected: no row `[data-selected]`). `describe('positive cases')`:
  `Meta+A selects every entry with one select` (exactly one `select` with `{ panel: 'left', request: { kind: 'all' } }`;
  the answer marks every row but `..`), `keypad * inverts the selection` (`NumpadMultiply` → `{ kind: 'invert' }`),
  `Shift+ArrowDown selects as the cursor moves` (→ `{ kind: 'sweep', to: { kind: 'next' } }`; the answer's row
  selected and the cursor on the next), `Control+Meta+R restores the selection` (→ `{ kind: 'restore' }`),
  `the status line says the selected size` (a pushed `panel-changed` with `core.panel.summary.sized` → the status line
  `4 items, 2 selected, 1.0 kB`; with `.at-least` → `at least`).
- `app/ui/e2e/screens.spec.ts`: `a counting size cell looks the same`, `the Panels settings section looks the same`.

## Checks

- `cargo nextest run -p commander-e2e --test selection`
- `npx playwright test e2e/selection.spec.ts` (in `app/ui`)
- `npm run test:e2e:update --workspace app/ui` for the two new screenshots only (look at the four images), then
  `npm run test:e2e:ui` (every other screenshot unchanged)
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`, `npm run lint:ts`,
  `npm run lint:code`, `npx knip`

## Docs

`docs/testing.md`, "Kinds of tests" / "Where things live": `crates/e2e/tests/selection.rs` (sizes and the breakdown on
real trees: a hard link counted twice, a link never followed, an unreadable folder partial) and `selection.spec.ts`
(the selection's keys, ⌘A in a field and outside it, the status line's size).

## Commit

`test(e2e): the sizes, the breakdown and the selection's keys end to end`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- `selection.spec.ts` exists since 02/04 and holds 03/02's compare flow: this step extends it (ruling C8); the
  breakdown's flow is `breakdown.spec.ts` (04/02) and is not repeated; the screenshots of the mask dialog, the compare
  and save forms and the breakdown are not retaken.
- The Rust tests make links, a hard link and a mode inside the fixture's temporary folder only, a mode put back on
  drop; no test sleeps (a sizing awaited as `End::Settled`, a breakdown by its settled `BreakdownChanged`).
