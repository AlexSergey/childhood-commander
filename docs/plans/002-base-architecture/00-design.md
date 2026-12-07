# 002 — Base architecture: design

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, store, operations,
modules, testing, e2e, app, ui, docs

## Intent

The user's task (translated): "Draft plan 002, the base architecture. There must be a strict separation between the
UI and the core. The UI must be built for hard theming from the start. What I plan: once the app is more or less
stable, I want themes in the style of the old file managers — the DOS text-mode two-panel manager, the classic Windows
two-panel manager — and our modern one, in the style of the reference project. So changing the style tokens is not
enough; the components themselves may change. Lay down localization right away: only English for now, more languages
later, but the architecture must be ready for it. Every feature goes in its own module and communicates with the core;
look at how the reference project does it, something like that."

## Goals

1. **Strict separation of the UI and the core.** The core holds every piece of state a command acts on and makes every
   decision; the UI renders what the core sends and turns the user's input into commands. No business logic in the UI.
2. **Hard theming.** A theme is not a set of colours: it is a full **kit** of components, free to draw a panel, a
   dialog or the whole frame its own way (a character grid, a classic desktop window, a modern surface). The logic is
   shared by every theme and lives outside the kits, so a theme only draws.
3. **Localization from day one.** No user-facing text in code: the core sends texts by key, the UI's own texts are
   typed keys, every crate and module ships its own dictionary. English only now; a new language is one file per
   crate, with plural forms and formats per locale.
4. **Every feature is a module**: its own crate, its own texts, settings and tests. Adding a module adds a crate and
   one line of registration; no other module changes. Modules never know each other and talk to the rest through the
   core's ports, commands and events.
5. **The whole path works end to end** on a made-up module: key press → UI → command → engine → module → events → UI,
   drawn by a theme.

## Non-goals

- Real features: listing real folders, file operations, the viewer, search — each a plan of its own on these
  contracts.
- A second theme: the three themes the user plans come when the app is stable (idea
  [Themes](../025-appearance/00-design.md)). This plan builds the kit contract, the modern kit's first components and a
  test-only second kit that proves the swap.
- A second language (idea [More languages](../../ideas/more-languages.md)).
- Key bindings beyond the contract: a module declares its actions; the default keymap and its settings are a plan of
  their own.

## Design

### Crates

```
crates/
├── core/        commander-core        types, ports, the module contract, events, commands, errors, text keys; no IO
├── engine/      commander-engine      modules, the event bus, the panels' model, one operation at a time, settings
├── store/       commander-store       the only crate that touches the app's data folder
├── operations/  commander-operations  the only code that writes to the user's files
├── macos/       commander-macos       the only crate with `unsafe` (reserved)
├── system/      commander-system      safe adapters of the system: folders, volumes, the clock, the Trash
├── testing/     commander-testing     fixture trees, fakes of the ports, the module harness (dev only)
└── e2e/         commander-e2e         end-to-end and golden tests (tests only)
modules/
├── demo/        commander-module-demo  a made-up feature, dev only: proves the path end to end
└── <id>/        commander-module-<id>  one crate per feature: viewer, search, archives, …
app/tauri/       commander-app          the composition root: adapters, module registration, events
```

| Crate        | May depend on                      |
| ------------ | ---------------------------------- |
| `core`       | —                                  |
| `engine`     | core                               |
| `store`      | core                               |
| `operations` | core, macos                        |
| `macos`      | core                               |
| `system`     | core, macos                        |
| `modules/*`  | core — never another module        |
| `testing`    | core                               |
| `app`, `e2e` | anything                           |

`scripts/check-crate-deps.ts` gets the `operations` row. **`operations` is a crate, not a module**, as the reference
project keeps its single deletion point in one crate: a module never writes to the user's files; it describes an
operation as data and the engine hands it to `operations`, the one place `clippy.toml` lets delete or overwrite.

### Zones

A **zone** is a place the user's files live in, shown as a tab at the top of each panel (the user, 2026-12-04): the
Mac's own disk first, then whatever is connected — a phone, a memory card or a USB drive, an external disk, later a
remote server. The list grows and shrinks by itself: plugging in a phone adds its zone, unplugging removes it.

```rust
pub struct ZoneId(u32);                    // session-scoped, assigned by the engine
pub enum ZoneKind { StartupDisk, Volume, Phone, Remote }   // the icon and the order; more kinds later
pub struct ZoneView { id: ZoneId, kind: ZoneKind, name: String,
                      space: Option<Space> }               // None when the zone cannot say
pub struct Space { free: ByteSize, total: ByteSize }
```

