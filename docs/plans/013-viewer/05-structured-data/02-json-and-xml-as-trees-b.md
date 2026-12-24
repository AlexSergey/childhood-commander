# 013/05/02b — JSON and XML as trees, part B: XML

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, app, ui, docs

An XML file opens as the tree of part A. The design: [`../00-design.md`](../00-design.md), "`commander-content`"
("Trees"), "Dependencies", "Limits".

**After this step** F3 on `feed.xml` shows a tree; no entity of a document is expanded and nothing outside of it is
opened.

## Consumes

- 05/02 part A: `Tree` and its arena, `TreeNode`, `TreeKind`, `NoTree`, `TREE_NODES`, `TREE_DEPTH`, `viewer/tree.rs`,
  `kit.Tree`, `use-tree.ts`, the keys `note.too-deep` and `limit.values`, `viewer_tree.rs`, `viewer-tree.spec.ts`.
- 01/03: `Session.work`. 05/01: `STRUCTURED_LIMIT`, `fall_back`. 01/02: `FileKind::Xml`. As built: `CancelToken`,
  `proptest`.

## Files

- `Cargo.toml`, `Cargo.lock`, `crates/content/{Cargo.toml,src/lib.rs}`; `crates/content/src/tree.rs`, `xml.rs`,
  `xml/tests.rs` (new).
- `crates/core/src/texts.rs`, `crates/core/src/viewer/view.rs`, `crates/core/locales/en.json`.
- `crates/engine/src/viewer/{session,worker,tree}.rs`; `crates/engine/tests/it/viewer_tree.rs`.
- `app/ui/src/ipc/bindings.generated.ts` (written by its test); `app/ui/src/themes/modern/{tree.tsx,tree.css}`,
  `test/plain-kit/index.tsx`, their tests; `app/ui/e2e/{viewer-tree.spec.ts,fixtures/trees.ts}`.

## Produces

`quick-xml = { version = "=0.42.0", default-features = false }` in `[workspace.dependencies]`: the version the lock file
has through `plist`.

```rust
// crates/content/src/tree.rs
impl Tree { pub fn xml(text: String, cancel: &CancelToken) -> Result<Self, NoTree>; }
// crates/core/src/viewer/view.rs
TreeKind { …, Element, Attribute, Comment }                                  // kebab-case
```

An element may stand inside 511 others (`TREE_DEPTH`); an attribute counts as a node.

**XML** (`xml.rs`), by `quick-xml`'s events. What it leaves to us, seen by running 0.42.0:

- It ends without an error while elements are open, and takes a text or a second element beside the root. All three are
  `Invalid` here; for an element left open the line is that of its start tag. So is a text without an element.
- An unquoted or doubled attribute is an error only when the attributes are read: they are read for every element, with
  its checks on (they use a hash, so many attributes cost no more than their number).
- The document type comes as one event. It is skipped, and nothing in it is read: **no entity of the document is ever
  expanded and no file or address is opened.** A reference comes as an event of its own: the five of the standard and
  the numbers become their character, any other stays as written (`&name;`).

| In the file                                                  | The node                                                  |
| ------------------------------------------------------------ | --------------------------------------------------------- |
| an element                                                   | `Element`, `name` its name with its prefix, `value` empty |
| an attribute                                                 | `Attribute`, before the element's other children          |
| text, CDATA and references next to each other                | one `Text`; only white space: none                        |
| a comment                                                    | `Comment`                                                 |
| the declaration, the document type, a processing instruction | none                                                      |

The line of a fault is 1 and the line ends before `error_position()`.

A file of kind `Xml` has the modes `[Tree, Text, Hex, Info]` and opens on `Tree`. `Invalid` is
`core.viewer.note.not-xml`, `line` a `TextArg::Count`; the other refusals are part A's.

| Key                        | English                                     |
| -------------------------- | ------------------------------------------- |
| `core.viewer.note.not-xml` | Not valid XML (line {line}): shown as text. |

