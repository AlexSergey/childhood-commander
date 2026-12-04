# 002/03 — Store and settings

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** store, core, engine, testing

`commander-store`, the only crate that touches the app's data folder: plain versioned files written atomically,
`settings.json` with its migrations and the newer-version guard; the settings schema in the core; the settings in the
engine, the theme and the language among them. The design: [`../00-design.md`](../00-design.md), "Settings and the
app's own data", "Localization" ("The locale"), "Themes: the kit" ("Switching").

Depends on plans 01 and 02. Steps 01–02 touch only `crates/store/`; step 03 `crates/core/`; step 04 `crates/engine/`
and `crates/testing/`.

## Steps

| #   | Step                                                                       | Status      | Consumes  |
| --- | -------------------------------------------------------------------------- | ----------- | --------- |
| 01  | [Data folder and atomic files](./01-data-folder-and-atomic-files.md)       | ✔️ done | 01        |
| 02  | [Versioned files and the settings file](./02-settings-file.md)             | ✔️ done | 01, 03/01 |
| 03  | [The settings schema](./03-settings-schema.md)                             | ✔️ done | 01        |
| 04  | [Settings, theme and locale in the engine](./04-settings-in-the-engine.md) | ✔️ done | 02, 03/03 |

## Agent's calls (to check)

1. **No `tracing` yet**: nothing in plan 002 logs. A failed sync of the folder after a successful rename is not an
   error (the new file is in place) and is dropped with a comment; logging comes with the first plan that needs it.
2. **A broken settings file is kept once as `settings.broken.json`** before the first save over it, replacing an older
   one: both are the app's own files in its data folder, never the user's.
3. **A settings file that cannot be read, or is from a newer version, makes the settings read-only** for the session
   (`SettingsReadOnly`), so a passing read error never replaces the user's values with the defaults.
4. **The system's languages come from the UI** (`navigator.languages`, passed through by `hello`): the core decides
   the locale from them, with no new dependency to ask macOS.
5. **The theme setting is a choice of the shipped themes** (`modern` only); the test-only kit of plan 05 is never a
   choice. The locale setting is `system` or a shipped locale.
6. **`tempfile` becomes a shipped dependency** (the store's temporary files for the atomic writes); it was a test
   helper's only.

## Conclusions

Built 2026-12-04: `commander-store` (the data folder, atomic writes, versioned files) and the settings in the engine,
with the theme and the locale.

**Built**

- The data folder and atomic files; `settings.json` with a format, a version and a migration chain; the settings schema
  of the core and the modules; settings, theme and locale in the engine, with `MemorySettingsStore` in
  `commander-testing`.

**Decided**

- Keep-aside: one value of the wrong type no longer costs the others, and a save over a file that failed to decode, or
  held a skipped value, first keeps it as `settings.broken.json`. A file from a newer version or one that cannot be read
  makes the settings read-only for the session.
- Setting updates are serialized by their own lock; a save happens before the state changes, so a failed save changes
  nothing.

**Left for later**

- The store's minors (a failed folder sync after a rename reports an error; `F_FULLFSYNC`) are fixed with its next
  change.
