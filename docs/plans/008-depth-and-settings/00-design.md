# 008 — The reference look and the settings screen: design

**Status:** ✔️ done · **Version:** 0.2.0 · **Date:** 2026-12-06 · **Modules:** ui, core, engine, app, docs

## Intent

The user's task (2026-12-06, translated): "I looked at `docs/mockups/0.1.0` — overall fine, but kind of poor. I want it
like the reference project: look how it is there, beautiful, good colours. And the settings window you can copy from
there."

Plan [003](../003-base-ui/00-design.md) took the reference project's palette and token system, but not its depth: the
0.1.0 window is flat graphite with hairline boxes, and its settings are a small sheet of three rows with loud accent
blocks for the chosen segments. Both projects already share the same palette numbers; what the reference project has
and this app lacks is the layering: a sheen on raised fills, elevation in three parts (surface, border, shadow), card
and tile surfaces, an accent sheen and glow kept for a few places, a focus ring with a halo, separators that fade, a
sidebar surface, a full type scale, and quiet controls (a recessed segmented track with a raised segment, a switch
with a gradient and a glow). Its settings are a full screen: a search field, a sidebar of sections, pages of panels of
rows, each row a label, a description and a control.

## Goals

1. **The reference look in the main window**: the same palette, with the reference project's depth on the title strip,
   the panels (zone tabs, path, column header, rows, cursor, status line), the divider, the action bar, the notice and
   the dialogs.
2. **The settings screen**: a full-window section in place of the panels — a search field, a sidebar of sections, a
   page of panels of rows — opened by the gear and `⌘,`, closed by its Back button or `Escape`, the panels coming back
   as they were.
3. **What is listed comes from the core**: every setting's section and description, and the ordered list of sections,
   are sent by the core with their texts, as `CLAUDE.md` asks ("what is listed, its order and its descriptions come
   from the core").
4. **Checked as before, and more**: the contrast test reads every new gradient and layered fill; the token-use test
   and the CSS guard stay as strict as they are; reduced motion and increased contrast are kept.
5. **Room to grow**: the settings will grow with themes, the file list's colour schemes, hotkeys and modules; sections
   and search make room for them without another redesign.

## Non-goals

- New settings: this plan lists the theme and the language, as today; the divider stays hidden. A setting to hide
  hidden files, a Reset per row (the core would send each setting's default), and a "reset all" come with the plans
  that need them.
- Other themes and the file list's colour schemes (ideas [Themes](../025-appearance/00-design.md),
  [Colour schemes for the file list](../025-appearance/00-design.md)): this plan restyles the `modern` kit
  only; the `--list-*` group stays the one place a scheme will replace.
- The hotkeys module (idea [Hotkeys](../021-commands/00-design.md)): no key is rebound; the keys of the settings screen are
  the screen's own, as a dialog's are.
- A number or a folder list on the settings screen (no shown setting has that kind yet), motion modes chosen in the
  settings, the reference project's noise texture, vibrancy or a transparent window.
- The component gallery and an accessibility checker (deferred [UI gallery](../../deferred/ui-gallery.md)): not due;
  no new dependency.

## Design

### The visual language

The `modern` kit keeps its two layers of tokens (primitives with every colour value, semantic tokens that components
read) and its palette. It gains, from the reference project's token system (the user's own project; decision 1):

- **The sheen**: every raised fill is drawn as `background: var(--surface-raised-sheen), var(<fill>)`, a white light
  at 3.5 % at the top that fades out by half the height.
- **Elevation in three parts**: `--elevation-N-surface`, `-border` and `-shadow` for levels 1 (panels, setting panels,
  zone segment), 2 (the active panel, a hovered tile) and 3 (dialogs); level 3 gains the outer 1 px black ring.