An element is drawn with its name and the number of its children, an attribute with `=`, a comment weaker; the kinds
differ by more than colour.

## Tests

`crates/content/src/xml/tests.rs`, negative:

- `an_entity_bomb_expands_nothing` (nine levels of ten references each: three nodes, the value is `&lol9;`)
- `an_external_entity_is_not_read` (`<!ENTITY x SYSTEM "file:///etc/passwd">`: the value is `&x;`)
- `an_element_left_open_names_its_line`, `a_wrong_end_tag_is_refused`, `two_roots_are_refused`,
  `text_beside_the_root_is_refused`, `a_text_without_an_element_is_refused`, `an_unquoted_attribute_is_refused`,
  `a_doubled_attribute_is_refused`
- `element_513_is_refused`, `attributes_count_as_nodes` (one element with 2 000 001 attributes: `TooManyNodes`)
- `any_text_is_read_or_refused` (proptest over `<>/="'&;![]-? a\n`)

Positive: `reads_elements_attributes_text_and_comments`, `text_cdata_and_references_are_one_node`,
`white_space_between_elements_is_no_node`, `a_prefix_stays_in_the_name`, `element_512_is_read`.

`crates/engine/tests/it/viewer_tree.rs`, negative: `an_xml_that_is_not_valid_is_shown_as_text_with_its_line`; positive:
`an_xml_opens_as_a_tree`. UI: `tree.test.tsx`, negative `a comment with markup is drawn as text`; positive, the three
kinds, in both kits. `e2e/viewer-tree.spec.ts`: positive, an XML and a fold.

## Checks

- `cargo nextest run -p commander-content -p commander-core -p commander-engine`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read, then without the variable
- `npx vitest run` on the changed tests, `npm run test:e2e:ui -- viewer-tree.spec.ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run lint:ts`,
  `npm run lint:code`, `npm run knip`, `npm run check:machete`, `npm run check:deny`, `npm run check:locks`
- `cargo tree --locked -d -p commander-app` shows one `quick-xml`

## Docs

- `docs/dependencies.md`: `quick-xml` 0.42.0 (MIT), used by content, in the tree already.
- `docs/architecture/README.md`: XML among the trees. `docs/testing.md`: the property test of the second reader.

## Pre-flight

- The document type is skipped as one event: no entity is expanded, no file and no address is opened, whatever it names.
- What `quick-xml` lets pass (an open element, a second root, text beside the root) is refused by us and has a test
  each.
- `quick-xml` stays one version in the lock file.

## Commit

`feat(content): an XML file shown as a folding tree`

## Notes from the implementation

Where part A had changed the contract, or a test showed a better rule:

- **The session, the wire and the folds are part A's**: `worker.rs` is unchanged, `viewer/tree.rs` only picks the
  reader. `session.rs` gives a file of kind `Xml` its tree, also one that is so by its declaration and not by its name.
- **A comment beside the root is a node at the top**: the arena holds more than one, each open at first when it has
  children, so the root element of a file that begins with a comment is open.
- **A value is read out of the file when asked for**: a text, its CDATA and its references are one place in the text.
  `Tree::texts` takes a token, as a value of 50 MB of references takes 0.2 to 0.5 s to join.
- **A processing instruction ends a text**, as a comment does.
- **The UI**: `TreeRowModel` has `joint`, what stands between a name and a value: `=`, a space after an element, else a
  colon. An element's name stands in angle brackets; its number of children shows while it is folded, as for JSON.
- **The fix carried from part A**: what a search found in a file that has changed opens no branch of the tree read anew.
- Measured, release, on a busy machine: 50 MB of `<a>` is refused in under 1 ms and 2 000 001 attributes in 0.3 s at
  most 231 MB; no text of 50 MB took over 184 MB or had one event of over 0.2 s, and the slowest was read in 0.3 s.
- **A row of a text or a comment** leaves out the white space at both ends of its value (`Tree::node`); the value held,
  the search and `Copy` keep it. A comment is drawn with a space inside each of its marks.
