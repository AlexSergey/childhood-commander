# 013/05/02a — JSON and XML as trees, part A: JSON

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, app, ui, docs

A JSON file opens as a tree whose branches fold, with search. The design: [`../00-design.md`](../00-design.md), "The
view" (`TreeBody`), "`commander-content`" ("Trees"), "Limits"; agent's call 7.

**After this step** F3 on `package.json` shows a tree; a file that is not valid is shown as text with the line of the
fault; a file made to exhaust the memory or the stack is refused at a fixed limit. An XML file is still text (part B).

## Consumes

- 03/05: `whole_text`. 01/03: `Session.work`. 05/01: `STRUCTURED_LIMIT`, `window`, `find_row`, `fall_back`,
  `core.viewer.note.too-large` and its `limit` keys, the cut of a text sent, `ViewerPlace::Row`.
- 01/02: `FileKind::Json`. 01/03: `ViewerMode::Tree`, `core.viewer.mode.tree`, `Session`. 03/03: `Finder::{text,
marks}`, `FindView`, `kit.FindBar`. 03/04: `Copy`, `CopyWhat`, `COPY_LIMIT`.
- As built: `CancelToken`, `visibleRange`, `proptest`, `serde_json`.

## Files

- `Cargo.lock`, `crates/content/{Cargo.toml,src/lib.rs}`; `crates/content/src/tree.rs`, `tree/tests.rs`,
  `json.rs`, `json/tests.rs` (new).
- `crates/core/src/{lib,texts}.rs`, `viewer/{request,view}.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer/tree.rs` (new), `viewer/{session,worker,find,copy}.rs`;
  `crates/engine/tests/it/viewer_tree.rs` (new), `main.rs`.
- `app/tauri/tests/bindings.rs`, `app/ui/src/ipc/bindings.generated.ts` (written by its test).
- `app/ui/src/logic/{use-viewer.ts,use-tree.ts (new),models.ts,index.ts}`, `kit/{contract,index}.ts`,
  `themes/modern/{tree.tsx,tree.css}` (new), `themes/modern/{viewer.tsx,index.ts}`, `test/plain-kit/index.tsx`,
  `test/fixtures.ts`, `locales/en.json`, their tests; `app/ui/e2e/{viewer-tree.spec.ts,fixtures/trees.ts}` (new).
- Docs, below.

## Produces

### `commander-content`

`serde`, `serde_json` and `proptest` are development dependencies of the crate.

```rust
pub const TREE_NODES: u32 = 2_000_000;
/// The deepest nesting: a value inside 512 objects or arrays.
pub const TREE_DEPTH: u16 = 512;

/// A text read whole: an arena in the order of the text. A node keeps places in the text, never a copy.
#[derive(Debug)]
pub struct Tree { /* private */ }

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoTree {
    /// `line`: from 1, where the text stops being valid.
    #[error("it is not valid at line {line}")] Invalid { line: u64 },
    #[error("it is nested too deep")] TooDeep,
    #[error("it has too many values")] TooManyNodes,
    #[error("it was cancelled")] Cancelled,
}

/// One node as it is shown, its texts whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeNode { pub depth: u16, pub name: Option<String>, pub value: String, pub kind: TreeKind, pub children: u32, pub open: bool }

impl Tree {
    pub fn json(text: String, cancel: &CancelToken) -> Result<Self, NoTree>;
    /// How many nodes are not folded away.
    pub fn shown(&self) -> u32;
    /// The node at the place `at` of those shown.
    pub fn node_at(&self, at: u32) -> Option<u32>;
    /// Its place among those shown; `None` while it is folded away.
    pub fn place_of(&self, node: u32) -> Option<u32>;
    pub fn node(&self, node: u32) -> Option<TreeNode>;
    /// How many nodes there are; a node's number is its place in the text, from 0.
    pub fn nodes(&self) -> u32;
    /// `false` when there is no such node or it has no children.
    pub fn fold(&mut self, node: u32, open: bool) -> bool;
    /// Opens every node above it.
    pub fn reveal(&mut self, node: u32);
    /// The node as the file has it.
    pub fn source(&self, node: u32) -> Option<&str>;
}
```

- **A loop with a stack of its own**, at most `TREE_DEPTH` long. The 513th level, or the node above `TREE_NODES`, stops
  the reading at once. Dropping a tree drops a few vectors, so no depth can overflow the stack there either.
- A node holds its parent, its end (the number after its last descendant), its depth, kind, number of children, whether
  it is open, and the places of its name, its value and its source. Folding walks the numbers and skips `end`; the list
  of the nodes shown is made again, at most `TREE_NODES` steps.
- At first the root alone is open.

**JSON** (RFC 8259, `json.rs`), by our own scanner, which allocates nothing a value:

- The order, the duplicates and the numbers stay as they are written: `1.0`, `1e999` and a 40-digit number are shown so.
- A member's name is its `name`, an item's its place (`0`). A string is shown with its escapes read; an escape that is
  half of a pair becomes U+FFFD.
