# Hacks

Every place where the code takes a shortcut or makes a non-obvious decision, and why. Without this list an agent
"cleans up" exactly the code that must stay as it is. Before removing an `#[expect(...)]`, an `eslint-disable`, a
`deny.toml` skip, an override or an odd ordering, check here.

## Format

```markdown
## <Short name>

- **What:** the shortcut or decision.
- **Where:** file path(s).
- **Why:** the reason.
- **If cleaned up:** what breaks when someone "fixes" it.
```

## The app icon may pass 1 MiB

- **What:** `app/tauri/icons/icon.icns`, the bundle icon, is the one file allowed over the 1 MiB limit of the
  staged-files guard. Today it is a small placeholder.
- **Where:** `SIZE_EXCEPTIONS` in `scripts/check-staged.ts`.
- **Why:** an icon set that holds the 1024 px size macOS uses on Retina displays may grow past 1 MiB when the real
  icon replaces the placeholder.
- **If cleaned up:** removing the exception blocks the commit that brings the real icon, and every later one that
  touches it.

## TypeScript 6, not 7

- **What:** the UI is pinned to TypeScript 6.0.3 while 7.x (the native compiler) is out.
- **Where:** `app/ui/package.json`.
- **Why:** typescript-eslint's type-aware rules (`strictTypeChecked`) run on the TypeScript 6 compiler API.
- **If cleaned up:** upgrading to 7 before typescript-eslint supports it breaks `npm run lint`.

## React lint plugins of the ESLint 10 era

- **What:** `@eslint-react/eslint-plugin` instead of `eslint-plugin-react` + `eslint-plugin-react-hooks`, and
  `eslint-plugin-jsx-a11y-x` instead of `eslint-plugin-jsx-a11y`.
- **Where:** `eslint.config.ts`, `package.json`.
- **Why:** `eslint-plugin-react` 7.37 and `eslint-plugin-jsx-a11y` 6.10 do not support ESLint 10 (their peer ranges stop
  at 9); `@eslint-react`'s preset already holds the rules of hooks, so `react-hooks` only doubled every report.
- **If cleaned up:** going back to the classic plugins needs ESLint 9 or a forced peer install.

## node:test for the repository scripts

- **What:** `scripts/*.test.ts` use `node:test`, not Vitest; ESLint's Vitest rules apply to `app/ui` only and
  `no-floating-promises` is off for the scripts' tests.
- **Where:** `scripts/check-staged.test.ts`, `eslint.config.ts` (`scriptTestOverrides`).
- **Why:** the scripts run on Node's own TypeScript support with no build; `node --test` needs no dependency.
- **If cleaned up:** applying the Vitest rules to them reports every `node:test` import and `describe` call.

## The demo module is linked into release builds

- **What:** the demo module is a dependency of the app in every build, but it is registered in debug builds only
  (`#[cfg(debug_assertions)]` in `registry()`, with a matching `#[cfg_attr(..., expect(unused_mut))]`).
- **Where:** `app/tauri/Cargo.toml`, `app/tauri/src/compose.rs`.
- **Why:** a made-up module must not reach users, and a cargo feature for one development-only module is more than
  it is worth.
- **If cleaned up:** registering it unconditionally ships the demo action in release builds; dropping the dependency
  breaks the debug build and the dictionary test.

## Commands take state and inputs by value

- **What:** `commands.rs` carries `#![expect(clippy::needless_pass_by_value, ...)]`.
- **Where:** `app/tauri/src/commands.rs`.
- **Why:** Tauri's command macro passes `State`, `Channel` and the inputs by value.
- **If cleaned up:** taking references does not compile against the macro.

## Disks that are not heard are told on stderr

- **What:** `tell_disks_unheard` writes one line on stderr when `MacDisks` cannot open its session with the system, or
  when the session ends by itself. It goes through `tell`, the app's one output function, as the two lines on the dry
  run's log do.
- **Where:** `app/tauri/src/compose.rs`.
- **Why:** the workspace has no log crate yet; the volumes stay listed as they were at the start, but none comes or
  goes, and someone should be told.
- **If cleaned up:** removing the line hides that a disk plugged in later never shows up, and that one taken out stays
  listed.

## The divider's grid tracks are whole per mille

- **What:** the frame's columns are `minmax(0, <left>fr)` and `minmax(0, <1000 − left>fr)` in whole per mille, not two
  fractions that add up to one.
- **Where:** `app/ui/src/themes/modern/frame.tsx`.
- **Why:** two fractions may add up to just under 1, and a grid with less than one `fr` in all leaves a sliver of the
  width unused.
- **If cleaned up:** "simplifying" to `<f>fr` and `<1 − f>fr` brings back a gap at the window's right edge.

## The huge folder's row rule is written twice in the UI e2e

- **What:** the rule that builds a row of the 100 000-entry folder from its index is `hugeRow` in
  `e2e/fixtures/huge-folder.ts` and again in the page's mock.
- **Where:** `app/ui/e2e/fixtures/huge-folder.ts`, `app/ui/e2e/core-mock.ts`.
- **Why:** the mock runs inside the page (`addInitScript`) and cannot import a module of the test.
- **If cleaned up:** importing `hugeRow` into the mock breaks the init script; changing one copy alone makes the
  huge-folder spec fail.

## A selected row's accent bar is a pseudo-element

- **What:** the accent bar at the start of a selected entry is drawn by the row's `::before`; the row's own start
  border stays transparent and only keeps the layout.
- **Where:** `app/ui/src/themes/modern/modern.css` (`.mk-entry[data-selected]::before`), named by
  `app/ui/src/themes/modern/window.test.ts`.
- **Why:** WebKit painted stray specks of a coloured start border on a rounded row (plan 008, step 06/02).
- **If cleaned up:** colouring the border again brings the specks back in the app, which runs in WebKit.

## The operation's padding is on the progress, not its row

- **What:** the frame's operation row has no padding; the progress inside it has the notice line's padding.
- **Where:** `app/ui/src/themes/modern/dialogs.css` (`.mk-frame-operation > .mk-progress`).
- **Why:** with no operation running the row is empty and must take no height.
- **If cleaned up:** padding on the row leaves an empty band under the panels whenever nothing runs.

## A pick with no list open names item 0

- **What:** when no picker is open, `Player::pick_call` gives the engine the item 0, which no picker ever holds
  (`no_item`), in place of refusing the pick itself.
- **Where:** `crates/control/src/player.rs`.
- **Why:** the engine then refuses `no-picker` in its own words, so an agent's run and the direct run of a sandbox case
  write the same line. The engine's ids start at 1 (`IdCounter`, `crates/engine/src/ids.rs`).
- **If cleaned up:** a refusal of the player's own makes the two runs differ, and the parity test fails; ids that start
  at 0 would make such a pick name a real item.