- **Each zone is one `FolderSource`** (below): the local disk and every mounted volume through `commander-system`, a
  phone through its own source (plan [023](../023-android-devices/00-design.md)), a server through a
  remote source. A panel shows one zone at a time; the two panels may show the same zone or two different ones.
- **The core keeps the list**: a `Zones` port in the core reports what is connected (the system's volume events in
  `commander-system`, a phone watcher later), the engine turns it into `ZonesChanged { zones }` events; the UI only
  draws the tabs. Opening a zone is a command (`open_zone { panel, zone }`), never a path from the UI.
- **The free space of the panel's zone** ("59.87 GB free of 494.38 GB") is part of the panel's view, refreshed after an
  operation and on the system's events.
- **A zone that disappears** (a phone unplugged, a drive ejected) ends its operations in a defined state and moves any
  panel showing it to the startup disk's home, with the core's text saying why.
- Today's plan builds the contract and the startup disk's zone with the demo; plan
  [003](../003-base-ui/readme.md) draws the tabs and lists the mounted volumes; phones and servers are their own plans.

### The panels' model lives in the core

The core owns everything a command acts on: for each panel its zone, its folder, its listing, the sort, the selection
and the **cursor** (the entry under it); which panel is active. The UI owns only what changes nothing for a command: the
scroll offset, the focus ring, an animation. So "copy" means the same thing whatever the theme draws, and a test of the
engine proves it without a browser (open question 1).

```rust
pub struct PanelId(u8);                    // Left, Right
pub struct EntryId(u32);                   // listing-scoped, assigned by the engine; the UI's only handle
pub struct PanelView { zone: ZoneId, space: Option<Space>, folder: PathView, entries: Vec<EntryView>,
                       cursor: Option<EntryId>,
                       selected: Vec<EntryId>, sort: Sort, status: Text }
```

- **Commands take ids, never paths**: `move_cursor { panel, to: EntryId }`, `toggle_select`, `open { panel, entry }`,
  `run_action { action: ActionId, panel }`. A destructive operation acts only on entries the core itself listed and
  shows the user in its confirmation ([`../../restrictions/deletion-safety.md`](../../restrictions/deletion-safety.md)).
