# 003 — The modern theme and the two-panel window: design

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, app, core, engine, system, docs

## Intent

The user's task (translated): "Draft plan 003: the base theme (from the reference project) and the base UI in two
panels in the style of the classic two-panel file manager, no operations yet, just a beautiful look; a button for the
app's settings (in the reference project's style)."

## Goals

1. **The modern theme**: the first full kit of plan [002](../002-base-architecture/00-design.md), in the reference
   project's visual language — a dark, quiet window; surfaces that get lighter as they come forward, each with a
   hairline border and a faint top highlight; one cool blue-violet accent for focus and the active panel; system
   fonts, tabular figures; calm motion.
2. **The two-panel window**: two panels side by side, the active one marked; each with its folder's path, the column
   headers, the list of entries and a status line under it (entries, selected, free space); a bar of the main actions
   under both panels, as the classic layout has (the actions do nothing yet but are drawn).
3. **Real folders, read only**: a panel lists a real folder and moves through it from the keyboard and the mouse (the
   cursor, Enter into a folder, Backspace or `..` up, Tab to the other panel). Nothing is written (open question 1).
4. **The settings button** opens a settings screen in the reference project's style: the two settings of plan 002
   (the theme, the language) as its first rows.
5. **Beautiful at 100 000 entries**: a virtual list, so a huge folder scrolls as smoothly as a small one.

## Non-goals

- Any operation on files (plan [005](../005-first-operations/readme.md)), dialogs (plan
  [006](../006-dialogs/readme.md)), sorting by the column tabs (plan [007](../007-sorting-tabs/readme.md): this plan
  draws the headers in a fixed order, folders first, by name).
- The other themes (idea [Themes](../025-appearance/00-design.md)) and the keymap module (idea
  [Hotkeys](../021-commands/00-design.md)): this plan binds the few keys it needs in the core's default keymap.

## Design

### The visual language (the modern kit)

Carried over from the reference project as its idea and its token system, re-designed for a two-panel window:

- **Tokens in two layers**, inside the kit (`themes/modern/tokens/`): primitives (the only place a colour value is
  written: a graphite scale, the accent scale, state colours) and semantic tokens that components use (`--surface-*`,
  `--border-*`, `--text-*`, `--accent-*`, `--focus-ring`). Spacing on a 4 px grid, a radius scale, three elevations.
- **Typography**: system fonts only (`system-ui`, `ui-monospace` for paths and sizes), a 13 px root, tabular figures.
- **The panels**: the inactive panel is a step darker and its cursor a hairline; the active panel's cursor row is the
  accent's tint with a crisp edge; selected entries carry their own mark distinct from the cursor.
- **Checks carried over**: the contrast test of every text pair (WCAG AA), the token-use test (no raw colour or radius
  in a component), the CSS guard for the Safari 16 baseline (macOS 13). `prefers-contrast: more` and reduced motion
  respected.

### The window

- The overlay title bar with the traffic lights inset, the top strip a drag region; the settings button at the top
  right.
- Layout: the two panels split 50/50 (a draggable divider, its position kept by the store), the action bar at the
  bottom; the kit decides the layout, the elements are the contract's (plan 002, "Themes: the kit").
- **Each panel, top to bottom** (the user, 2026-12-04, on a screenshot of the file manager the user works with today):
  1. **the zone tabs** (plan 002, "Zones"): one tab per zone — the startup disk, then every mounted volume (USB
     drives, memory cards, external disks) — each with its icon and name, the panel's zone marked; a tab appears when
     a volume is mounted and goes when it is ejected; **to their right, the free space of the panel's zone**, "59.87 GB
     free of 494.38 GB";
  2. **the path** as a row of clickable folders from the zone's root to the current folder;
  3. **the column headers**, then the list, then the status line.
- **Not drawn** (the user crossed them out as not needed for now): a second row with a drop-down of disks, a row with
  the current folder's name as a tab and a button to add tabs.
