# 003 — The modern theme and the two-panel window: design

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** ui, app, core, engine, system, docs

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
- The other themes (idea [Themes](../../ideas/themes.md)) and the keymap module (idea
  [Hotkeys](../../ideas/hotkeys.md)): this plan binds the few keys it needs in the core's default keymap.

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

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04 (the recommended ones, and one addition on plan 004):

1. **Real folders, read only**: the look is judged on real names and sizes; nothing is written.
2. **The action bar is drawn in the modern theme too**, as a quiet row of key captions and names.
3. **Settings are a screen over the panels** (a sheet), as the reference project shows its settings.
4. **The zone tabs and the free space at the top of each panel**, the path under them; no drop-down of disks and no
   folder tabs (added after the approval).

## Agent's calls (to check)

1. Both panels start in the home folder.
2. Columns: Name, Extension, Size, Date; folders show `<DIR>`-style text in the Size column only in the classic
   themes, an empty cell in the modern one.
3. Hidden files shown, dimmed; a setting to hide them comes with the settings plan.
4. The divider's position is kept between launches by the store.