- **Surfaces**: the sidebar gradient (the title strip, the settings sidebar), the tile gradient (the zone tabs' raised
  segment, the action bar's key caps), a row hover at 3 % white. The reference project's card surface (a radial iris
  light) has no element here yet and is not taken (agent's call 25).
- **The accent, used sparingly**: the accent sheen and its glow only on the primary button, the switch when on, the
  active panel's cursor, the search field while it holds a query, the search marks and the focus ring; the chosen
  segment of a segmented control is never accent-filled again.
- **Separators that fade**: a rule fading to the right (under the path, above the status line, after a caps heading)
  and one fading at both ends (under the title strip, above the action bar, the divider's line).
- **The focus ring with a halo**: a 2 px window gap, a 2 px accent ring and a soft iris glow; without the glow under
  `prefers-contrast: more`.
- **The full type scale**: label (caps), caption, footnote, body, body-strong, callout, title-3, title-2, each with its
  size, line, weight and tracking.
- **Controls as there**: buttons in four variants (primary, secondary, ghost, danger), a segmented control as a
  recessed track with one raised sliding segment, a switch as a pill with the accent gradient and glow when on, a
  search field with its icon and clear button, a warning notice.
- **Motion, calm**: a press scales to 0.97; the segmented segment and the switch's thumb settle with a small overshoot;
  the settings screen fades in by 8 px. Shadows are never animated: a glow is a pseudo-element faded by `opacity`.
  Under `prefers-reduced-motion` every duration stays 0 ms, as today (agent's call 8).

### The window

- **The title strip** (40 px, as today): the sidebar gradient, a centred rule under it fading at both ends, the app's
  name and version as a caption in tertiary text; the gear is a ghost icon button that shows pressed while the
  settings are open and closes them when pressed again.
- **The panels**: each a level-1 surface with the sheen, radius 10; the active one rises to level 2 with the strong
  border (`--elevation-2-border` is `--border-strong`). Inside, top to bottom:
  - **the zone tabs** as a segmented control: a recessed track with the panel's zone as the raised segment (tile
    surface, the default border, the level-1 shadow); the free space at the right in caption, tertiary, tabular;
  - **the path**: segments as ghost buttons in secondary text with a `/` in tertiary between them, the current folder
    in body-strong primary text; a rule fading to the right under it;
  - **the column header** in the caps label style (11 px, 600, tracking 0.06em, upper case), tertiary text, a divider
    hairline under it;
  - **the rows**: 24 px as today, inset 4 px from the panel's sides with radius 4, so the cursor reads as a pill; hover
    is the 3 % white; the active panel's cursor is the accent tint, its 1 px accent edge and a soft accent glow; the
    inactive panel's cursor keeps its graphite hairline; a selected entry keeps its amber bar and text;
  - **the status line**: footnote, secondary text, tabular figures, a rule fading to the right above it.
- **The divider**: its line is a vertical rule fading at both ends; on hover and while dragged it turns to the accent
  text colour with the accent glow faded in; it shows the focus ring when focused.
- **The action bar**: each action a quiet ghost button: its key in a small key cap (tile surface, subtle border,
  monospace caption) and its name in secondary text; a centred fading rule above the bar.
- **The notice line**: the warning notice (an amber tint, an amber hairline, the alert icon in amber, the text in
  primary), the same component the settings screen uses for its file notice.
- **Dialogs** (a module's view, a confirmation, the progress): level 3 with the sheen, radius 14, the title in
  title-3, the buttons in their variants (the confirm button primary, or danger for a danger tone; Cancel secondary);
  the progress bar a recessed track with the accent fill.

### The settings screen

**Where it lives.** The settings are a full-window section, not a modal: while they are open, the frame draws the
settings screen in place of the panels and the action bar, under the title strip. The panels stay mounted, `inert`
and hidden (`visibility: hidden`), so they keep their scroll and keep receiving the core's events; when the screen
closes they show exactly as they were, with the core's latest state. The notice line and the operation line stay
visible under the settings screen, so a refused change still shows the core's text (agent's call 12). The screen
takes the panels' grid area; the action bar keeps its row, `inert` and hidden, so no row of the window changes size
while the settings are open (the pre-flight of the plan).

**Opening and closing.** The gear and `⌘,` open it (the keymap is paused while it is open, as today); each opening
starts on the first section with an empty search, and the focus goes to the current section's button, not the search
field (the user, 2026-12-09: an open screen shows no cursor in an empty field). It closes by its Back
button ("Back to the panels", at the top of its sidebar), by the gear pressed again, and by `Escape` when the search
is empty; the focus then goes back to what had it before the screen opened: the panel's list when it was opened by
`⌘,`, the gear when it was opened by a click on the gear (agent's call 23).

**The layout**, after the reference project's settings screen:

- **The sidebar** (220 px, the sidebar gradient, a divider hairline on its right): the Back button (ghost, a left
  chevron), the search field (32 px), then a `<nav>` of the sections: General first, then each module's section under
  a caps "Modules" heading (shown only when a module section exists). A section is a 28 px button, secondary text; the
  current one is a pressed pill in primary text with a 2 px accent edge on its left.
- **The page** (padding 28 px and 40 px, at most 760 px wide): the settings file's notice when the file was not
  loaded; the section's title (title-2) and description (body, secondary); one panel of rows (level 1 with the sheen,
  radius 10). A row is a grid of the text and the control: the label in body-strong, the description in footnote
  secondary under it, the control on the trailing side, vertically centred; a stored value's problem under the
  description, the alert icon and the core's text in the danger colour. Rows are divided by hairlines that stop 16 px
  short of the panel's sides.
- **Controls by kind** (as today, restyled): a choice of up to three options is a segmented control, of more a
  select; a toggle is a switch. While the settings file is read-only every control is disabled.

**Search** (decision 5). Typing in the search field filters as one types; there is no separate results page:

- **the section list keeps only the sections that match**: a section is listed while its title or at least one of its
  settings (label or description) holds the query; the others are hidden, not dimmed. A listed section shows the count
  of its matching settings in the accent text; a section listed by its title alone shows no count (the count counts
  settings only; agent's call 22);
- **the page shows the current section filtered**: only its matching rows, every match in its label and description
  in a `<mark>`; a section listed by its title alone shows all its rows, its title marked. When the query changes and
  the current section no longer matches, the first listed section becomes current (agent's call 21);
- **opening a section while a query is active** shows that section's matching rows; the query stays (agent's call 22);
- **nothing matches**: the section list is empty and the page shows only the heading "Nothing matches “xyz”"; while
  a query is active the hint "Esc clears the search." stands above the page;
- **what is searched**: a section's title, a setting's label and description, all translated; substring, case does not
  matter, the query trimmed; option labels are not searched; the core's order is kept;
- **clearing the query** (its clear button, deleting it, or `Escape`) brings every section back, the current one
  staying current, its page whole again.

**Keys** (agent's call 13):

| Where                | Key                  | What                                                                       |
| -------------------- | -------------------- | -------------------------------------------------------------------------- |
| anywhere             | `Escape`             | unless something inside used it first (an event already handled, or one whose target is a `<select>`): clears a non-empty query and focuses the search field, wherever the focus is; with an empty query closes the settings |
| the search field     | `Enter`              | focuses the first matching row's control on the page; with no match nothing happens |
| the section list     | `↑` / `↓`            | moves to the previous or next section and opens it; stops at the ends      |
| the section list     | `Home` / `End`       | the first or the last section                                              |
| a segmented control  | arrows               | as today: the previous or next option                                      |
| the whole screen     | `Tab`                | Back, the search field, its clear button (when shown), the current section (one stop for the list), then the page's controls in order |

**The settings file.** The notice is kept and finally drawn: a broken file says the defaults are in use and the
controls stay editable; a file written by a newer version or one that could not be read says the settings cannot be
changed now, and every control is disabled. The core sends the notice's texts and whether the file is read-only.

### What the core adds

- **Sections**: a core setting declares its section, `General` or `Panels`; a module's settings are listed in the
  module's own section. The core sends the ordered list of sections that hold at least one shown setting (General,
  Panels, then the modules in the registry's order) with each one's id, kind, title and description; an empty section
  is not listed. Today: General (the theme, the language); Panels holds only the hidden divider and is not listed; the
  demo module declares no setting, so no module section shows in the app (the UI's tests draw one from a fixture).
- **Descriptions**: every setting has a description text, `<key>.description`, sent resolved as its label is; the
  text checks require it for the core's settings and a module's.
- **The file's notice**: `SettingsView` carries `read_only` and the notice's title and text, so the UI does not map the
  file's state to words.
- No new command: `get_settings` returns the richer view; `update_setting` and `SettingChanged` are unchanged.

### Testing

- The token tests: the new scales pinned, the contrast pairs of every new surface and fill (gradients with angles and
  stop positions, radial gradients, layered fills), every glow `none` under `prefers-contrast: more`.
- Unit tests of the search (pure), the settings model, every new kit component and the plain kit.
- The core and the engine: sections, descriptions, the notice, a module's section, an empty section left out.
- End to end (the mocked core, WebKit and Chromium): the screen's keys and focus, the search, the file's notice, the
  panels coming back as they were; the screenshots of every screen, taken again.

### Screens

The main window, the settings (General), the settings searching, a module's section, the read-only file; and again,
in the new look, the empty, failed, loading, huge and long-name folders, the narrow window, a module's dialog, and the
main window under increased contrast. The WebKit screenshots become the mockups of 0.2.0
([`../../mockups/`](../../mockups/README.md)); those of 0.1.0 stay as the record of plan 003.

## Implementation

Written with the design on 2026-12-06, from what plan 003 built. Every contract below is exact: a step that needs a
change to it changes it here first, in the same commit, and names it in its plan's conclusions.

### What plan 003 left and this plan changes

- `SettingView` has no section and no description; `SettingsView` has `file` but nothing says the file's state in
  words; the kit's `SettingsSheet` is a modal `<dialog>` of rows; `FrameProps.settingsButton` only opens.
- The tokens: `--elevation-1..3` are single shadows; `--font-size-1..5` are sizes only; there is no sheen, no sidebar,
  card or tile surface, no glow, no fading separator, no named control size; the focus ring has no halo; the contrast
  test reads only `linear-gradient(var(), var())`.

### The core (`commander-core`)

```rust
// settings/mod.rs
/// The section of the settings screen a core setting is listed in. A module's settings are listed in the module's own
/// section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreSection { General, Panels }                    // listed in this order

/// The section of a listed setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingSection { Core(CoreSection), Module(ModuleId) }
impl SettingSection {
    pub fn of(descriptor: &SettingDescriptor) -> Option<SettingSection>;
        // a `core.` key: Core(its section), None when it has none; any other key: Module(the key's module)
    pub fn id(&self) -> String;               // "general", "panels", "module.<id>" ("module.demo")
    pub fn title_key(&self) -> TextKey;       // core.setting.section.<general|panels>.title | <id>.module.name
    pub fn description_key(&self) -> TextKey; // core.setting.section.<general|panels>.description
                                              // | <id>.module.description
}

SettingDescriptor + `section: Option<CoreSection>` (None by default)
impl SettingDescriptor {
    #[must_use] pub fn in_section(self, section: CoreSection) -> Self;   // beside `hidden`
    pub fn section(&self) -> Option<CoreSection>;
    pub fn description_key(&self) -> TextKey;                           // `<key>.description`, beside `label_key`
}

// settings/schema.rs
SchemaError + NoSection { key: String }     // a `core.` setting without a section ("`{key}` has no section")
impl SettingsSchema {
    /// The sections that list at least one shown setting, in order: the core's (`CoreSection` order), then each
    /// module's in the order the modules were given.
    pub fn sections(&self) -> Vec<SettingSectionView>;
}
// `ResolvedSettings::views` fills `section` (`SettingSection::id`) and `description` for every setting, hidden ones too.

// module.rs
DescriptorError + CoreSection { key: String }   // a module's setting placed in a core section
// `ModuleDescriptor::required_keys` adds `<key>.description` for every setting, and `<id>.module.name` and
// `<id>.module.description` when the module declares a shown setting.

// command.rs
pub struct SettingView { pub key: String, pub kind: SettingKind, pub value: SettingValue, pub label: Text,
                         pub description: Text,                  // + `<key>.description`
                         pub section: String,                    // + the id of its section
                         pub options: Vec<SettingOption>, pub problem: Option<SettingProblemView>,
                         pub shown: bool }
#[serde(rename_all = "kebab-case")]
pub enum SettingSectionKind { Core, Module }
pub struct SettingSectionView { pub id: String, pub kind: SettingSectionKind, pub title: Text,
                                pub description: Text }
pub struct SettingsNotice { pub title: Text, pub text: Text }
pub struct SettingsView { pub file: SettingsFile,
                          pub read_only: bool,                    // + `file.is_read_only()`
                          pub notice: Option<SettingsNotice>,     // + `file.notice()`
                          pub sections: Vec<SettingSectionView>,  // + `SettingsSchema::sections`
                          pub settings: Vec<SettingView> }
impl SettingsFile {
    /// What the settings screen says about the file: nothing when it was loaded.
    pub fn notice(self) -> Option<SettingsNotice>;
}
```

All new types derive `Clone, Debug, PartialEq, Eq, Serialize, TS` with `#[serde(rename_all = "camelCase")]` as their
neighbours do, and are exported from `lib.rs`.

- **The core's settings**: `core.ui.theme` and `core.ui.locale` in `General`; `core.ui.divider` in `Panels` (still
  hidden). `SettingsSchema::new` refuses a core setting without a section.
- **New texts** in the catalog (`texts.rs`) and `locales/en.json`:

| Key                                             | English                                                                   |
| ----------------------------------------------- | ------------------------------------------------------------------------- |
| `core.setting.section.general.title`            | General                                                                   |
| `core.setting.section.general.description`      | How the app looks and which language it speaks.                           |
| `core.setting.section.panels.title`             | Panels                                                                    |
| `core.setting.section.panels.description`       | How the two panels show your folders.                                     |
| `core.setting.file.broken.title`                | The settings file was damaged                                             |
| `core.setting.file.broken.text`                 | It was set aside and the defaults are in use. What you change now is saved. |
| `core.setting.file.newer-version.title`         | The settings were saved by a newer version of the app                     |
| `core.setting.file.unreadable.title`            | The settings file could not be read                                       |
| `core.setting.file.read-only.text`              | The settings cannot be changed now. Restart or update the app, then try again. |
| `core.ui.theme.description`                     | The look of the whole window.                                             |
| `core.ui.locale.description`                    | The language of the app's texts. “Same as the system” follows your Mac.     |
| `core.ui.divider.description`                   | Where the line between the panels sits; drag it to move it.               |

  The two read-only states share `core.setting.file.read-only.text`. `setting_keys()` adds every core setting's
  `.description`, so the English dictionary must hold it.

### The engine (`commander-engine`)

- `settings::view` builds `SettingsView` with `read_only`, `notice` and `sections`. Nothing else changes.

### The app (`commander-app`)

- No new command or permission. The bindings are regenerated
  (`UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`).

### The UI

```ts
// logic/models.ts
type TextPart = { readonly text: string; readonly mark: boolean };
type ChoiceControl = { …as today, + readonly disabled: boolean };
type ToggleControl = { …as today, + readonly disabled: boolean };
type SettingRowModel = { readonly key: string;
  readonly label: readonly TextPart[]; readonly description: readonly TextPart[];   // one unmarked part when no query
  readonly control: ChoiceControl | ToggleControl; readonly problem: string | null };
type SettingsSectionModel = { readonly id: string; readonly kind: 'core' | 'module'; readonly title: string;
  readonly current: boolean;
  readonly matches: number | null;        // while a query is active: its matching settings (0 when listed by its
                                          // title alone); null otherwise
  readonly open: () => void };            // the query stays
type SettingsPageModel = { readonly id: string;
  readonly title: readonly TextPart[];    // marked when the query matches it
  readonly description: string;
  readonly rows: readonly SettingRowModel[] };   // while a query is active: its matching rows only (all of them
                                                 // when the section is listed by its title alone)
type SettingsSearchModel = { readonly query: string; readonly change: (query: string) => void;
  readonly active: boolean;               // the trimmed query is not blank
  readonly nothing: string | null;        // "Nothing matches “x”" when nothing matches; null otherwise
  readonly hint: string | null };         // "Esc clears the search." while active; null otherwise
type SettingsNoticeModel = { readonly title: string; readonly text: string };
type SettingsScreenModel = { readonly title: string; readonly notice: SettingsNoticeModel | null;
  readonly sections: readonly SettingsSectionModel[];   // only the matching ones while a query is active
  readonly page: SettingsPageModel | null;              // null when nothing matches
  readonly search: SettingsSearchModel; readonly close: () => void };

// logic/settings-search.ts, pure
type SearchRange = { readonly start: number; readonly end: number };   // UTF-16 offsets, end exclusive
type SearchSection = { readonly id: string; readonly title: string;
  readonly settings: readonly { readonly key: string; readonly label: string; readonly description: string }[] };
type SettingMatch = { readonly key: string; readonly label: readonly SearchRange[];
  readonly description: readonly SearchRange[] };
type SectionMatch = { readonly id: string; readonly title: readonly SearchRange[];
  readonly settings: readonly SettingMatch[] };   // the matching settings only, in the core's order
normalizeQuery(query: string): string | null;     // trimmed; null when blank
findRanges(text: string, query: string): readonly SearchRange[];
  // case-insensitive substring; every non-overlapping range; a text whose lower case changes its length gives a
  // single range of the whole text when it matches (no wrong mark), none otherwise
searchSettings(query: string, sections: readonly SearchSection[]): readonly SectionMatch[];
  // blank query -> []; a section is kept when its title or one of its settings matches; the core's order kept
markParts(text: string, ranges: readonly SearchRange[]): readonly TextPart[];

// logic/use-settings.ts: `useSettings` is replaced by
useSettingsModel(options: { readonly close: () => void }): SettingsScreenModel | null;
  // null until the settings are loaded; the sections and their order from `SettingsView.sections`, the rows of a
  // section from the shown settings whose `section` is its id; the query and the current section are the hook's own
  // React state (each mount starts on the first section with an empty query); every control `disabled` when
  // `readOnly`; texts through `tText`, the UI's own through `t`.

// kit/contract.ts
FrameProps.settingsButton = { readonly label: string; readonly pressed: boolean; readonly press: () => void };
FrameProps.settings: ReactNode    // the settings screen while it is open; the frame draws it in place of the panels
                                  // and the action bar and makes those `inert` and hidden
SettingsScreenProps = { readonly model: SettingsScreenModel };
ThemeKit - SettingsSheet + SettingsScreen: ComponentType<SettingsScreenProps>   // SettingsSheetProps removed

// app/
useSettingsScreen(loaded: boolean): { open: boolean; show: () => void; close: () => void; toggle: () => void }
// + toggle; `show` and `toggle` do nothing while the settings are not loaded, so no press is kept for later.
// screen.tsx: `settingsButton={{ label, pressed: open, press: toggle }}`; `settings={open ? <SettingsSlot
// close={close} /> : null}`, where `SettingsSlot` calls `useSettingsModel({ close })` and draws
// `kit.SettingsScreen` (nothing while the model is null). `useKeymap({ onOpenSettings: show, paused: open })`.
```

- **New `ui.*` texts** (`app/ui/src/locales/en.json`): `ui.settings.back` "Back to the panels", `ui.settings.sections`
  "Settings sections", `ui.settings.modules` "Modules", `ui.settings.search.label` "Search settings",
  `ui.settings.search.clear` "Clear the search", `ui.settings.search.none` "Nothing matches “{query}”",
  `ui.settings.search.hint` "Esc clears the search.", `ui.settings.search.matches.one` "{count} matching setting",
  `ui.settings.search.matches.other` "{count} matching settings" (the accessible name of a section's count).
  `ui.settings.title` stays.
- **The modern kit**, `app/ui/src/themes/modern/`:
  - removed: `settings-sheet.tsx`, `settings-sheet.css`, `settings-sheet.test.tsx`;
  - new: `settings-screen.tsx` (the layout, `Escape`, the focus on open and on `Enter` in the search),
    `settings-sidebar.tsx` (`SettingsSidebar { back, search, sections, label }`: the Back button, the search slot, the
    `<nav>` with its roving focus), `settings-page.tsx` (`SettingsPage { page, notice }`), `settings-row.tsx`
    (`SettingsRow { row }`, with `data-setting={key}`, `<mark>` for marked parts), `search-field.tsx` (`SearchField {
    value, label, clearLabel, onChange, onEnter }`), `notice.tsx` (`Notice { title, text, tone: 'warning' }`, also the
    frame's notice line with `title` only), `settings-screen.css`, `controls.css` (buttons, the segmented control, the
    switch, the select, the search field, the notice, the icon button), `dialogs.css` (the dialog, the confirmation and
    the progress, moved out of `modern.css`);
  - changed: `setting-control.tsx` (the sliding segment through `--segment-index` and `--segment-count` set by the
    `style` prop; the switch's thumb by `transform`; `disabled`), `frame.tsx` (the settings slot, the pressed gear),
    `icons.tsx` (+ `search`, `chevron-left`, `chevron-down` for the select, `alert`), `modern.css` (the window),
    `zone-tabs.tsx` (its own component, as today: a `tablist` of zones; it takes the classes `mk-track` and
    `mk-track-segment` of `controls.css` that the segmented control also uses, so the two share one look but stay two
    components with their own roles and keys; the zone tabs draw the raised segment on the current tab, with no sliding;
    agent's call 24), `index.ts`, every component's class use of the type scale and the elevation triplets.
- **The plain kit** (`src/test/plain-kit/index.tsx`) renders the same model without style: a `<section
  aria-label={title}>` with a Back `<button>`, an `<input type="search">`, a `<nav>` of section buttons with
  `aria-current="page"`, then either the page (`<h1>`, its description, the notice as a `<p role="status">`, each row
  a `role="group"` labelled by its label with its description and `<mark>`s, its inputs `disabled` when read-only)
  or the "nothing matches" heading; its `Frame` draws `settings` in place of the panels with
  the panels `hidden`. `app/kit-swap.test.tsx` mounts both kits on the same model.

### The tokens (`themes/modern/tokens/`, `base/typography.css`)

Primitives added to `primitive.css` (written as `rgba()`, the form `test/contrast.ts` parses):

| Token                    | Value                         | Token                    | Value                         |
| ------------------------ | ----------------------------- | ------------------------ | ----------------------------- |
| `--p-white-a0`           | `rgba(255, 255, 255, 0)`      | `--p-iris-500-a30`       | `rgba(124, 140, 255, 0.3)`    |
| `--p-white-a3`           | `rgba(255, 255, 255, 0.03)`   | `--p-iris-200-a45`       | `rgba(154, 166, 255, 0.45)`   |
| `--p-white-a3-5`         | `rgba(255, 255, 255, 0.035)`  | `--p-iris-500-a45`       | `rgba(124, 140, 255, 0.45)`   |
| `--p-black-a55`          | `rgba(0, 0, 0, 0.55)`         | `--p-iris-600-a35`       | `rgba(84, 101, 235, 0.35)`    |
| `--p-black-a60`          | `rgba(0, 0, 0, 0.6)`          | `--p-iris-400-a14`       | `rgba(139, 152, 255, 0.14)`   |
| `--p-graphite-700-a0`    | `rgba(49, 55, 65, 0)`         | `--p-iris-400-a45`       | `rgba(139, 152, 255, 0.45)`   |
| `--p-amber-400-a32`      | `rgba(245, 181, 68, 0.32)`    | `--p-red-400-a30`        | `rgba(255, 107, 112, 0.3)`    |
| `--p-iris-200-a0`        | `rgba(154, 166, 255, 0)`      | `--p-red-400-a45`        | `rgba(255, 107, 112, 0.45)`   |
| `--p-iris-200-a25`       | `rgba(154, 166, 255, 0.25)`   | `--p-amber-400-tint`     | `#342d21`                     |

Semantic tokens in `semantic.css` (new, or changed where marked):

```css
--surface-sidebar: linear-gradient(180deg, var(--p-graphite-1000), var(--p-graphite-950));
--surface-raised-sheen: linear-gradient(180deg, var(--p-white-a3-5), var(--p-white-a0) 48%);
--surface-tile: linear-gradient(180deg, var(--p-graphite-875), var(--p-graphite-900));
--surface-row-hover: var(--p-white-a3);
--surface-scrim: var(--p-black-a55);                                   /* changed: a50 -> a55 */
--border-solid: var(--p-graphite-700);
--border-divider: var(--p-graphite-800);
--tile-border: var(--p-graphite-750);
--tile-border-hover: var(--p-graphite-650);
--separator-line: linear-gradient(90deg, var(--p-graphite-700), var(--p-graphite-700-a0));
--separator-line-centred: linear-gradient(90deg, var(--p-graphite-700-a0), var(--p-graphite-700), var(--p-graphite-700-a0));
--separator-line-vertical: linear-gradient(180deg, var(--p-graphite-700-a0), var(--p-graphite-700), var(--p-graphite-700-a0));
--accent-fill-top: var(--p-iris-600);
--accent-fill-bottom: var(--p-iris-700);
--accent-fill: linear-gradient(180deg, var(--accent-fill-top), var(--accent-fill-bottom));   /* changed: named stops */
--accent-sheen: linear-gradient(115deg, var(--p-iris-200-a0) 45%, var(--p-iris-200-a45) 100%), var(--accent-fill);
--accent-sheen-shadow: inset 0 0 0 1px var(--p-iris-200-a25), 0 4px 14px var(--p-iris-600-a35);
--accent-chip: var(--p-iris-400-a14);
--glow-accent: 0 0 0 1px var(--p-iris-500-a45), 0 0 20px var(--p-iris-500-a30);
--glow-danger: 0 0 0 1px var(--p-red-400-a45), 0 0 20px var(--p-red-400-a30);
--menu-item-active: var(--p-iris-700);
--menu-item-active-text: var(--text-on-accent);
--danger-fill-top: var(--p-red-600);
--danger-fill-bottom: var(--p-red-700);
--danger-fill: linear-gradient(180deg, var(--danger-fill-top), var(--danger-fill-bottom));
--notice-warning-surface: var(--p-amber-400-tint);
--notice-warning-border: var(--p-amber-400-a32);
--notice-warning-icon: var(--p-amber-400);
--focus-ring: 0 0 0 2px var(--surface-window), 0 0 0 4px var(--accent-text), 0 0 16px 2px var(--p-iris-400-a45);
--elevation-1-surface: var(--surface-raised);
--elevation-1-border: var(--border-subtle);
--elevation-1-shadow: inset 0 1px 0 var(--p-white-a4);
--elevation-2-surface: var(--surface-raised);
--elevation-2-border: var(--border-strong);              /* the reference project: --border-default */
--elevation-2-shadow: inset 0 1px 0 var(--p-white-a4), 0 8px 24px -8px var(--p-black-a50);
--elevation-3-surface: var(--surface-overlay);
--elevation-3-border: var(--border-strong);
--elevation-3-shadow: inset 0 1px 0 var(--p-white-a4), 0 24px 64px -16px var(--p-black-a70), 0 0 0 1px var(--p-black-a60);
--list-row-hover: var(--surface-row-hover);                            /* changed: was --surface-hover */
--list-cursor-glow: 0 0 12px -2px var(--p-iris-500-a30);
```

`--surface-danger` and `--elevation-1..3` are removed (components read `--danger-fill` and the triplets).

Scales (`semantic.css`; the names keep plan 003's rule `--space-N` = N × 4 px, with half steps):

- **Space**: as today `--space-1..8`, plus `--space-0-5: 2px`, `--space-1-5: 6px`, `--space-3-5: 14px`,
  `--space-10: 40px`, `--space-12: 48px`.
- **Radius**: as today `--radius-1..6` (2, 3, 4, 6, 10, 14), plus `--radius-7: 18px`, `--radius-8: 20px`,
  `--radius-pill: 9999px`.
- **Sizes**: as today, plus `--size-control: 28px`, `--size-control-small: 24px`, `--size-search-field: 32px`,
  `--size-settings-sidebar: 220px`, `--size-settings-page: 760px`, `--size-switch-width: 30px`,
  `--size-switch-height: 18px`, `--size-switch-thumb: 14px`, `--size-switch-travel: 12px`,
  `--size-accent-edge: 2px` (the current section's edge, the selected entry's bar).

Typography (`base/typography.css`; `--font-size-1..5` removed, every component moved to the scale):

| Step          | `-size` | `-line` | `-weight` | `-tracking` | Used by                                             |
| ------------- | ------- | ------- | --------- | ----------- | --------------------------------------------------- |
| `label`       | 11px    | 14px    | 600       | 0.06em      | column header, the "Modules" heading (upper case)   |
| `caption`     | 11px    | 14px    | 500       | 0.01em      | title strip, free space, key caps, a section's count |
| `footnote`    | 12px    | 16px    | 400       | 0           | status line, descriptions, the hint, problems       |
| `body`        | 13px    | 18px    | 400       | 0           | rows, paths, sections, controls                     |
| `body-strong` | 13px    | 18px    | 600       | 0           | labels, the current folder, buttons                 |
| `callout`     | 15px    | 20px    | 500       | -0.005em    | a notice's title                                    |
| `title-3`     | 17px    | 22px    | 600       | -0.01em     | a dialog's title                                    |
| `title-2`     | 22px    | 28px    | 600       | -0.015em    | a settings page's title, "Nothing matches"          |

Names `--type-<step>-size`, `-line`, `-weight`, `-tracking`. `--font-sans: system-ui, -apple-system, 'Helvetica Neue',
sans-serif`; `--font-mono: ui-monospace, 'SF Mono', Menlo, monospace`. The theme root keeps 13 px, tabular figures,
and adds `-webkit-font-smoothing: antialiased` and `text-rendering: optimizelegibility`.

Motion (`motion.css`): as today `--duration-1..4` (80, 120, 200, 320 ms) and `--ease-standard`, plus
`--duration-5: 480ms`, `--ease-enter: cubic-bezier(0, 0, 0.2, 1)`, `--ease-exit: cubic-bezier(0.4, 0, 1, 1)`,
`--ease-settle: cubic-bezier(0.34, 1.36, 0.64, 1)`, `--scale-press: 0.97`, `--distance-1: 4px`, `--distance-2: 8px`,
`--distance-3: 16px`. Under `prefers-reduced-motion: reduce`: every duration `0ms`, `--scale-press: 1`, every
distance `0px`.

Under `prefers-contrast: more` (added to today's block): `--glow-accent`, `--glow-danger`, `--accent-sheen-shadow` and
`--list-cursor-glow` `none` (the four glow tokens; there is no `--accent-glow`); `--focus-ring` without its halo;
`--tile-border: var(--border-control)`; `--elevation-1-shadow`,
`--elevation-2-shadow`, `--elevation-3-shadow` without their top highlight; `--notice-warning-border:
var(--p-amber-400)`.

### How the components use them

| Element                       | Surface                                                     | Border / shadow                                        |
| ----------------------------- | ----------------------------------------------------------- | ------------------------------------------------------ |
| title strip, settings sidebar | `--surface-sidebar`                                         | `--separator-line-centred` under the strip; `--border-divider` right of the sidebar |
| panel (inactive)              | `--surface-raised-sheen`, `--list-surface-inactive`         | `--elevation-1-border`, `--elevation-1-shadow`, `--radius-5` |
| panel (active)                | `--surface-raised-sheen`, `--list-surface`                  | `--elevation-2-border`, `--elevation-2-shadow`         |
| zone tabs                     | track `--surface-window`; segment `--surface-tile`          | track `--border-subtle`; segment `--border-default`, `--elevation-1-shadow` |
| cursor (active panel)         | `--list-cursor-fill`                                        | inset 1 px `--list-cursor-edge`, `--radius-3`; `--list-cursor-glow` on a pseudo-element |
| setting panel                 | `--surface-raised-sheen`, `--elevation-1-surface`           | `--elevation-1-border`, `--elevation-1-shadow`, `--radius-5`; rows split by `--border-divider` |
| current section               | `--surface-pressed`                                         | inset `--size-accent-edge` `--accent-text` on the left, `--radius-4` |
| segmented control             | track `--surface-window`; segment `--surface-pressed`       | track `--border-subtle`; segment `--border-default`, `--elevation-1-shadow`; slides with `--ease-settle` |
| switch                        | `--surface-pressed`; on: `--accent-fill` faded in           | `--border-control`; on: `--glow-accent` on a pseudo-element at 0.6 |
| search field                  | `--surface-window`                                          | `--border-control`; a query: `--accent-fill-top`; focus: `--focus-ring` |
| `<mark>`                      | `--menu-item-active`, text `--menu-item-active-text`        | `--radius-2`                                           |
| primary button                | `--accent-sheen`                                            | `--accent-sheen-shadow`; hover `--glow-accent` (pseudo-element) |
| secondary / ghost button      | `--surface-raised-sheen`, `--surface-raised` / none         | `--border-default`, hover `--border-strong` / none     |
| danger button                 | `--danger-fill`                                             | inset 0 1px 0 `--border-strong`; never glows           |
| notice                        | `--notice-warning-surface`                                  | `--notice-warning-border`, icon `--notice-warning-icon`, `--radius-5` |
| dialog                        | `--surface-raised-sheen`, `--elevation-3-surface`           | `--elevation-3-border`, `--elevation-3-shadow`, `--radius-6` |
| divider                       | `--separator-line-vertical`; hover, drag, focus: `--accent-text` | `--glow-accent` on a pseudo-element faded in       |

Every glow token (`--glow-accent`, `--glow-danger`, `--accent-sheen-shadow`, `--list-cursor-glow`) is the only value
of its `box-shadow`, and a glow that fades (the cursor, the divider, the primary button's hover, the switch) sits on a
pseudo-element faded by `opacity`: under `prefers-contrast: more` a glow token is `none`, and `none` inside a list of
shadows makes the whole declaration invalid. No tertiary text is drawn on `--surface-pressed` (the segmented
control's segment, the current section, a pressed icon button use primary or secondary text): that pair is 4.48:1.

### The checks

- `test/contrast.ts` and `tokens/contrast.test.ts`: `colours()` reads `linear-gradient()` and `radial-gradient()` with
  a leading angle, shape or position and `%` stop positions, and a layered value (`<gradient>, var(--fill)`) by
  compositing each top-layer stop over the bottom fill. New pairs (text 4.5:1; marks 3:1):
  - text: `--text-primary`, `--text-secondary`, `--text-tertiary` on `--surface-sidebar`, `--surface-tile`, and on
    `--surface-raised-sheen` over `--surface-raised` and over `--surface-overlay`; `--text-primary` and
    `--text-secondary` on `--surface-pressed` (no tertiary text is drawn there); the list's texts (`listTexts`) on
    `--list-row-hover` over `--list-surface`; `--accent-text` on `--surface-overlay` and `--surface-sidebar`;
    `--text-on-accent` on `--accent-fill` and `--danger-fill` (the accent sheen is a highlight over `--accent-fill`,
    never measured as a text background);
    `--menu-item-active-text` on `--menu-item-active`; `--text-primary` and `--text-secondary` on
    `--notice-warning-surface`; `--text-danger` on `--surface-raised-sheen` over `--surface-raised`;
  - marks: `--border-control` on `--surface-window`; `--accent-text` on `--surface-sidebar`; `--notice-warning-icon`
    on `--notice-warning-surface`; `--text-on-accent` on `--accent-fill` (the switch's thumb on); `--text-secondary`
    on `--surface-pressed` (its thumb off).
- `tokens/usage.test.ts`: the pinned scales follow the new tables; the "no raw length but the hairline" rule stays.
  The spacing test replaces "spacing is on a 4 px grid": it reads every `--space-<N>` the kit defines, takes `N` with
  `-5` as a half (`0-5` = 0.5, `1-5` = 1.5, `3-5` = 3.5), and checks each value is exactly N × 4 px — so the half steps
  2, 6 and 14 px pass and nothing else off the grid does; it also checks the list of names is exactly 0-5, 1, 1-5, 2,
  3, 3-5, 4, 5, 6, 7, 8, 10, 12.
- `src/test/css-guard.test.ts`: unchanged; every new CSS file passes it.

### Tests (names; negative cases first)

- **core** `settings/mod.rs`: negative `a_core_key_without_a_section_has_no_section`; positive
  `a_module_setting_is_in_its_module_section`, `section_ids_are_general_panels_and_module_dot_id`,
  `section_texts_follow_the_convention`, `the_description_key_is_the_key_dot_description`. `settings/core_settings.rs`:
  positive `the_theme_and_the_locale_are_in_general`, `the_divider_is_in_panels`. `settings/schema.rs`: negative
  `rejects_a_core_setting_without_a_section`, `a_section_of_hidden_settings_only_is_not_listed`; positive
  `sections_list_the_core_then_the_modules_in_order`, `views_carry_the_section_and_the_description`. `module.rs`:
  negative `rejects_a_module_setting_in_a_core_section`; positive `required_keys_hold_each_settings_description`,
  `a_module_with_a_shown_setting_needs_its_name_and_description`, `a_module_without_settings_needs_no_name`.
  `command.rs`: negative `a_loaded_file_has_no_notice`; positive `a_broken_file_says_the_defaults_are_used`,
  `a_newer_or_unreadable_file_says_it_cannot_be_changed`. `texts.rs`: positive
  `english_holds_every_core_settings_description`.
- **engine** `settings.rs`: negative `a_read_only_file_is_sent_read_only_with_its_notice`; positive
  `the_view_lists_general_and_not_the_empty_panels`, `a_module_setting_brings_its_section_after_the_core`.
- **ui** `logic/settings-search.test.ts`: negative `a blank query finds nothing`, `a query that matches nothing keeps
  no section`, `the setting key is not searched`, `a section matching nothing is left out`, `a text whose lower case
  changes its length is not marked wrongly`; positive `upper or lower case does not matter`, `the query is trimmed`,
  `a description matches`, `every match is ranged`, `sections and settings keep the core's order`, `a section is kept
  by its title alone with no matching setting`, `markParts splits a text at its ranges`.
- **ui** `logic/use-settings.test.tsx`: negative `nothing until the settings are loaded`, `a hidden setting is not
  listed`, `a read-only file disables every control`, `choosing the value already chosen sends nothing`; positive
  `starts on the first section`, `opening a section shows its rows`, `a row carries its description and problem`,
  `a query keeps only the matching sections with their counts`, `a section listed by its title alone has a count of
  0 and shows all its rows`, `the page shows only the matching rows, marked`, `opening a section keeps the query`,
  `the current section moves to the first match when it no longer matches`, `clearing the query brings every section
  back`, `nothing matching gives no page and the heading`, `the notice carries the core's texts`.
- **ui** `themes/modern/settings-screen.test.tsx`: negative `Enter with no match changes nothing`, `a section without a
  match is not in the list while searching`, `Escape in a
  non-empty search clears it and keeps the screen`, `Escape inside an open select does not close the screen`, `a
  read-only page disables every control and shows the notice`; positive `the search field has the focus on open`,
  `the current section is marked aria-current and no other`, `ArrowDown and ArrowUp move between the sections and
  open them`, `Home and End open the first and the last section`, `Escape with an empty search closes`, `the Back
  button closes`, `Enter in the search focuses the first matching control`, `the matches are marked`, `a section
  shows its count of matching settings`, `the Modules heading shows only with a module section`.
  `settings-row.test.tsx`: negative `a problem is tied to the control by aria-describedby`; positive `a choice of
  three is segmented`, `a choice of four is a select`, `a toggle is a switch`, `the description describes the
  control`. `search-field.test.tsx`: negative `the clear button is not shown for an empty query`, `Enter on the clear
  button clears and opens nothing`; positive `typing calls onChange`, `Enter calls onEnter`.
  `frame` (in `modern.test.tsx`): negative `the panels are inert and hidden while the settings are shown`; positive
  `the gear shows pressed while the settings are open`. `notice.test.tsx`: positive `a notice has its title, text
  and icon`.
- **ui** tokens: `usage.test.ts` positive `every space is N × 4 px with -5 read as a half`, `the radii are 2, 3, 4, 6,
  10, 14, 18, 20 px and the pill`, `the type scale has its sizes and lines`, `reduced motion sets every duration to 0ms,
  the press scale to 1 and every distance to 0`; `contrast.test.ts` negative `a gradient stop that is not a colour fails
  with its text`; positive `a gradient with an angle and stop positions is read at each stop`, `a radial gradient is
  read at each stop`, `a layered fill composites its top layer over the bottom`, `every glow token (--glow-accent,
  --glow-danger, --accent-sheen-shadow, --list-cursor-glow) is none under prefers-contrast more`.
- **ui** `app/screen.test.tsx`: positive `the gear toggles the settings`, `the settings screen starts fresh on every
  opening`; `app/kit-swap.test.tsx`: the settings screen of both kits from one model.

### End to end (`app/ui/e2e/settings.spec.ts`, rewritten; the mocked core)

- negative: `keys typed while the settings are open send nothing`; `a search that matches nothing hides every section,
  says so, and Enter does nothing`; `Escape in a non-empty search clears it and the settings stay open`; `a read-only
  settings file disables every control, says why and sends no update_setting`; `a refused update_setting shows the
  core's text under the settings`.
- positive: `the gear opens the settings with the search focused`; `⌘, opens them`; `opened by ⌘,, Escape with an empty
  search closes them and the focus is back on the panel`; `opened by the gear, Escape closes them and the focus is back
  on the gear` (with the gear focused, `use-keymap` ignores `Enter` and `Space`, which press the gear; the arrows and
  `Tab` still reach the panels); `the Back button closes them`; `the panels come back as they were` (the huge folder
  scrolled to row 50 000 with its cursor: the same rows drawn, the same cursor, keys work again); `ArrowDown in the
  sections opens the module section`; `typing "LANG" keeps only General with the language row, "Lang" marked, and Enter
  focuses its control`; `clearing the search brings every section back`; `choosing a language sends update_setting
  core.ui.locale`; `the module's switch sends update_setting demo.flag`.
- screenshots (`settings.spec.ts/modern/`, WebKit and Chromium): `settings`, `settings-search` (the query "lang": the
  section list down to General with its count, the page filtered to the language row with the match marked),
  `settings-module`, `settings-read-only`. The e2e fixtures gain the sections, the descriptions, `readOnly`, `notice`,
  and a demo module section with `demo.flag` (the fixture's dictionary adds `demo.flag.description`, `demo.module.name`,
  `demo.module.description`).
- every other screenshot is taken again in the new look (`screens.spec.ts`, `demo.spec.ts`, `smoke.spec.ts`), plus
  `screens.spec.ts`: `the main window under increased contrast looks the same` (`main-window-contrast-more`).

### Mockups

`docs/mockups/0.2.0/`: `main-window.png`, `main-window-contrast-more.png`, `settings.png`, `settings-search.png`,
`settings-module.png`, `settings-read-only.png`, `empty-folder.png`, `failed-folder.png`, `loading.png`,
`huge-folder-middle.png`, `long-names.png`, `narrow-window.png`, `module-view.png` — the WebKit screenshots, 1200 ×
760 (the narrow window 900 × 600), UTC and `en-US`; a section `## 0.2.0` in `docs/mockups/README.md`.

### Docs changed by the plan

`docs/architecture/README.md` (the kit's `SettingsScreen`, the settings view's sections, descriptions and notice);
`docs/mockups/README.md`; ideas [Themes](../025-appearance/00-design.md) and
[Colour schemes for the file list](../025-appearance/00-design.md) (the depth tokens a theme or a scheme
sets) and [Hotkeys](../021-commands/00-design.md) (its settings get a section); `docs/testing.md` if the e2e list there
names the settings sheet.

### Dependencies

None. The search, the controls and the icons are the kit's own; no accessibility checker (agent's call 11).

### Plans (proposed; written after the design is approved)

| #   | Plan                                    | Depends on | What                                                                     |
| --- | --------------------------------------- | ---------- | ------------------------------------------------------------------------ |
| 01  | The depth tokens and their checks       | —          | primitives, semantic tokens, scales, type, motion, contrast parser, tests |
| 02  | Sections and descriptions in the core   | —          | core, engine, texts, bindings, the UI's fixtures and state               |
| 03  | The controls                            | 01         | buttons, segmented control, switch, select, search field, notice, icons  |
| 04  | The window in the new look              | 01, 03     | title strip, panels, rows, divider, action bar, notice line, dialogs     |
| 05  | The settings screen                     | 02, 03, 04 | the search, the model, the kit's screen, the frame, the plain kit, app   |
| 06  | End to end, mockups and docs            | 01–05      | e2e, screenshots, mockups 0.2.0, docs, conclusions                       |

Plans 01 and 02 touch different files and may run side by side; 04 and 05 both change `frame.tsx` and run one after
the other.

## Open questions

None left. Open question 1 (the search in the UI) was answered by the user on 2026-12-06 (decision 5).

## Decisions

The user's decisions of 2026-12-06 (translated):

1. **The reference project's code may be taken** for the look and the settings screen: it is the user's own project.
   Its code is adapted to this app's contract, tokens and guards (no raw lengths, no `color-mix()`, the `rgba()` form);
   the repository still never names it.
2. **The settings become a full-window section** like the reference project's: a search field, a sidebar of sections,
   pages of panels of rows (label, description, control on the right); opened by the gear and `⌘,`, closed by a Back
   button or `Escape` (when the search is empty); the panels come back as they were and the focus returns to the
   gear. A restyled sheet over the panels was rejected because the settings will grow (themes, list colour schemes,
   hotkeys, modules).
3. **The main window keeps its palette** and gains the reference project's depth: the sheen on raised fills, elevation
   levels, card and tile surfaces, the accent sheen and glow used sparingly, the focus ring with a glow, fading
   separators, sidebar-style surfaces, the full type scale, and the controls restyled as there (the segmented control
   as a recessed track with a raised segment, the switch, the buttons), applied to the title strip, the panels (tabs,
   path, header, rows, cursor, status), the divider and the dialogs.
4. **A detailed plan first**, nothing implemented until it is approved.
5. **Search in the UI** (answering open question 1): "For example, we type 'Select' — in the search menu only the
   sections that have something about 'select' remain (upper or lower case does not matter), and what is found is
   highlighted." So the search is a pure function in `app/ui/src/logic/` over the core's translated texts
   (case-insensitive substring, the query trimmed); while a query is active the section list shows only the sections
   with a match, each with its count of matching settings, the others hidden; the page shows the matching rows with
   the found text in a `<mark>`; clearing the query or `Escape` brings every section back.

6. **The design is approved** as written, with its agent's calls; the plan is split into plans and steps, and nothing
   is implemented until the user starts it.

## Agent's calls (to check)

1. **Number and name**: 008, "The reference look and the settings screen", folder `008-depth-and-settings` to match
   its branch `feat/008-depth-and-settings`. Cost if wrong: a rename.
2. **Priority: first, before 004**: the user asked for it now, and every later plan's screens (the sandbox banner,
   the dialogs of 006, the sorting headers of 007) are then drawn once in the new look. The row is listed with the
   drafts until approved, as `docs/plans/README.md` asks, and moves above 004 when approved. Cost if wrong: 004–007's
   UI steps are restyled again later.
3. **Version 0.2.0 and new mockups in `docs/mockups/0.2.0/`**; the 0.1.0 mockups stay as plan 003's record. The app's
   own version number is not changed by this plan (that belongs to a release). Cost if wrong: the folder is renamed.
4. **The core sends each setting's section and description and the ordered list of sections** (`SettingsView.sections`,
   new `Text` keys in the core's dictionary and in a module's), as `CLAUDE.md` asks; unlike the reference project,
   whose UI holds the section list. Cost if wrong: a few fields and keys too many.
5. **Search as a pure function in `app/ui/src/logic/`** over the translated section titles, labels and descriptions;
   option labels are not searched; no ranking. Confirmed by the user (decision 5). Cost if wrong: a core command
   and a dictionary on the core's side.
6. **The sections now**: General (the theme, the language); Panels exists for the hidden divider and is not listed
   while it has no shown setting; one section per module that declares a shown setting, after the core's, under a
   "Modules" heading; an empty section is never listed. Cost if wrong: one enum variant.
7. **The settings file's notice is kept and finally drawn**, with the core's texts; a read-only file disables every
   control, a broken one stays editable. Cost if wrong: a notice that says too much.
8. **Reduced motion keeps 0 ms** (the repository's rule and its test), not the reference project's short fades; the
   press scale and the distances go to none as well. Cost if wrong: one token block.
9. **New size and space tokens instead of relaxing the "no raw length" guard**: every length of the reference
   project's settings becomes a token (`--size-settings-sidebar`, `--space-3-5`, …); the `--space-N` = N × 4 px rule
   gains half steps. Cost if wrong: a few more tokens than needed.
10. **The contrast test's parser grows** to read angled, positioned and radial gradients and layered fills, so the
    new surfaces are checked rather than left out. Cost if wrong: a test helper a little larger.
11. **No new dependency**: no accessibility checker now (the deferred [UI gallery](../../deferred/ui-gallery.md) is
    not due); the roles, names and `aria-*` are asserted by the unit and e2e tests. Cost if wrong: a defect an
    automatic checker would have caught.
12. **The panels stay mounted, `inert` and hidden while the settings show**; the notice and operation lines stay
    visible under the settings. Cost if wrong: a panel redrawn from the core's state on return, scrolled to its
    cursor instead of where it was.
13. **Keys**: `↑`/`↓` and `Home`/`End` in the section list move and open at once (one Tab stop for the list); `Enter`
    in the search focuses the first matching control; `Escape` clears a query, then closes. Cost if wrong: a key
    binding.
14. **Each opening starts fresh**: the first section, an empty search, the focus in the search field. Cost if wrong:
    a remembered section in UI state.
15. **The title strip stays 40 px** (the traffic lights are placed for it); the gear becomes a toggle shown pressed
    while the settings are open; the Back button sits at the top of the settings sidebar. Cost if wrong: a CSS change.
16. **The zone tabs take the segmented control's look** (a recessed track, the panel's zone raised), and the cursor of
    the active panel the accent edge and a soft glow; the active panel rises one elevation level and takes no accent;
    `--elevation-2-border` is `--border-strong` (the reference project has `--border-default`), so the active panel's
    border and level 2 are one token.
    Cost if wrong: a CSS change.
17. **The type scale replaces `--font-size-1..5`** and the elevation triplets replace `--elevation-1..3`; the old
    names are removed rather than kept as aliases. Cost if wrong: aliases added back.
18. **No noise texture and no vibrancy**: text over a texture costs contrast in a dense list, and vibrancy needs a
    transparent window (plan 003, call 11). Cost if wrong: a later small change.
19. **The plain kit renders the whole model unstyled** (Back, search, sections, the filtered page with its marks,
    notice, disabled inputs), so the contract is proven by two kits. Cost if wrong: a test kit a little larger.
20. **No Reset per row and no "reset all"**: the core would need to send each default; they come with the plan that
    first needs them. Cost if wrong: a field added later.
21. **The filtered page, not a results page**: while a query is active the page is the current section's page with
    only its matching rows; matches in other sections are reached through the (filtered) section list. Chosen over all
    matching sections' rows grouped on one page: one page model serves both states, and the counts in the list say
    where else to look. Cost if wrong: a grouped page instead, from the same `searchSettings` output.
22. **Opening a section while a query is active** shows that section's matching rows and keeps the query; a section
    whose title matches is listed and shows all its rows, but its count counts settings only (shown as no count when
    0); there is no count heading, only "Nothing matches “x”" when nothing does, so no wording can be untrue. Cost if
    wrong: a heading added back.
23. **The focus on close goes back to what had it before the screen opened**: the panel's list when `⌘,` opened it,
    the gear when a click did (plan 003 already focuses the gear on a click). Cost if wrong: a focus target.
24. **The zone tabs and the segmented control are two components with one look**: `ZoneTabs` stays a `tablist` (a zone
    with an icon and a name, no sliding segment), `Segmented` a `radiogroup` with the sliding segment; both use the
    `mk-track` and `mk-track-segment` classes of `controls.css`. Cost if wrong: one component with a variant prop.
25. **No card surface**: no element of this plan uses the reference project's radial card light, so `--surface-card`,
    `--p-night-800` and their contrast pairs are not added; `--accent-glow` is not added either (nothing reads it), so
    under increased contrast the glow test checks exactly the four glow tokens. Cost if wrong: two tokens added later.
