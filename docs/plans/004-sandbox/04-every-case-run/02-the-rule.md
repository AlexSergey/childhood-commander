# 004/04/02 — Every module ships a case file

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** e2e, docs

The rule of the design becomes a rule of the project and a test: every module the app registers, and every feature of
the core with behaviour a person can try, has its case file `fixtures/sandboxes/<feature>.toml`, negatives first,
with its golden report; a registered module without one fails, and so does a case file of a feature nobody knows. The
module template and its checklist name the case file. The design: [`../00-design.md`](../00-design.md), "The case
file" (the rule), "Implementation" ("Every case, run": the rule's test; "Docs changed by the plan": `rules.md`,
`modules.md`); agent's call 22 of the design.

## Consumes

Step 04/01: `crates/e2e/tests/sandboxes.rs`, `run::case_files_folder()`. Step 03/01: `commander_app::module_ids()`.
Plan 01: `CaseFile::features`. Plan 002: `ModuleId` (`new`, `as_str`).

## Files

- `crates/e2e/tests/sandboxes.rs` — `CORE_FEATURES`, `missing_case_files`, `unknown_case_files` and the tests below.
- `docs/rules.md` — rule 6, "Tested to the bar", gains the sentence below.
- `docs/architecture/modules.md` — "The template" gains `### fixtures/sandboxes/<id>.toml`; "The checklist" gains
  the case file.
- `docs/testing.md` — below.

## Produces

```rust
// sandboxes.rs
/// The core's features with a case file of their own; a later plan adds to it.
const CORE_FEATURES: &[&str] = &["panels"];
/// The registered modules without a case file, by id, in the modules' order.
fn missing_case_files(modules: &[ModuleId], features: &[String]) -> Vec<String>;
/// The case files whose feature is neither a registered module nor one of `CORE_FEATURES`, sorted.
fn unknown_case_files(modules: &[ModuleId], features: &[String]) -> Vec<String>;
```

`docs/rules.md`, rule 6: "Every module and every feature of the core with behaviour a person can try ships its case
file, `fixtures/sandboxes/<feature>.toml`, negatives first, with its golden report; a registered module without one
fails the sandboxes' test."

`docs/architecture/modules.md`, the template's new section: the case file of a module `<id>` is
`fixtures/sandboxes/<id>.toml` (`feature = "<id>"`, the `[[case]]` tables negatives first, each with its entries
under `home/`, its steps — `run` with the action `<id>.<name>` — and its `[case.expect]`), its golden report
`fixtures/sandboxes/golden/<id>.txt` written by `UPDATE_GOLDEN=1 npm run test:e2e:core`, its test a
line in `sandboxes.rs`'s list of tested features, and `npm run dev:sandbox -- <id>` to try it by hand; a link to
`docs/testing.md`, "Sandboxes". The checklist gains "The module's case file, negatives first, with its golden report and
its line in `sandboxes.rs`".

## Tests

`crates/e2e/tests/sandboxes.rs`:

- Negative: `a_registered_module_without_a_case_file_fails` (`missing_case_files(&[demo, ghost], &["demo", "panels"])`
  is `["ghost"]`), `a_case_file_of_an_unknown_feature_fails`
  (`unknown_case_files(&[demo], &["demo", "panels", "stray"])` is `["stray"]`).
- Positive: `every_registered_module_has_a_case_file` (over `commander_app::module_ids()` and
  `CaseFile::features(case_files_folder())`: both lists empty).

## Checks

- `npm run test:e2e:core`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/rules.md` and `docs/architecture/modules.md` as above; this step owns the template's case-file section and
  the checklist line (04/03 extends the section with the `.json` golden).
- `docs/testing.md`, "Sandboxes" (owned by 01/03): the rule's test (`missing_case_files`, `unknown_case_files`, the
  core's features `CORE_FEATURES`). The section exists since 01/03, so `modules.md`'s link to it resolves.

## Commit

`test(e2e): every registered module ships a case file`
