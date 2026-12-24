# 025 — Appearance: themes, colour schemes, file colours, view modes: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, engine, store, macos, system,
app, ui, testing, sandbox, docs

**Updated:** 2026-12-08 — icons by groups of extensions, tinted by the theme.

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits;
secondary things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user,
2026-12-07).

It takes up three ideas:

- **Themes**: once the app is more or less stable, the user wants it to wear the look of the two-panel file managers
  it grows from — a theme in the style of the DOS text-mode two-panel manager, one in the style of the classic Windows
  two-panel manager, and the app's own modern theme; changing the style tokens is not enough, the components
  themselves may change (the user, 2026-12-04).
- **Colour schemes of the file list**: beyond the window's themes, the panels' lists take colour schemes like those of
  the popular code editors — a calm dark one with soft "islands" of surfaces, a well-known dark scheme of purples and
  pinks, and others (the user, 2026-12-04).
- **View modes**: more ways to see a folder than the list of plan [003](../003-base-ui/readme.md) — a tree and tiles
  (the user, 2026-12-04).

## Goals

1. **The section Appearance** on the settings screen (plan [008](../008-depth-and-settings/readme.md)): the theme
   (moved from General), the appearance (dark, light, as the system), the list's colour scheme, the text size, the
   list's font, the density, how extensions show, the icons, and the panels' behaviour.
2. **Colour schemes of the file list**: a second layer of theming under the kit; a scheme sets only the file area's
   tokens; the user picks the window's theme and the list's scheme apart, or a theme brings its default scheme.
3. **Files coloured by rules**: by kind (folders, hidden, executables, links, archives, pictures, audio, video,
   documents, code), by mask, by age, by size; the shipped rules and the user's own.
4. **Icons**: the kit's own icons by kind (built), the system's icons of each file, or none. **By extension** (the
   user, 2026-12-08): the kit's set has an icon per group of extensions (pictures, video, audio, archives, disk
   images, code, documents, spreadsheets, presentations, fonts, executables, text), tinted by the theme's colours; the
   user changes a group's colour in the colour scheme and moves an extension to another group.
5. **View modes per panel** (per tab with plan [011](../011-folder-tabs/readme.md)): list, tree, tiles with
   thumbnails; switched by a key and from the panel's header.
6. **Two more themes**, each a full kit over the one logic: the text-mode theme and the classic desktop theme,
   designed anew, never copied ([`../../restrictions/repository.md`](../../restrictions/repository.md), "Clean room").

## Non-goals

- Columns and their choice: plan [018](../018-properties-and-columns/readme.md). Sorting: plan
  [007](../007-sorting-tabs/readme.md). Hidden files: plan [010](../010-navigation/readme.md).
- Keys, presets, the menus and the button bar: plan [021](../021-commands/readme.md). The interface's languages stay
  the idea [More languages](../../ideas/more-languages.md).
- The editor's own colours: plan [014](../014-editor-and-text-compare/readme.md) reads the same schemes, so code and
  files look alike.

## Design

### What is built already

Plans [002](../002-base-architecture/readme.md), [003](../003-base-ui/readme.md) and
[008](../008-depth-and-settings/readme.md) give: the kit contract (`kit/contract.ts`) and the lazy `THEME_LOADERS`,
so a theme is switched at runtime by `core.ui.theme` and `ThemeChanged`, with a fallback to `modern` and a notice; the
modern kit's tokens in layers (`primitive.css` the only colours, `semantic.css` with the `--list-*` group, the depth:
`--surface-raised-sheen`, `--accent-sheen`, the elevation triplets `--elevation-N-surface`, `-border`, `-shadow`, the
sidebar and tile surfaces, the fading separators `--separator-line*`, the glows `--glow-*`, `none` under increased
contrast; `motion.css`, `base/typography.css`); the contrast, token-use and CSS-baseline tests; the plain kit and the
kit-swap test; the settings screen with sections, descriptions and its search; `EntryView.hidden` drawn by `data-hidden`.

### The settings (the core's, section `Appearance`)