- Minimum window 900 × 600; the columns adapt (Name always, then Size, Date; Extension when wide enough).

### What the core adds

- The `Zones` port implemented in `commander-system`: the startup disk and the mounted volumes, with their free and
  total space, from the system's volume events.
- `FolderSource` implemented for the local disk in `commander-system` (read only: names, kinds, sizes, dates; links
  listed, never followed by a listing).
- The panels' model in the engine (plan 002): `open`, `up`, `move_cursor`, `switch_panel`; the start folders are the
  home folder for both panels (later: the last folders, kept by the store).
- Listings paged by the visible rows; an unreadable folder shows the core's text, the panel stays where it was.

### Screens

The main window and the settings screen; an empty folder, a folder that cannot be read, a folder of 100 000 entries,
long names and paths (ellipsis in the middle for paths), the loading state.

### Testing

- Unit tests of the kit's components with fixture `PanelView`s; the engine's panel model on fixture trees.
- e2e with the mocked core: navigation by keys, the active panel, the settings screen; screenshots of every state in
  WebKit and Chromium; the performance of scrolling 100 000 rows measured once by hand.

## Implementation

Written with the plans on 2026-12-04, from what plan 002 built. Every contract below is exact: a step that needs a
change to it changes it here first, in the same commit, and names it in its plan's conclusions.

### What plan 002 left and this plan changes

- `Entry` has a name, a kind and a size only; `PanelView` carries the whole listing in every event (100 000 entries on
  every cursor move); there is no command to go up; `StartupDiskZones` reports the startup disk alone, with no space,
  and its watcher never fires; the store keeps settings only; the window has the system's title bar; the UI has no
  settings screen, no virtual list, no contrast test and no CSS guard.

### The core (`commander-core`)

```rust
// entry.rs
pub enum EntryKind { Folder, File, Link, Parent }               // + Parent, kebab-case "parent"
pub struct Entry { pub name: String, pub kind: EntryKind, pub size: u64,
                   pub modified: Option<Timestamp>, pub hidden: bool }
impl Entry {
    pub fn new(name: impl Into<String>, kind: EntryKind, size: u64) -> Self;
        // modified None, hidden = name starts with '.'
    pub fn with_modified(self, at: Timestamp) -> Self;
    pub fn with_hidden(self, hidden: bool) -> Self;              // ORs: hidden = self.hidden || hidden
}
/// The extension the panel shows: files only; none for a name with no dot, a dot-name with no other dot
/// (".zshrc"), or a trailing dot; "archive.tar.gz" -> "gz". Without the dot.
pub fn extension_of(name: &str, kind: EntryKind) -> Option<&str>;

// panel.rs
pub struct EntryView { pub id: EntryId, pub name: String, pub kind: EntryKind, pub size: Option<ByteSize>,
                       pub extension: Option<String>, pub modified: Option<Timestamp>,
                       pub hidden: bool, pub selected: bool }
pub struct RowWindow { pub first: u32, pub entries: Vec<EntryView> }
pub struct CursorAt { pub entry: EntryId, pub index: u32 }
pub struct PanelView { pub zone: ZoneId, pub space: Option<Space>, pub folder: PathView,
                       pub total: u32,                 // rows in the listing, the parent row included
                       pub rows: RowWindow,            // only the rows the UI shows (see "The row window")
                       pub cursor: Option<CursorAt>,
                       pub selected: u32,              // how many are selected
                       pub sort: Sort, pub listing: ListingState, pub status: Text }
pub enum CursorMove { To { entry: EntryId }, Next, Previous, First, Last, PageUp, PageDown }   // + PageUp, PageDown

// keymap.rs
pub enum KeyCommand { MoveCursor { to: CursorMove }, ToggleSelect, Open, SwitchPanel,
                      RunAction { action: ActionId }, OpenParent, OpenSettings }             // + the last two

// event.rs
Event::OpenFailed { panel: PanelId, reason: Text }   // a folder could not be opened; the panel stayed where it was

// settings
pub enum SettingKind { Toggle, Choice { options: Vec<String> }, Number { min: u32, max: u32 } }   // + Number
pub enum SettingValue { Toggle(bool), Text(String), Number(u32) }                                 // + Number
SettingDescriptor + `shown: bool` (false: kept by the store, never listed on the settings screen)
SettingDescriptor::option_key(&self, value: &str) -> TextKey   // `<key>.option.<value>`, beside `label_key`
SettingProblem + `OutOfRange { key: String }`, text `core.setting.problem.out-of-range`
pub struct SettingView { pub key: String, pub kind: SettingKind, pub value: SettingValue, pub label: Text,
                         pub options: Vec<SettingOption>,          // a choice's options; empty for toggle, number
                         pub problem: Option<SettingProblemView>,  // replaces the bare `SettingProblem`
                         pub shown: bool }
pub struct SettingOption { pub value: String, pub label: Text }    // label `<key>.option.<value>`
pub struct SettingProblemView { pub code: String, pub text: Text } // code kebab ("out-of-range"),
                                                                   // text `core.setting.problem.<code>`
pub const DIVIDER_SETTING: &str = "core.ui.divider";   // Number { min: 200, max: 800 }, default 500, shown: false
```

