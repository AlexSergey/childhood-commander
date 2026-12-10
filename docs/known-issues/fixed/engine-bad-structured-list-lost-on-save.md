# A stored list that fails its check is lost on any other settings write

**Status:** fixed ([plan 021, final review](../../plans/021-commands/00-design.md)) · **Updated:** 2026-12-10

## Symptom

When a structured setting in `settings.json` fails its shape check (the user's key changes `hotkeys.changes`, the user
commands `commands.list`, the buttons `commands.buttons` or the trusted definitions `commands.trusted`, damaged by a
hand edit or an older build), the app uses its default (an empty list) and says so as the setting's problem. The next
write of any other setting (a theme, the divider, a confirmation) saves the file with the empty list in its place: the
damaged value, which the user might have fixed by hand, is gone.

## Cause

A settings write saves the whole file from the resolved values (`SettingsState::stored_with` in
`crates/engine/src/settings.rs`, through `ResolvedSettings::to_stored`), and a value that fails its check resolves to
its default. Only unknown keys are kept as they were; a known key's damaged value is not.

## What was tried

- Plan 021's review of step 04/01 (ruling R-a): an edit of the list itself never overwrites it. `edit_keymap`,
  `edit_user_commands` and the key changes dropped with a removed command are refused with the setting's problem
  (`Setting(WrongType)`) and nothing is saved, so the user must fix or reset the value first. This closes the path
  where the user's own edit wiped the list, not the unrelated write.
- `encode_commands`, `encode_trusted` and `encode_buttons` return a `Result`: a list that cannot be written is an
  `Internal` refusal, never an empty list, so a save never wipes a good list either.
- Plan 021's step 01/01 accepted the fallback itself: one bad value falls back to its default, as every setting does.
- Plan 021's final review found the loss also reachable with no user action: `hello` writes the function-key notice
  and the first confirmed run of a user command writes the trusted definitions, each a whole-file save. The fix took
  the first option below: `ResolvedSettings` keeps the stored value of every key that failed its check, `to_stored`
  writes it back unchanged, and `set` drops it once the key is given a value. For the four structured keys every edit
  and the keymap reset stay refused while the problem stands (ruling R-a), so only a hand edit of the file clears it.
  Every save now leaves a damaged value as it was (`crates/core/src/settings/schema.rs`, tests
  `a_refused_value_is_stored_back_unchanged`; `crates/engine/tests/user_commands.rs`,
  `an_unrelated_write_keeps_a_damaged_list_as_it_was` and
  `the_trust_s_automatic_write_keeps_damaged_buttons_as_they_were`). The store's copy aside of a file holding a value
  it could not read (`settings.broken.json`) stays for a file that fails the full decode; a single value is never
  skipped any more (any JSON value reads as a structured one), so no value is dropped on the way to the resolve.

## Options left

- Keep a known key's damaged stored value beside the resolved one (as the unknown keys are kept) and write it back
  unchanged until the user edits or resets that setting. Taken.
- Move the damaged file aside once (as a file that cannot be read is moved aside today) before the first write that
  would drop a value.