| Key                         | Kind                                         | Default    |
| --------------------------- | -------------------------------------------- | ---------- |
| `core.ui.theme`             | choice: `modern`, `text-mode`, `classic`     | `modern`   |
| `core.ui.appearance`        | choice: `system`, `dark`, `light`            | `system`   |
| `core.ui.list-scheme`       | choice: `theme` (the theme's own), shipped   | `theme`    |
| `core.ui.text-size`         | number 11–18 (px)                            | 13         |
| `core.ui.list-font`         | choice: `system`, `monospace`                | `system`   |
| `core.ui.density`           | choice: `compact`, `regular`, `roomy`        | `regular`  |
| `core.ui.icons`             | choice: `kit`, `system`, `none`              | `kit`      |
| `core.panels.extensions`    | choice: `column`, `with-name`                | `column`   |
| `core.panels.open-on`       | choice: `double-click`, `single-click`       | `double-…` |
| `core.ui.show-path-bar`, `core.ui.show-status`, `core.ui.show-action-bar` | toggles | on |

- A text size and a density reach the virtual list: the row height becomes a value of the kit computed from the two
  (`ROW_HEIGHT` turns into a function the test checks against the tokens), so the row window stays exact.
- The settings screen draws a `Number` setting as a stepper (built by plan 013, step 02/04). `⌘+` and `⌘−` change the
  text size (in tiles, the tile size).
- Fonts are the system's only, never downloaded ([`../../restrictions/privacy.md`](../../restrictions/privacy.md)).

### Colour schemes of the file list

- **A scheme is a CSS file of `--list-*` tokens**: the surfaces (`--list-surface`, `--list-surface-inactive`), the
  texts, the hover (`--list-row-hover`), the row line and stripe (`--list-row-line`, `--list-row-stripe`), the cursor
  (`--list-cursor-fill`, `-edge`, `-inactive-edge`, `--list-cursor-glow`), the selection (`--list-selected-text`,
  `--list-selected-mark`) and the new tints (`--list-tint-<slot>`). It leaves the window's depth to the theme. The
  kit loads it under `[data-list-scheme='<name>']`; colours only in the scheme's own primitive block.
- **Shipped**: each theme's own; "Islands", calm and dark with soft islands of surfaces; "Orchid", a dark scheme of
  purples and pinks; "Paper", light; "High contrast". Each is designed by us in the spirit of the editors' schemes,
  never a copy of a product's; a scheme published under a permissive licence may be adopted as it is, with its licence
  and credit recorded ([`../../restrictions/dependencies.md`](../../restrictions/dependencies.md)).
- **The light appearance**: the modern kit gains a light primitive set; `system` follows `prefers-color-scheme`.
- **Checked like the themes**: the contrast test runs per scheme and appearance over every text pair, each tint on
  the list's surface, the stripe and the cursor; a selected entry is marked by more than a colour.

### File colours by rules (the core decides)

```rust
pub enum Tint { Folder, Hidden, Executable, Link, Archive, Picture, Audio, Video, Document, Code, Custom(u8) } // 1..=8
pub struct ColourRule { pub when: RuleMatch, pub tint: Tint }
pub enum RuleMatch { Kind(EntryKind), Mask(NamePattern), OlderThan { days: u32 }, NewerThan { days: u32 },
                     LargerThan(ByteSize), Hidden, Executable }
// EntryView gains `tint: Option<Tint>`; the first rule that matches wins
```

- The shipped rules sort extensions into the slots; the user's rules come first, kept by the store in
  `colour-rules.json` (a broken file kept aside, the shipped rules used). The settings screen gets a page for them
  (the kit contract's `ColourRulesEditor`): add, reorder, remove, a rule's match and its tint; commands
  `set_colour_rules`. Age is measured against the `Clock` port, so tests are deterministic. `NamePattern` is the core's one pattern language (plan 012).
  A Finder tag as a match comes with plan 018's tags.

### Icons and thumbnails

- **`commander-macos`** is created here if no plan before has: `mod ffi` alone holds `unsafe`, one call per block,
  each with `// SAFETY:`; it asks macOS for a file's icon and for a thumbnail (the system's thumbnail service) as PNG
  bytes. Behind ports of `commander-core`: `Icons` and `Thumbnails`, with fakes in `commander-testing`.
- **The cache** lives in the data folder (`commander-store`, `thumbnails/`, keyed by path, size and date, capped at
  256 MiB, oldest out first); nothing is ever sent anywhere. The UI gets an image by an id through one command
  (`get_image { id }`, bytes), never a file path, so the Content Security Policy stays `default-src 'self'`.

### Icons by extension (2026-12-08)

- **The group is the core's**: `FileGroup` in `commander-core` (one value per group above, `Other` for the rest),
  decided from the extension by a shipped table, the user's moves on top (`icon-groups.json` in the store, a broken
  file falling back to the table). The same groups serve the colour rules by kind of goal 3. `EntryView` carries the
  group; the UI never reads an extension to pick an icon.