- **The default keymap** adds: `Backspace` and `⌘↑` → `OpenParent`; `⌘↓` → `Open`; `PageUp`, `PageDown` →
  `MoveCursor`; `⌘,` (key `","`, `Command`) → `OpenSettings`. The engine never receives `OpenSettings`: the UI opens
  its settings screen for it.
- **The parent row**: a listing of a folder below its zone's root starts with one entry `..` of kind `Parent` (no size,
  no date, never hidden, never selected). The UI opens it as any row, with `open_entry` and the row's id; the engine
  turns that into `open_parent`; `toggle_select` on it changes nothing and is
  not refused; it is never part of a `Target` (the selection, the cursor), and `check_listed` already refuses the name
  `..`. The status line's count leaves it out.
- **The settings' texts are resolved by the core**: `ResolvedSettings::views` builds every option's label with
  `SettingDescriptor::option_key` and every problem's code and text with `SettingProblem::code` and
  `SettingProblem::text`, in that one place; the UI never builds a setting's text key. A number's bounds stay in
  `kind` (`Number { min, max }`).
- **New texts** in the core's catalog: `core.setting.problem.out-of-range`, `core.ui.divider.label`. Nothing else: the
  reason of `OpenFailed` is the source's `core.source.*` text.

### The engine (`commander-engine`)

```rust
impl Engine {
    pub fn open_parent(&self, panel: PanelId) -> Result<(), CommandError>;          // at the zone's root: Ok, nothing
    pub fn open_ancestor(&self, panel: PanelId, depth: u32) -> Result<(), CommandError>;
        // depth 0 = the zone's root, n = the first n segments of `PathView`; depth >= the current depth: Ok, nothing
    pub fn show_rows(&self, panel: PanelId, first: u32, count: u32) -> Result<(), CommandError>;
}
pub const MAX_WINDOW: u32 = 256;     // show_rows clamps count to 1..=MAX_WINDOW and first to the listing
```

- **The row window**: each panel keeps `Window { first, count }` (start: `0, 64`). A `PanelChanged` carries the rows
  `first..first + count` of the listing; `show_rows` sets the window and sends the panel. After every cursor move the
  window is shifted, never resized, so the cursor's row is inside it. `PageUp` and `PageDown` move the cursor by
  `count - 1` rows, clamped to the first and last row.
- **The cursor after a listing**: `open_parent` and `open_ancestor` put the cursor on the folder that was left (by
  name); any other listing on its first row.
- **An open that fails keeps the panel**: the old listing stays on screen (`listing: loading`) while the new one is
  read; when the read fails, the panel goes back to its old folder and listing unchanged and the engine sends
  `OpenFailed { panel, reason }`. Only when there is no old listing (the first listing at start, a zone that is gone)
  does the panel show `Failed` with the source's text, as today.