- A listing is sent in pages for big folders (the window's rows only), so a folder of 100 000 entries never floods the
  IPC.

### A module

```rust
pub trait Module: Send + Sync {
    fn descriptor(&self) -> &ModuleDescriptor;
    fn run(&self, action: &ActionId, target: &Target, cx: &ModuleContext<'_>, out: &mut dyn Outcomes)
        -> Result<(), ModuleError>;
}

pub struct ModuleDescriptor {
    id: ModuleId,                          // kebab-case: "demo", "viewer"
    actions: Vec<ActionDescriptor>,        // what the user can run: id, where it applies, its texts by convention
    settings: Vec<SettingDescriptor>,      // keys "<module>.<name>"
    dictionary: Locales,                   // { en: include_str!("../locales/en.json") }
}

pub struct Target { panel: PanelId, cursor: Option<EntryRef>, selected: Vec<EntryRef> }   // resolved by the engine
pub trait Outcomes {                       // what a module may produce; never IO on the user's files
    fn show(&mut self, view: ModuleView);            // a typed view the themes draw (a text, a list, a progress)
    fn request(&mut self, operation: Operation);     // copy / move / rename / delete as data, run by `operations`
    fn navigate(&mut self, panel: PanelId, to: Location);
}

#[non_exhaustive]
pub struct ModuleContext<'a> { clock: &'a dyn Clock, folders: &'a dyn FolderSource,
                               settings: &'a ModuleSettings, cancel: &'a CancelToken }
```

- A module reads through ports (`FolderSource`, later others) and returns outcomes; it never writes, never starts a
  process by itself and never reads the environment (the crate guard already checks the last two).
- What a module shows is a **typed view** from a small closed set in the core (`ModuleView::{Text, List, Progress,
  Confirm}`), never HTML or a component of its own: every theme draws every module, and a module needs no UI code.
  A view the set lacks is added to the core and to every kit together.
- `ModuleContext` is `#[non_exhaustive]`, so it grows without breaking modules.

### Ports

| Port           | Implemented by                                 | Fake for tests                  |
| -------------- | ---------------------------------------------- | ------------------------------- |
| `FolderSource` | `commander-system` (the local disk)            | a fixture tree (`testing`)      |
| `Clock`        | `commander-system`                             | `FakeClock`                     |
| `SettingsStore`| `commander-store`                              | in memory                       |
| `Operations`   | `commander-operations`                         | a recording fake                |

`FolderSource` is the seam later plans use for an archive, an Android phone (plan
[Android phones as folders](../023-android-devices/00-design.md), the user's most important idea) or another place shown as a
folder: one more implementation, no change to the panels. So the port is shaped for them from the start: a source
states its **capabilities** (rename, partial writes, keeps dates, has a Trash) and the operations and dialogs follow
them; a listing may be **slow** (streamed in pages, cancellable) and a source may **disappear** (a phone unplugged),
which ends its operations in a defined state and moves its panel to a known place.

### Events and commands

- **Commands** go down and return at once; long work reports through events. Every command returns
  `Result<T, CommandError>`; the shell passes input through and decides nothing.
- **Events** go up through one channel: one enum, `#[serde(tag = "type")]`, a discriminated union in TypeScript:
  `PanelChanged { panel, view }`, `ZonesChanged { zones }`, `OperationProgress { .. }`, `OperationFinished { .. }`,
  `ModuleShows { .. }`, `SettingChanged { .. }`, `LocaleChanged { .. }`, `ThemeChanged { .. }`.
- The TypeScript types of both are generated from the Rust types (`ts-rs`, already in place since plan 001).
- **One operation at a time** that changes files; browsing never waits for it. Every operation can be cancelled and
  ends in a defined state.

### Errors

Typed errors per crate (`thiserror`). At the engine's edge every error becomes one shape the UI sees,
`CommandError { code, .. }` with `text(&self) -> Text`: the UI shows the core's text, never an error's message.

### Settings and the app's own data

As the reference project: **plain versioned files, no database**. `settings.json` (and later the panels' last folders)
in `~/Library/Application Support/<app id>/`, written atomically, each file with `format` and `version`; the user's
data is migrated forward, a file from a newer version is never overwritten. A typed schema in the core
(`SettingKey`, `SettingKind`, `SettingValue`, `SettingDescriptor`): a broken value falls back to its default and is
reported, never a crash. The theme and the language are two core settings: `core.ui.theme`, `core.ui.locale`.

### Localization

- **The core never produces prose**: it emits `Text { key, args }` with typed args (`Count`, `Size`, `Date`, `Path`,
  `Text`). Keys are namespaced `<module>.<group>.<name>` (`core.` for the core); a module's keys must stay in its
  namespace, or the engine refuses it.
- **Every crate with texts owns `locales/<locale>.json`**, embedded with `include_str!`. The UI asks for the merged
  dictionary (`get_dictionary(locale)`) and resolves keys with a small `t()` of its own: `{name}` placeholders, plural
  forms by `Intl.PluralRules` (`.one`, `.few`, `.many`, `.other` — enough for Russian and the rest), sizes and dates
  formatted by `Intl` in the locale. No i18n library.
- **The UI's own texts** live in `app/ui/src/locales/en.json`; their keys are a TypeScript type, so a missing key is a
  compile error.
- **The locale**: the system's language when a dictionary exists for it, English otherwise; a setting overrides it.
  A key missing in a language falls back to English; a missing English key fails a test.
- **Checks**: every key the code can emit exists in English; no key is unused; every locale file holds only known
  keys and the same placeholders as English.
- Themes draw texts, never write them: a kit gets resolved strings or `Text` and has no text of its own (a classic
  theme's frame labels are keys too).

### Themes: the kit

```
app/ui/src/
├── ipc/       the only module that talks to the core (since plan 001)
├── i18n/      t(), the dictionary, formats; locales/ holds the UI's own texts
├── state/     the client's view of the core: subscribes to events, holds the last PanelView, sends commands
├── logic/     theme-free hooks: usePanel, useDialog, useKeymap — what an element does, as data and callbacks
├── kit/       the contract: the TypeScript types of every component a theme must provide, and useKit()
├── themes/
│   ├── modern/    the first kit: its tokens and its components
│   └── <name>/    a later kit: classic-dos, classic-windows, …
└── app/       the composition: picks the kit by the theme setting, lays out the screen through it
```

- **The contract (`kit/`)** is a typed record of components, `ThemeKit = { Frame, Panel, EntryRow, StatusBar,
  ActionBar, Dialog, Confirm, Progress, ModuleView, … }`, each with props that say **what**, never how: a panel gets
  its `PanelView` and its callbacks, not colours or sizes. A theme is `export const modernKit = { … } satisfies
  ThemeKit`: a missing or mistyped component is a compile error.
- **A kit draws everything, the frame included**: a text-mode kit may lay the screen out as a character grid with a
  bar of function keys, a classic desktop kit as a window with a toolbar, the modern kit as surfaces. The kit decides
  the layout; it does not decide what is shown: every element the contract lists is drawn by every kit (a kit may
  place an action bar in a menu instead of a row, but never drops it).
- **Logic stays out of kits**: `logic/` hooks turn the state into what an element needs and the user's input into
  commands; a kit only binds them to its drawing. ESLint boundaries: `themes/*` import `kit/`, `logic/`'s types and
  `i18n/`, never `ipc/`, `state/` or another theme; `logic/` and `state/` never import a theme.
- **Tokens per theme**: each kit owns its tokens (`themes/<name>/tokens.css` under `[data-theme='<name>']`); a
  component style reads only its own kit's semantic tokens (a test, as the reference project's token check).
- **Switching**: the theme is a core setting; the app loads the chosen kit (one lazy chunk per theme) and swaps it at
  runtime, the panels' state untouched because it lives in the core (open question 2).
- **Proof in this plan**: the modern kit's first components draw the demo screen; a second, test-only kit (plain
  markup) is mounted over the same state in a unit test, and both produce the same commands for the same keys.
  Screenshots are taken per theme (`e2e/screenshots/<theme>/…`).

### The module kit

- A template and a checklist in [`../../architecture/`](../../architecture/README.md): `modules/<id>/` with
  `Cargo.toml`, `src/lib.rs`, `locales/en.json`, tests negative first.
- The harness in `commander-testing`: run a module's action on a fixture tree, collect its outcomes, assert the
  contract (texts complete, keys in its namespace, actions described).
- `commander-module-demo` (dev only): one action that shows a `List` view of the entries under the cursor and
  requests nothing destructive.

## Plans (after approval)

| #   | Plan                         | What                                                                          |
| --- | ---------------------------- | ----------------------------------------------------------------------------- |
| 01  | Core contracts               | ids, `Text`, the module contract, ports, events, commands, errors, settings   |
| 02  | Engine                       | registry, event bus, the panels' model, one operation at a time               |
| 03  | Store and settings           | versioned files, the schema, theme and locale settings                        |
| 04  | Localization                 | dictionaries, `t()`, plurals and formats, the key checks                      |
| 05  | The UI: state, logic and kit | `state/`, `logic/`, the `ThemeKit` contract, the modern kit, the test kit     |
| 06  | Demo module, end to end      | `commander-module-demo`, the shell's wiring, e2e and screenshots              |
| 07  | Guards and docs              | the crate table, ESLint boundaries, architecture docs, the module template    |

## Ideas this touches

[Themes](../025-appearance/00-design.md) (this plan lays the kit), [More languages](../../ideas/more-languages.md) (this plan
lays the dictionaries), [Android phones as folders](../023-android-devices/00-design.md) (the shape of `FolderSource`).

## Open questions

None left: the user took every recommended answer (2026-12-04).

## Decisions

The user's answers of 2026-12-04 ("yes, take the recommended ones"):

1. **The cursor and the selection live in the core**, with the folder and the listing: every command means the same in
   every theme and is tested without a browser.
2. **Themes switch at runtime**, one lazy chunk per kit; the state does not move because it lives in the core.
3. **A theme may change the layout**: the kit owns the frame and places every element the contract lists, but may not
   drop one.
4. **The language follows the system**, with English as the fallback and a setting to override it.
5. **File operations are a crate, `commander-operations`**, the one place that writes to the user's files; modules
   request operations as data.
6. **Zones** (the user's addition after the approval): a zone is a place the user's files live in — the startup disk,
   a mounted volume, a phone, later a remote server — shown as a tab at the top of each panel, appearing and
   disappearing as devices connect, with the free space of the panel's zone beside the tabs. Design: "Zones".

## Agent's calls (to check)

1. Version 0.1.0 for the first built architecture.
2. A module's UI is a typed view from a closed set in the core, not a component of its own, so every theme draws
   every module and a module has no UI code.
3. The theme names for later: `modern`, `classic-dos`, `classic-windows`; the first kit is `modern`.
4. Plural forms beyond `.one`/`.other` (`.few`, `.many`) are in the format from the start, so Russian needs no change
   of code.
5. No i18n, theming or state library: the reference project's own small `t()` and plain React context are enough.
6. Listings are paged by the window's rows from the first plan that lists real folders; the demo needs no paging.
