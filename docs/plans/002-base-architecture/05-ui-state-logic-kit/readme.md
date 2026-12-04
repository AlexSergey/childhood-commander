# 002/05 — The UI: state, logic and kit

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui

The UI built for hard theming: `ipc/` types every command, `state/` is the client's view of the core, `logic/` holds
the theme-free hooks, `kit/` is the contract every theme provides, `themes/modern/` the first kit, `app/` composes the
screen through the chosen kit and swaps it at runtime; a test-only plain kit proves the swap. The design:
[`../00-design.md`](../00-design.md), "Themes: the kit"; decisions 1–3; agent's calls 2, 3 and 5 of the design.

Depends on plans 01 (the bindings) and 04 (`t()`). The Rust commands the UI calls are built in plan 06; until then
every test runs on the mocked core.

## Steps

| #   | Step                                                       | Status      | Consumes     |
| --- | ---------------------------------------------------------- | ----------- | ------------ |
| 01  | [The IPC module](./01-ipc-module.md)                       | ✔️ done | 01/09        |
| 02  | [The state: the client's view of the core](./02-state.md)  | ✔️ done | 05/01        |
| 03  | [The logic: theme-free hooks](./03-logic-hooks.md)         | ✔️ done | 05/02, 04/03 |
| 04  | [The kit contract](./04-kit-contract.md)                   | ✔️ done | 05/03        |
| 05  | [The modern kit](./05-modern-kit.md)                       | ✔️ done | 05/04        |
| 06  | [The composition and theme switching](./06-composition.md) | ✔️ done | 05/02–05/05  |
| 07  | [The test kit and the swap proof](./07-test-kit.md)        | ✔️ done | 05/06        |

## Agent's calls (to check)

1. **A store of our own on `useSyncExternalStore`**, with a pure `reduce(state, action)`; no state library (agent's
   call 5 of the design).
2. **Kits get resolved strings**: the `logic/` hooks turn every core `Text` into a string with `useI18n`, so a kit
   never sees a key or a dictionary — except its own frame labels, which it reads with `t()` from the UI's
   dictionary (`ui.kit.*`).
3. **The kit contract has ten components**: `Frame`, `ZoneTabs`, `Panel`, `EntryRow`, `StatusBar`, `ActionBar`,
   `Dialog`, `ModuleView`, `Confirm`, `Progress`. A kit may place them as it likes but draws every one.
4. **The keymap is matched in `logic/useKeymap`**: a `KeyboardEvent` against the core's `KeyChord`s, the bound
   `KeyCommand` sent as the matching command on the active panel and its cursor. Nothing else about keys is decided in
   the UI.
5. **The `Confirm` view's two buttons close the view** until plan 006 gives questions their answers.
6. **One test kit, in `src/test/plain-kit/`**: test-only, excluded from coverage, never a theme choice. Step 06
   creates it minimal for the runtime swap (`useThemeKit(theme, loaders)` takes the loaders, so a test can add it);
   step 07 completes it (pre-flight ruling F6).
7. **Tokens per theme are plain CSS** (`themes/modern/tokens.css` under `[data-theme='modern']`), checked by a unit
   test that reads the kit's CSS files: no raw colour outside the tokens, every `var(--…)` defined by the kit.
8. **The screen draws a notice**: the state keeps the core's text of the last refused command or failed action
   (`notice`), `useNotice()` resolves it, `FrameProps.notice` carries it, every kit draws it (pre-flight ruling F4).
9. **No key is matched while a module view is open** (pre-flight ruling F5).

## Conclusions

Built 2026-12-04: the UI as a thin client of the core: one typed IPC module, a state kept by the core's events,
theme-free logic hooks, the `ThemeKit` contract, the modern kit and a test kit that proves the swap.

**Built**

- The IPC module and its mock; the state (`reduce`, `connectCore`, `send`); the logic hooks; the kit contract of ten
  components; the modern kit with its tokens; the composition with runtime theme switching and fallback; the plain test
  kit and the kit-swap test.
- Cleanup **30a**: the UI's coverage had fallen under the 90 % floor; new and stricter tests brought it to 99.73 % lines
  and 98 % branches (178 tests), and the swap proof now shows the two kits differ.

**Decided**

- Events before the snapshot are buffered and replayed after it; an older dictionary never overwrites a newer locale's.
  In the final review: a notice set while a command runs survives its reply, and a failed start is shown as an alert
  instead of "Connecting…" forever.
- The safe button of a confirmation is the default; no key is matched while a module view is open; a theme that fails to
  load falls back to modern with a notice.

**Left for later**

- Showing an operation's outcome ([deferred](../../../deferred/operation-outcome-in-ui.md), plan 005); raw sizes in
  `modern.css` and the zone tabs' roving focus (plan 003).