- **The free space stays fresh**: after each listing the engine re-reads `Zones::list()` and sends `ZonesChanged` and
  the panels' space only when a `ZoneView` differs.

### The system (`commander-system`)

```rust
/// What the zones ask of the system about a folder: its device and its volume's space.
pub trait VolumeProbe: Send + Sync {
    fn device(&self, path: &Path) -> Option<u64>;
    fn space(&self, path: &Path) -> Option<Space>;
}
pub struct SystemProbe;   // device: `std::os::unix::fs::MetadataExt::dev`; space: `rustix::fs::statfs`
                          // free = f_bavail × f_bsize, total = f_blocks × f_bsize (64-bit counts on macOS)
pub struct LocalZones;    // replaces `StartupDiskZones` (file `local_zones.rs`)
impl LocalZones {
    pub fn new(volumes: PathBuf, startup_root: PathBuf, probe: Arc<dyn VolumeProbe>) -> Self;
}
impl Zones for LocalZones { .. }
```

- **The zones**: the startup disk as today (its name from the link in the volumes folder), then every volume: an entry
  of the volumes folder that is a folder (not a link, not a dot-name) on another device than the volumes folder
  itself. Kind `Volume`, key its path, name its folder's name, root its path, space from the probe.
- **Watching**: `watch` starts one `notify` watcher (FSEvents, not recursive) on the volumes folder; any event calls
  the engine's watcher. The watcher lives as long as `LocalZones`; a failure to start it is logged and the zones are
  still listed (no live updates). Tests use a temporary folder as the volumes folder and a fake probe.
- **The local source** fills `modified` (seconds since the epoch, none before 1970) and ORs in the system's hidden flag
  (`UF_HIDDEN`, read with `std::os::macos::fs::MetadataExt::st_flags`).

### The app (`commander-app`)

- Three commands more, seventeen in all: `open_parent(panel)`, `open_ancestor(panel, depth)`,
  `show_rows(panel, first, count)`. Every parameter is one word, so the deferred
  argument-name test is still not due.
- The capability grants one permission of Tauri's own besides the commands: `core:window:allow-start-dragging` (the
  drag region). `tests/config.rs` allows exactly that one. Since 2026-12-09 also
  `core:window:allow-internal-toggle-maximize`: a double-click on the title strip zooms the window to the screen's
  visible area, never full screen (the user, 2026-12-09).
- `tauri.conf.json` and `tauri.dev.conf.json`: `"titleBarStyle": "Overlay"`, `"hiddenTitle": true`,
  `"trafficLightPosition": { "x": 16, "y": 18 }`; the size stays 1200 × 760, minimum 900 × 600. No transparency,
  no private API.
- `compose::engine` builds `LocalZones::new(paths.volumes, paths.startup_root, Arc::new(SystemProbe))`.

### The UI