- **The kit draws**: one monochrome SVG per group in each kit, coloured from a token per group (`--icon-pictures`,
  …) that every colour scheme sets; the user's colour for a group overrides the scheme's token. Each group's colour
  passes the contrast test against the list's background, and the icon's shape, not its colour, tells the groups
  apart.
- **In the section Appearance**: the groups with their colour (a colour field) and their extensions (a list to which an
  extension is added or from which it is moved), and "Reset to the scheme's".

### View modes

- **The mode is the panel's state in the core** (per tab with plan 011, kept by its session): `ViewMode { List, Tree,
  Tiles { size: Small | Medium | Large } }`; command `set_view_mode { panel, mode }`; the contract gets a component
  per mode, so every kit draws every mode (the text-mode kit draws tiles as a grid of names).
- **Tree**: the listing is flattened by the engine — `EntryView` gains `depth` and `expanded`; `expand { panel, entry
  }`, `collapse`; `→` unfolds, `←` folds or goes to the parent row. Folders unfold lazily, each read on a worker as
  any listing; files and folders both shown. The cursor, the selection and the operations work across the levels:
  `check_listed` learns entries of unfolded subfolders. A folder deep in the tree whose reading fails shows the
  source's text in its place; the rest stays.
- **Tiles**: a grid on the same virtual list (the row window counts rows of tiles); thumbnails for pictures, videos
  and documents, asked for the visible ones first, cancelled when they leave the window.

### The two new themes

- **Text-mode**: a character grid in the system's monospace font, box-drawing frames, a bar of function keys at the
  bottom drawn from the core's keymap, its own frame; its default list scheme is its own blue one.
- **Classic desktop**: a window with a toolbar, a drive row and flat panels in its own palette.
- Each sets the depth tokens or draws flat, and passes the same contrast test. Choosing a theme never changes keys;
  when plan 021's presets exist, the theme may offer its preset once, and the user decides.

### Testing

- **Negatives first**: a scheme or theme name not shipped (the default, the problem reported); a text size out of
  range; a broken `colour-rules.json`; a rule with an empty mask; an icon or thumbnail the system cannot make (the
  kit's icon instead); a tree folder that cannot be read; collapsing a folder that holds the cursor (the cursor goes
  to it); an operation on a tree's selection spanning a folder and its child (refused as plan 005 refuses).
- **Positive**: the rules as pure tables on a `FakeClock`; the tree's flattening on fixture trees; every kit through
  the kit-swap test; contrast per scheme, appearance and theme.
- **Sandbox** (plan [004](../004-sandbox/readme.md)): `fixtures/sandboxes/view-modes.toml` and
  `file-colours.toml` (in `CORE_FEATURES`), negatives first.
- **e2e and mockups**: every theme × appearance × mode × scheme screen, the 100 000-entry folder in tree and tiles,
  measured as in plan 003.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **A theme switches at runtime**, as plans 002 and 003 already built.
2. **A theme never brings its own keymap**; with plan 021's presets it may offer one, once, and the user decides.
3. **A theme brings a default list scheme**, and the user may pick another apart from the theme.
4. **The view mode is kept per panel** (per tab with plan 011), not per folder.
5. **Three tile sizes**, small, medium and large, switched by `⌘+` and `⌘−` in tiles.
6. **The tree shows files and folders**, folders unfolding in place.
7. **Thumbnails and icons are made by macOS** and cached in the data folder.
8. **A light appearance** for the modern kit, following the system by default.
9. **Hidden files go to plan 010**, with the other filters of what a panel lists.

The user's answers of 2026-12-08:

10. **Icons by groups of extensions, tinted by the theme**: one set of the kit's icons per group, coloured by the
    scheme; the user changes a group's colour and an extension's group; no icon of the user's own.

## Agent's calls (to check)

1. The theme setting moves from General to the new section Appearance.
2. Fonts: the system's and its monospace only; any installed family is a later idea.
3. Extensions are never hidden, only shown in a column or with the name, so a file's real kind stays visible.
4. The shipped scheme names "Islands", "Orchid", "Paper", "High contrast".
5. User rules come before the shipped ones; the first match wins.
6. The thumbnail cache is capped at 256 MiB, oldest out first.
7. The images reach the UI by an id through one command, never by a file URL.
8. A separate folder-tree pane beside the list is left out; the tree mode serves it.
9. The icon groups and the colour rules by kind are one `FileGroup` of the core.