- `Invalid`: a trailing comma, a comment, a bare word, a leading zero, a control character in a string, an unknown
  escape, a second value after the first, a text that ends too soon, an empty text.

The line of a fault is 1 and the line ends before the place where the scanner stopped.

### The wire (`crates/core/src/viewer/`)

```rust
// request.rs
    Fold { viewer: ViewerId, node: u32, open: bool },
// request.rs, CopyWhat
    Node { node: u32 },
// view.rs, ViewerBody
    Tree(TreeBody),
pub struct TreeBody { pub first: u32, pub rows: Vec<TreeRow>, pub total: u32 }
pub struct TreeRow {
    pub node: u32, pub depth: u16, pub name: Option<String>, pub value: String,
    pub kind: TreeKind, pub children: u32, pub open: bool, pub marked: bool,
}
pub enum TreeKind { Object, Array, Text, Number, Flag, Null }   // kebab-case
```

`name` and `value` are cut at 1 024 characters with `…`. A window is at most `VIEWER_ROWS` rows and `WINDOW_BYTES`.

### The engine (`viewer/tree.rs`)

- A file of kind `Json` has the modes `[Tree, Text, Hex, Info]` and opens on `Tree`, read as 05/01 reads a
  table.
- `Fold` keeps the window where it is. A node that is not there, or without children, is `UnknownViewer`.
- `Find`: `Finder::text` over each name and each value, whole, in the order of the text, the folded ones too; from the
  node after the last match, once round the end. The found node is revealed and the window moves to it.
  `FindState::Found { offset, column }` is its place among those shown, `column` 0; `marked` is true for every row sent
  that matches.
- `Copy`: `Node` gives `source`; `All` the text of the file. Above `COPY_LIMIT`: `copy.too-large`.

| It cannot be a tree      | The note                                                           |
| ------------------------ | ------------------------------------------------------------------ |
| above `STRUCTURED_LIMIT` | `core.viewer.note.too-large`, the size                             |
| `TooManyNodes`           | `core.viewer.note.too-large`, a list of `core.viewer.limit.values` |
| `TooDeep`                | `core.viewer.note.too-deep`                                        |
| `Invalid`                | `core.viewer.note.not-json`, `line` a `TextArg::Count`             |

| Key                                       | English                                          |
| ----------------------------------------- | ------------------------------------------------ |
| `core.viewer.note.not-json`               | Not valid JSON (line {line}): shown as text.     |
| `core.viewer.note.too-deep`               | Nested too deep to show rendered: shown as text. |
| `core.viewer.limit.values.one` / `.other` | {count} value · {count} values                   |

### The UI

```ts
// logic/models.ts
export type TreeRowModel = {
  readonly children: number;
  readonly depth: number;
  readonly kind: TreeKind;
  readonly marked: boolean;
  readonly name: null | string;
  readonly node: number;
  readonly open: boolean;
  readonly toggle: (() => void) | null;
  readonly value: string;
};
export type TreeModel = {
  readonly cursor: number;
  readonly point: (at: number) => void;
  readonly rowAt: (at: number) => null | TreeRowModel;
  readonly showRows: (first: number, count: number) => void;
  readonly total: number;
};
// kit/contract.ts
export type TreeProps = { readonly model: TreeModel }; // ThemeKit.Tree
```

- `role="tree"`, rows `treeitem` with `aria-level` and `aria-expanded`, the focus on the tree with
  `aria-activedescendant`. Only the rows in view are in the document, by `visibleRange`.
- `↑` `↓` Page Up, Page Down, Home and End move the cursor; `→` opens a folded branch, then goes to its first child; `←`
  folds an open one, then goes to its parent; Enter turns it. The indent stops growing at 40 levels, so a deep row stays
  readable.
- A folded object shows `{3}`, an array `[3]`. The kinds differ by
  more than colour: a string has its quotes.
- Words: `ui.viewer.tree` "Tree of {name}", `ui.viewer.expand` "Expand", `ui.viewer.collapse` "Collapse".

## Tests

`crates/content/src/json/tests.rs`, negative:

- `each_of_these_is_refused_at_its_line`: `[1,]`, `{"a":1,}`, `{a:1}`, `// x`, `01`, `"\x"`, a raw line end in a string,
  `[1] [2]`, `[1`, `"a`, `nul`, an empty text, white space alone
- `level_513_is_refused` and `ten_million_open_brackets_are_refused_at_once` (the reading looked at no byte past the
  513th)
- `a_node_above_the_limit_is_refused`, `a_cancelled_read_ends`
- `any_text_is_valid_here_exactly_when_the_oracle_says_so` (proptest: valid texts with one byte cut, doubled or changed;
  `serde_json::from_str::<IgnoredAny>`, at most 100 levels, as the oracle has a limit of its own)