```ts
// ipc: three functions more
openParent(panel: PanelId): Promise<void>; openAncestor(panel: PanelId, depth: number): Promise<void>;
showRows(panel: PanelId, first: number, count: number): Promise<void>;

// state: CoreState + `settings: SettingsView | null` (null until loaded); action
// `{ type: 'settings-loaded'; settings: SettingsView }`; `connectCore` calls `get_settings` once after `hello` and
// dispatches it (a refusal becomes the notice, the settings stay null); `setting-changed` updates that key's value
// when the settings are loaded and is ignored while they are null; `open-failed` sets `notice` to its reason.

// logic/models.ts
type EntryModel = { readonly id: EntryId; readonly name: string; readonly kind: EntryKind;
  readonly extension: string; readonly size: string; readonly modified: string;   // '' when none
  readonly hidden: boolean; readonly selected: boolean; readonly atCursor: boolean };
type PathSegmentModel = { readonly name: string; readonly open: () => void };      // the zone's name first
type PanelModel = { readonly id: PanelId; readonly active: boolean; readonly loading: boolean;
  readonly failed: boolean; readonly empty: boolean;       // empty: no entry besides the parent row (03/03)
  readonly total: number; readonly cursorIndex: number | null;
  readonly rowAt: (index: number) => EntryModel | null;     // null outside the window: the kit draws a placeholder
  readonly path: readonly PathSegmentModel[]; readonly status: string; readonly freeSpace: string | null;
  readonly activate: () => void; readonly moveCursorTo: (entry: EntryId) => void;
  readonly toggleSelect: (entry: EntryId) => void;
  readonly open: (entry: EntryId) => void; readonly openParent: () => void;
  readonly showRows: (first: number, count: number) => void };
type ChoiceControl = { readonly kind: 'choice'; readonly value: string;
  readonly options: readonly { readonly value: string; readonly label: string }[];
  readonly choose: (value: string) => void };
type ToggleControl = { readonly kind: 'toggle'; readonly value: boolean; readonly set: (value: boolean) => void };
type SettingRowModel = { readonly key: string; readonly label: string;
  readonly control: ChoiceControl | ToggleControl; readonly problem: string | null };
type DividerModel = { readonly fraction: number; readonly min: number; readonly max: number;   // 0.2, 0.8
  readonly label: string; readonly commit: (fraction: number) => void };

// logic: new
useSettings(): readonly SettingRowModel[] | null;   // null until loaded; `shown` settings only; texts from the view
useDivider(): DividerModel | null;   // from `CoreState.settings` (`core.ui.divider`); null until loaded; commit on
                                     // release only
useKeymap(options: { paused: boolean; onOpenSettings: () => void }): void;

// kit: new, kit/virtual-range.ts, pure (a theme may import kit values; `logic/` only as types)
visibleRange(input: { scrollTop: number; viewportHeight: number; rowHeight: number; total: number;
  overscan: number }): { first: number; count: number };
scrollToShow(input: { index: number; scrollTop: number; viewportHeight: number; rowHeight: number }): number | null;

// kit/contract.ts
EntryRowProps + { position: number; setSize: number }       // 1-based position, setSize = `total` (03/03)
FrameProps + { divider: DividerModel | null }               // 03/05
FrameProps + { settingsButton: { label: string; open: () => void }; settings: ReactNode }   // 04/02
SettingsSheetProps = { title: string; rows: readonly SettingRowModel[]; onClose: () => void }
ThemeKit + SettingsSheet: ComponentType<SettingsSheetProps>
```

- **The settings screen** is UI state (open or closed) kept in `app/`; the keymap is paused while it is open, as while
  a module view is. It opens from the button and from `⌘,`, closes on `Escape` and its close button, and is a modal
  `<dialog>` (focus trapped, focus given back).
- **The virtual list is the kit's**: `visibleRange` (kit) gives the rows to draw, the kit asks the core for them with
  `showRows` when the range changes, and scrolls the cursor's row into view when `cursorIndex` leaves the visible rows.
  Row height is a token of the kit (`--size-row`, 24 px) mirrored by one constant in the kit (`ROW_HEIGHT`), checked
  equal by a test. Styles that change per frame (the list's height, the rows' offset, the divider) are set through
  React's `style` prop, which writes through the CSSOM and passes the content security policy (`style-src 'self'`);
  the e2e tests run under that policy.
- **The tokens**, in `themes/modern/tokens/`: `primitive.css` (the only colour values: a graphite scale and the iris
  accent scale of the reference project's palette, state colours), `semantic.css` (`--surface-*`, `--border-*`,
  `--text-*`, `--accent-*`, `--focus-ring`, elevations e1–e3 with the 1 px top highlight, and a `--list-*` group for
  the file list alone, so a colour scheme of the file list ([idea](../025-appearance/00-design.md)) can
  replace it later), `motion.css` (durations, easings; reduced under `prefers-reduced-motion`), and
  `themes/modern/base/typography.css` (system fonts, a 13 px root, tabular figures). All under `[data-theme='modern']`;
  `prefers-contrast: more` strengthens the borders and drops the glows.
