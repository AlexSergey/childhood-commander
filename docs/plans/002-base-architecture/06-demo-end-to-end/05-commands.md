# 002/06/05 — The commands

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** app

The rest of the engine's commands as thin Tauri commands, each one line into the engine, listed in the three places
Tauri needs and matched with the UI's `COMMANDS` by a test. The design: [`../00-design.md`](../00-design.md), "Events
and commands"; agent's call 6 of this plan.

## Consumes

Step 04: the composition root, the managed `Engine`; plan 05/01: `app/ui/src/ipc/index.ts`'s `COMMANDS`; plan 01:
`PanelId`, `ZoneId`, `EntryId`, `CursorMove`, `ActionId`, `ViewId`, `OperationId`, `SettingsView`, `SettingUpdate`,
`Refusal`.

## Files

- `app/tauri/src/commands.rs` — `get_settings`, `update_setting(update)`, `open_zone(panel, zone)`,
  `open_entry(panel, entry)`, `move_cursor(panel, to)`, `toggle_select(panel, entry)`, `activate_panel(panel)`,
  `run_action(action, panel)` (the `action` a string, parsed by `ActionId::parse`; a bad one is
  `UnknownAction`), `close_view(view)`, `cancel_operation(operation)`; each `#[tauri::command(async)]`, returning
  `Result<_, Refusal>`.
- `app/tauri/src/lib.rs` — `generate_handler!` with all fourteen commands.
- `app/tauri/build.rs` — `COMMANDS` with all fourteen, in the same order.
- `app/tauri/capabilities/default.json` — `allow-<command>` (kebab-case) for each, nothing else.
- `app/tauri/tests/config.rs` — reads `src/lib.rs`, `build.rs`, the capability and `../ui/src/ipc/index.ts`; also
  compares the core's `commander_core::THEMES` with the names in `../ui/src/kit/theme-name.ts`.

## Produces

The fourteen commands the UI's `COMMANDS` names: `activate_panel`, `app_info`, `cancel_operation`, `close_view`,
`get_dictionary`, `get_settings`, `hello`, `move_cursor`, `open_entry`, `open_zone`, `run_action`, `subscribe`,
`toggle_select`, `update_setting`.

## Tests

- Negative: `a_bad_action_id_is_refused_as_unknown`, `a_stale_entry_is_refused`,
  `update_setting_with_a_wrong_type_is_refused`, `cancelling_with_nothing_running_is_refused`,
  `the_capability_grants_no_core_or_plugin_permission`,
  `every_command_is_in_the_handler_the_manifest_the_capability_and_the_ui` (any difference fails, with the names),
  `the_ui_theme_names_match_the_core_themes`.
- Positive: `run_action_shows_the_demo_view` (debug; through the mocked app: the forwarded events hold `module-shows`),
  `move_cursor_publishes_the_panel`, `update_setting_changes_the_locale` (`en`; `modern` is the only theme).

## Checks

- `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`

## Docs

- [`../../../architecture/README.md`](../../../architecture/README.md), "IPC": the commands (the full rewrite is plan
  07).

## Commit

`feat(app): the panels', actions', views' and settings' commands`

## Notes from the implementation

- Every parameter is one word, so the UI's argument names match the Rust ones without conversion; no test ties them yet
  (deferred until the first two-word parameter).
