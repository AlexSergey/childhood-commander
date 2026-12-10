# 026/01/01 — The core's mask

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core

Everything the selection by mask needs from the core, without IO and before anything calls it: the rule of which
entries a mask selects, the mask proposed from the cursor, the dialog as a `Form` question, the mode, and the words.
No IPC type changes yet (`MaskMode` derives `TS` but no exported type names it until 01/03). The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The core", "Dictionary keys", "Tests": core
`name_pattern.rs` and `mask_question.rs`); decisions 1, 5, 6, 7; agent's calls 4, 6 and 7.

## Consumes

Plan 005: `NamePattern` (`crates/core/src/name_pattern.rs`: `parse`, `matches`, `excludes`, the private `Mask` with
`folders_only`), `EntryKind`, `EntryView` (`extension` is `Some` only for a file, `extension_of`). Plan 006:
`Question::built`, `QuestionParts`, `QuestionBody::Form`, `Answer`, `AnswerKey`, `cancel_answer`, `CancelShown`,
`Field`, `FieldId::core`, `FieldKind::Text`, `Selection::All`, `TextRule::Pattern`, `Question::check`, `Reply`.

## Files

- `crates/core/src/name_pattern.rs` — `NamePattern::selects` and its tests.
- `crates/core/src/mask_question.rs` (new) — `MaskMode`, `MASK_FIELD`, `mask_proposal`, `mask_question` and their
  tests (`mod tests { mod negative; mod positive }` in the file).
- `crates/core/src/texts.rs` — eight catalog constants (below), each with its doc line.
- `crates/core/locales/en.json` — their English, in key order.
- `crates/core/src/lib.rs` — `mod mask_question;` and `pub use mask_question::{MASK_FIELD, MaskMode, mask_proposal,
  mask_question};` (the constants go out through the existing `pub use texts::*;`).

## Produces

```rust
// crates/core/src/name_pattern.rs
impl NamePattern {
    /// Whether a selection by this pattern takes an entry: a file or a link when `matches` takes its name, a folder
    /// only when a folders-only mask (`…/`) of the includes matches it and no exclusion does; the parent row never.
    /// An exclusion alone (`|*.tmp`) takes every file it does not exclude and no folder.
    pub fn selects(&self, name: &str, kind: EntryKind) -> bool;
}

// crates/core/src/mask_question.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum MaskMode {
    /// The matches join the selection.
    Add,
    /// The matches leave the selection.
    Remove,
}
pub const MASK_FIELD: &str = "mask";
pub fn mask_proposal(cursor: Option<&EntryView>) -> String;
pub fn mask_question(mode: MaskMode, proposal: &str) -> Question;
```

- `selects`: `EntryKind::Parent` → false; `EntryKind::Folder` → some include mask with `folders_only` matches the
  lowercased name and `!excluded`; `File` and `Link` → `matches(name, kind)`. Lowercasing and the glob are the ones
  `matches` uses (no second copy of the rule).
- `mask_proposal`: `Some(entry)` with `kind == File` and `extension = Some(ext)` where `ext` holds none of `*`, `?`,
  `;`, `|` → `format!("*.{ext}")`; anything else → `"*.txt"`.
- `mask_question`: `Question::built(QuestionParts { body: QuestionBody::Form, title, message: None, danger: None,
  answers: vec![confirm, cancel_answer()], cancel: CancelShown::Button, default: AnswerKey::Confirm, for_all: None,
  fields: vec![field] })`; `title` `QUESTION_SELECT_BY_MASK_TITLE` (Add) or `QUESTION_UNSELECT_BY_MASK_TITLE`
  (Remove); `confirm = Answer { key: Confirm, label: ANSWER_SELECT_LABEL | ANSWER_UNSELECT_LABEL, letter: None, tone:
  Tone::Normal }`; `field = Field { id: FieldId::core(MASK_FIELD), label: FIELD_MASK_LABEL, hint:
  Some(FIELD_MASK_HINT), kind: FieldKind::Text { value: proposal.to_owned(), placeholder: None, select:
  Selection::All, rule: TextRule::Pattern } }`.