- **The checks**: `tokens/contrast.test.ts` (every text pair at WCAG AA, 4.5:1; borders of controls and the cursor's
  edge at 3:1; again under `prefers-contrast: more`), `tokens/usage.test.ts` (no colour outside `primitive.css`, no
  primitive read outside `tokens/`, no px radius in a component), `src/test/css-guard.test.ts` (the Safari 16 baseline
  for every CSS file of `src/`: no `color-mix()`, `@property`, `linear()`, `@starting-style`, CSS nesting,
  `transition: all`; `backdrop-filter` only with `-webkit-backdrop-filter`).

### Dependencies

- `rustix` (`Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT`), already in `Cargo.lock` through `tempfile`: a
  direct dependency of `commander-system` with the `fs` feature, for `statfs` without `unsafe` in our code.
- `notify` (`CC0-1.0`) with FSEvents only (`default-features = false`, feature `macos_fsevent`): a dependency of
  `commander-system`, to learn that a volume was mounted or ejected without polling. Its tree is checked by `cargo deny`
  before it is taken; a licence outside the list stops the step and is asked about.
- No npm dependency: the virtual list, the icons and the controls are the kit's own.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04 (the recommended ones, and one addition on plan 004):

1. **Real folders, read only**: the look is judged on real names and sizes; nothing is written.
2. **The action bar is drawn in the modern theme too**, as a quiet row of key captions and names.
3. **Settings are a screen over the panels** (a sheet), as the reference project shows its settings.
4. **The zone tabs and the free space at the top of each panel**, the path under them; no drop-down of disks and no
   folder tabs (added after the approval).
5. **No Created and Kind columns in this plan** (the user, 2026-12-04, asked to take the recommended answers when the
   plans were written): the columns are Name, Extension, Size and Date, the date being the last change.

## Agent's calls (to check)

1. Both panels start in the home folder.
2. Columns: Name, Extension, Size, Date; folders show `<DIR>`-style text in the Size column only in the classic
   themes, an empty cell in the modern one.
3. Hidden files shown, dimmed; a setting to hide them comes with the settings plan.
4. The divider's position is kept between launches by the store, as a setting of the core that the settings screen
   does not list (`core.ui.divider`, per mille of the width).
5. A volume is a folder of `/Volumes` on another device; mounts and ejects are learned from the system's file events
   on that folder (`notify`, FSEvents), never by polling.
6. The free space is what `statfs` reports to an ordinary user; it may be less than the "available" space Finder
   shows, which counts space macOS can purge (a known issue, written when the step is built).
7. The UI receives only the rows it shows (a window of at most 256 rows), the count of all rows and the cursor's index;
   100 000 entries cost one listing, not 100 000 rows per event.
8. Going up is a row `..` at the top of the list as well as `Backspace` and `⌘↑`; a click on a folder of the path opens
   it.
9. A folder that cannot be opened leaves the panel where it was and shows the core's text in the notice line.
10. The icons are the kit's own inline SVG, drawn for this app; no icon font, no npm package.
11. No vibrancy and no transparent window: a solid window needs no private API.
12. While a new folder is read, the panel keeps its old folder on screen (path, rows, cursor) with `listing: loading`;
    the new one replaces it only when its listing is in.
13. A selected entry is marked by a 2 px amber bar at the row's start and amber text, apart from the cursor's tint
    and edge.
14. The columns hide by the panel's width: Extension under 520 px, Date under 360 px, Size under 240 px; Name always.
    While the Extension column shows, the name leaves its extension out; it shows it again when that column gives
    way. A double-click opens an entry and never selects the name's text (the user, 2026-12-09).
15. The settings sheet does not show the settings file's state (broken, newer version, unreadable) in this plan; a
    refused update says why through the notice.