Positive: `any_value_is_read_as_the_oracle_reads_it` (proptest: a `serde_json::Value` written, read and compared node by
node), `level_512_is_read`, `keeps_the_order_and_the_duplicates`, `keeps_a_number_as_it_is_written`,
`reads_every_escape`, `half_a_pair_is_the_replacement_character`.

`crates/content/src/tree/tests.rs`, negative: `a_leaf_does_not_fold`, `a_node_that_is_not_there_is_none`,
`a_folded_node_has_no_place`, `the_deepest_tree_is_dropped` (512 levels). Positive: `the_root_alone_is_open_at_first`,
`folding_hides_all_below`, `a_branch_opened_again_is_as_it_was`, `reveal_opens_every_node_above`,
`source_is_the_file_s_own_text`.

`crates/engine/tests/it/viewer_tree.rs`, negative: `a_json_that_is_not_valid_is_shown_as_text_with_its_line`,
`too_deep_and_too_many_say_which`, `a_fold_of_a_node_that_is_not_there_is_refused`,
`a_close_while_it_is_read_ends_it`, `a_long_value_is_cut`. Positive: `a_json_opens_as_a_tree`,
`a_fold_keeps_the_window`, `a_match_in_a_folded_branch_is_revealed`, `copies_a_node_as_the_file_has_it`.

`crates/core`: `fold_is_tagged`, `a_tree_is_tagged`, `node_is_tagged`.

UI, negative: `use-tree.test.tsx` (`← on the root does nothing`, `→ on a leaf does nothing`), `tree.test.tsx` (`a value
with markup is drawn as text`). Positive: each key; the roles; both kits. `e2e/viewer-tree.spec.ts`: negative, the note
of a file that is not valid; positive, a fold by the mouse and by the keys, a search; a screenshot, light and dark.

## Checks

- `cargo nextest run -p commander-content -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read, then without the variable
- `npx vitest run` on the changed tests, `npm run test:e2e:ui -- viewer-tree.spec.ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run lint:ts`,
  `npm run lint:code`, `npm run knip`, `npm run check:machete`, `npm run check:deny`, `npm run check:locks`

## Docs

- `docs/dependencies.md`: content among the users of `proptest`, and `serde`, `serde_json` in its tests.
- `docs/architecture/README.md`: the trees in the viewer's part. `docs/testing.md`: the property tests of the reader.

## Pre-flight

- No recursion, in the reading, the folding or the drop: `TREE_DEPTH` and `TREE_NODES` stop a hostile file while it is
  read.
- The parsing takes `Session.work` and runs outside `readers` and the lock, as the table's (05/01).
- `Fold` changes what is held in the worker, never the file. A body rebuilt by a fold is one window.
- `TreeKind` has JSON's kinds alone; part B adds its own.

## Commit

`feat(content): a JSON file shown as a folding tree`

## Notes from the implementation

Where the steps before this one had changed the contract, or a test showed a better rule:

- **`Fold` has `asked`, `TreeBody` has `answers`, `gone` and `read`**, by the rules of `TableBody`, and `folds`, the
  number of the order shown: a fold moves every row below it, as a sort does.
- **`TreeRow` has `parent`, `at` and `of`**: `←` goes to a row that may not be held, and a reader of the screen is told
  "2 of 5" of rows that are not in the document.
- **`Tree::node` takes the number of characters** its texts are cut at, so a value of 50 MB is never decoded whole to be
  shown. `texts` gives them whole for the search, `nearest_place` the row of a node or of the branch that hides it,
  `is_open` whether it is open. Clones share the text.
- **A fold ends a search under way**; one that found its node follows it. The search goes over an item's place (`0`) as
  over a name.
- **The folds are forgotten** by a reload, a changed file and another encoding, and kept from mode to mode.
- **What the table and the tree share** is in `viewer/rows.rs`, `logic/held-rows.ts`, `use-held-rows.ts` and the kit's
  `use-rows-view.ts`; the table's tests stayed as they were. `Finder::rows_with` takes any rows of texts.
- **`TreeModel`** has `all`, `label`, `said`, `moves` and `top`, as `TableModel`. An open branch shows its name alone,
  an empty one `{}` or `[]`. A key pressed on a branch that is still opening goes nowhere.
- **Enter is bound in the panels**, whose chords the viewer takes: it is left to a tree, once a press.
- **More rows than a browser draws**: 2 000 000 are 48 000 000 px and a box ends near 33 500 000, so the sheet stops at
  32 000 000 and the rows go by at most 1.5 times as fast as it scrolls (`themes/modern/tall-sheet.ts`). A table's
  1 000 000 fit.
- Measured, release: 2 000 000 values are read in 29 ms and folded in 6 ms, at most 109 MB; 50 MB of brackets are
  refused in under 1 ms; the slowest text of 50 MB, of line ends before a fault, takes 0.2 s, and none took over 120 MB.