- Catalog (`texts.rs`) and English (`en.json`):

  | Constant                          | Key                                    | English |
  | --------------------------------- | -------------------------------------- | ------- |
  | `QUESTION_SELECT_BY_MASK_TITLE`   | `core.question.select-by-mask.title`   | `Select by mask` |
  | `QUESTION_UNSELECT_BY_MASK_TITLE` | `core.question.unselect-by-mask.title` | `Unselect by mask` |
  | `ANSWER_SELECT_LABEL`             | `core.answer.select.label`             | `Select` |
  | `ANSWER_UNSELECT_LABEL`           | `core.answer.unselect.label`           | `Unselect` |
  | `FIELD_MASK_LABEL`                | `core.field.mask.label`                | `Mask` |
  | `FIELD_MASK_HINT`                 | `core.field.mask.hint`                 | `Masks such as *.txt; separate them with “;”, exclude with “\|”, end one with “/” for folders.` |
  | `PANEL_MASK_MATCHED` (plural on `count`) | `core.panel.mask.matched.one` / `.other` | `“{mask}” matches {count} entry, {selected} selected` / `“{mask}” matches {count} entries, {selected} selected` |
  | `PANEL_MASK_NONE`                 | `core.panel.mask.none`                 | `Nothing matches “{mask}”, {selected} selected` |

  In the tables `\|` is Markdown's escape: the English holds a plain `|`. `PANEL_MASK_*` are emitted by 01/02; the catalog's English check holds them already.

## Tests

- `crates/core/src/name_pattern.rs`, negative: `selects_no_folder_without_a_folders_only_mask` (`*.txt` on the
  folder `old.txt` → false; `*` on a folder → false), `selects_never_the_parent_row` (`*` and `*/` on `..` as
  `Parent` → false), `an_exclusion_wins_over_a_folders_only_mask` (`*/|tmp/` on the folder `tmp` → false).
  Positive: `selects_files_and_links_by_their_masks` (`*.txt;*.md` takes `a.txt`, `B.MD` and the link `l.txt`, not
  `c.jpg`; `*|b*` leaves `b.txt` out), `selects_folders_by_a_trailing_slash` (`*/` takes the folder `docs`, not the
  file `docs`), `an_exclusion_alone_selects_every_other_file` (`|*.tmp` takes `a.txt`, not `a.tmp`, not a folder).
- `crates/core/src/mask_question.rs`, negative:
  `proposes_txt_for_a_folder_a_link_the_parent_row_and_no_cursor`, `proposes_txt_for_a_file_without_an_extension`
  (`README`, `.zshrc`), `proposes_txt_for_an_extension_holding_a_mask_character` (`a.b;c`, `a.b*`),
  `a_bad_mask_is_refused_under_the_field` (`check(Confirm, false, [mask = "*|a|b"])` → `Fields` with
  `core.field.problem.pattern.two-bars` under `mask`), `an_empty_mask_is_refused` (`"  "` →
  `core.field.problem.pattern.empty`). Positive: `proposes_the_cursor_files_extension` (`a.jpg` → `*.jpg`, `A.JPG`
  → `*.JPG`), `the_question_holds_the_proposal_all_selected` (the view: one field `mask`, kind text, value `*.jpg`,
  selection `0..5`, its label and hint keys; body `form`; answers Confirm then Cancel; default Confirm),
  `the_title_and_the_confirm_follow_the_mode` (Add → `core.question.select-by-mask.title` and
  `core.answer.select.label`; Remove → the `unselect` keys), `a_good_mask_is_answered_as_typed`
  (`*.txt;*.md` → `reply.values.text(MASK_FIELD) == Some("*.txt;*.md")`), `mask_mode_is_kebab_case_on_the_wire`
  (`"add"`, `"remove"`, both ways).
- The catalog's tests (`texts.rs`: every key the core emits is in English, English holds no other) pass with the eight
  new keys.

## Checks

- `cargo nextest run -p commander-core`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

None: nothing calls it yet; 01/02 and 02/02 document the dialog.

## Commit

`feat(core): the mask selection's rule, proposal and dialog`
