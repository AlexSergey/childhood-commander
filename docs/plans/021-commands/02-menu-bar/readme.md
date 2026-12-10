# 021/02 — The menu bar

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, modules, e2e, app,
ui, docs

The commands get places in the macOS menu bar. The core lays the bar out from the described commands (the core's and
the modules' actions with their `MenuPlace`), the merged keymap (each item shows its first chord) and what the active
panel allows now (`Availability`); the engine sends it in the snapshot and again whenever what can run changes; the UI
words it and hands it to the shell, which builds the native bar with Tauri's menu API and sends a chosen item back as
`MenuActivated`, run through the keymap's own path. F9 pops the whole bar up as one menu at the active panel; F10 asks
whether to quit. The design: [`../00-design.md`](../00-design.md), "Design", "The menu bar"; "Implementation", "The
core: menus and the palette", "The engine" ("Availability"), "The modules" (the places), "The shell", "End to end";
decisions 5, 10, 11; agent's calls 5, 6, 7, 17.

**Depends on:** [01 — the hotkeys module](../01-hotkeys/readme.md): `KeyCommand` with every kind, `core_commands`,
`Described`, the merged keymap in `State.keys`, `KeymapChanged`, the classic preset's F9 and F10.

## Steps

| #   | Step                                                        | Status      | Consumes            |
| --- | ----------------------------------------------------------- | ----------- | ------------------- |
| 01  | [Places and the bar's data](./01-places-and-the-bars-data.md) | ✅ approved | 01/02, 01/03        |
| 02  | [The engine's bar](./02-the-engines-bar.md)                 | ✅ approved | 02/01, 01/03, 01/04 |
| 03  | [The native bar](./03-the-native-bar.md)                    | ✅ approved | 02/02               |
| 04  | [Popups and F9](./04-popups-and-f9.md)                      | ✅ approved | 02/03               |
| 05  | [Quit](./05-quit.md)                                        | ✅ approved | 02/03, 01/04        |

01 is pure (the places and the layout, no IPC change); 02 puts the bar in the snapshot and its events (an IPC
change, the goldens of the bar); 03 draws it natively and brings an activation back (two IPC changes: `set_menu`, the
`menu-activated` event); 04 adds the popup and F9; 05 the asked quit and F10.

## Agent's calls (to check)

Taken while splitting the design into steps (each also in `NO_COMMIT/021-plan-notes/gaps-01-02.md`):

1. **Availability is checked where the events are sent**: `Inner::send_events` compares the active panel's
   availability with the last one sent before it takes the outbox, so every command that changes the cursor, the
   selection, the listing or the active panel is covered without a call in each.
2. **The sandbox runner does not record `MenuChanged`**: the bar is checked by `tests/menu.rs`; the cases keep
   recording what the panels and the disk do.
3. **The native shapes** (`NativeItem`, `NativeMenu`, `NativeMenuBar`) are born with their first use in 03, not in 01.
4. **Only a chord holding ⌘, or a function key F1–F20, gets an accelerator**: any other chord on any other key types,
   moves or edits in a field (controller's ruling in 02/03; ⌃ without ⌘ removed at the final review, since ⌃A, ⌃E,
   ⌃K are macOS's text-editing keys).
5. **The context menus' golden checks** of `tests/menu.rs` come with plan 03, which builds `Engine::context_menu`;
   this plan checks the pure `context_menu` in the core.
6. **`checked` of "Show the button bar" is `Some(false)`** until 05/01 reads the setting plan 04 brings.
7. **The quit question's letter** has its own dictionary key, `core.answer.quit.key` (Q), as every answer letter.

## Conclusions

Built in five steps. The core describes the places and the bar (`menu_bar`); the engine puts it in the snapshot and
sends `MenuChanged`; the shell builds it natively (`set_menu`) and sends a choice back as `menu-activated`; popups and
F9 use the same planning; F10 asks to quit through the engine's own question.

Decided during the build: a native key equivalent only for a chord holding ⌘, or F1–F20 with any modifiers (the final
review removed ⌃ without ⌘); menu and popup ids carry the command's JSON, never a position; ⌘Q stays the system's Quit
and asks nothing. Caught by the reviews: `set_menu` calls arriving out of order (now one at a time, the newest
waiting) and positional menu ids. Hand checks pending: 02/03 the accelerators (no double run, no key taken from a
field), 02/04 the F9 popup, 02/05 F10 asks, ⌘Q and the close button quit.
