# 004/01/01 — The marker and the case file

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, sandbox, scripts, repo,
docs

The marker's format as pure text in the core, and the new crate `commander-sandbox` with the case file: its types, its
reader and every check it must pass, so a misspelt key, a path that climbs out, a link that points out of the sandbox
or two cases writing one path are refused before anything is written. Nothing writes to a disk yet. The design:
[`../00-design.md`](../00-design.md), "The case file", "Implementation" ("The crates", "The marker", "The case
file", the core's `sandbox_marker.rs` tests and the sandbox's `case_file.rs` tests, "Repository"); agent's calls 4, 5,
6, 21 of the design; agent's calls 1–3 of [the plan](./readme.md); review focus 2 (a case file's link whose target
climbs out) of [the global plan](../readme.md).

## Consumes

Plan 008 (`main` at `37cea31`): `Timestamp` (`Timestamp::from_secs`, `secs`), the core's `lib.rs` exports,
`FixtureTree` (`build`, `root`), `scripts/check-crate-deps.ts` (`TABLE`) and its test, `.commitlintrc.cjs`.

## Files

- `crates/core/src/sandbox_marker.rs` (new) — the marker, its constants, `is_feature_name`.
- `crates/core/src/lib.rs` — `mod sandbox_marker;` and its exports.
- `Cargo.toml` (workspace) — `toml = "=1.2.3"` in `[workspace.dependencies]`, sorted (members are `crates/*`
  already).
- `crates/sandbox/Cargo.toml` (new) — `commander-sandbox`: `[lints] workspace = true`, `version`, `edition`,
  `rust-version`, `publish`, `license` from the workspace; description "Sandboxes of Childhood Commander (development
  only): the case files, their checks and the generator."; dependencies `commander-core` (path), `serde`,
  `thiserror`, `toml` (workspace); dev-dependency `commander-testing` (path).
- `crates/sandbox/src/lib.rs` (new) — crate docs, `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, the modules
  and the exports below.
- `crates/sandbox/src/case_file.rs` (new) — the types, `CaseFile::read`, `parse`, `features`, `CaseFileError`.
- `crates/sandbox/src/case_checks.rs` (new) — the checks, in the order of `CaseFileError`.
- `crates/sandbox/src/case_path.rs` (new) — the path rule, the link's resolution, the age's reading (`moment`, which
  only the generator calls, comes with 01/02 so no commit holds dead code).
- `scripts/check-crate-deps.ts` — `TABLE` gains `['commander-sandbox', ['commander-core']]`.
- `scripts/check-crate-deps.test.ts` — two cases (below).
- `.commitlintrc.cjs` — the scopes `operations` and `sandbox`, in their sorted places.
- `Cargo.lock` — gains the `commander-sandbox` package only (`toml` 1.2.3 is already there).

## Produces

```rust
// commander-core, sandbox_marker.rs — as the design spells them:
pub const SANDBOX_MARKER: &str = ".commander-sandbox";
pub const SANDBOX_SIGNATURE: &str = "childhood-commander sandbox 1";
pub const SANDBOX_MARKER_LIMIT: u64 = 4096;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxMarker { now: Timestamp, features: BTreeSet<String> }
impl SandboxMarker {
    pub fn new(now: Timestamp, features: impl IntoIterator<Item = String>) -> Result<Self, MarkerError>;
    pub fn parse(text: &str) -> Result<Self, MarkerError>;
    pub fn render(&self) -> String;
    pub fn now(&self) -> Timestamp;
    pub fn features(&self) -> impl Iterator<Item = &str>;
}
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MarkerError { Signature, NoNow, NoCaseFile, Line { number: usize, line: String },
                       BadFeature { feature: String }, Duplicate { feature: String } }   // the design's messages
/// A feature's name: kebab-case ASCII, `[a-z0-9]+(-[a-z0-9]+)*`.
pub fn is_feature_name(name: &str) -> bool;
// lib.rs: pub use sandbox_marker::{MarkerError, SANDBOX_MARKER, SANDBOX_MARKER_LIMIT, SANDBOX_SIGNATURE,
//                                  SandboxMarker, is_feature_name};
```

- `new`: each feature `is_feature_name` (else `BadFeature`), none twice (`Duplicate`), at least one (`NoCaseFile`).
- `render`: `"{SANDBOX_SIGNATURE}\nnow {secs}\n"`, then `"case-file {feature}.toml\n"` per feature in sorted order.
- `parse`, line by line on `\n` (lines numbered from 1): an empty text or a first line other than the signature is
  `Signature`; the text must end with `\n` and hold no `\r`, no blank line and no trailing space, else
  `Line { number, line }`; line 2 must be `now <digits>` (a `u64`), else `NoNow` when there is no line 2 or it does
  not start with `now `, `Line` when its number does not parse; a second `now` line, or any line after line 2 that is
  not `case-file <name>.toml`, is `Line`; each name is checked by `is_feature_name` (`BadFeature`) and once
  (`Duplicate`); no `case-file` line is `NoCaseFile`. The lines may come in any order of features: `features()`
  yields them sorted, and `parse(&m.render()) == Ok(m)`.

```rust
// commander-sandbox, case_file.rs — as the design spells them, each struct and enum
// #[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)] #[serde(rename_all = "kebab-case")], every struct
// and `Step` also `deny_unknown_fields` (`Serialize` too: plan 04's runner writes `Step` and `CaseKind` to JSON)
pub struct CaseFile { pub feature: String, #[serde(rename = "case")] pub cases: Vec<Case> }
pub struct Case { pub name: String, pub kind: CaseKind, pub dirs: Vec<DirSpec>, pub files: Vec<FileSpec>,
                  pub links: Vec<LinkSpec>, pub steps: Vec<Step>, pub expect: Expect }   // `dir`, `file`, `link`, `step`
pub enum CaseKind { Negative, Positive }
pub struct DirSpec { pub path: String, pub mode: Option<u32>, pub age: Option<String> }
pub struct FileSpec { pub path: String, pub text: Option<String>, pub size: Option<u64>, pub mode: Option<u32>,
                      pub age: Option<String> }
pub struct LinkSpec { pub path: String, pub target: String }
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Step { Open { panel: Side, name: String }, Parent { panel: Side }, Cursor { panel: Side, name: String },
                Select { panel: Side, names: Vec<String> }, Activate { panel: Side },
                Run { panel: Side, action: String } }
pub enum Side { Left, Right }
pub struct Expect { #[serde(default)] pub after: Vec<Expected> }
pub struct Expected { pub path: String, pub text: Option<String>, pub size: Option<u64>, pub folder: Option<bool>,
                      pub link: Option<String>, pub absent: Option<bool> }
impl CaseFile {
    pub fn read(folder: &Path, feature: &str) -> Result<CaseFile, CaseFileError>;
    pub fn parse(feature: &str, text: &str) -> Result<CaseFile, CaseFileError>;
    pub fn features(folder: &Path) -> Result<Vec<String>, CaseFileError>;
}
#[derive(Debug, thiserror::Error)]
pub enum CaseFileError { Read, Parse, BadFeature, FeatureMismatch, NoCases, DuplicateName, NegativeAfterPositive,
                         BadPath, InTrash, PathTwice, UnderAFile, TextAndSize, BadAge, BadMode, LinkOutside,
                         ExpectationShape }   // the design's fields and messages, in this order

// case_path.rs, crate-private
pub(crate) fn plain_path(path: &str) -> bool;            // `home/` + plain names: no `.`, `..`, empty segment, `/` first
pub(crate) fn in_trash(path: &str) -> bool;              // `home/.Trash` or below it
pub(crate) fn link_stays_inside(path: &str, target: &str) -> bool;
pub(crate) fn age_seconds(age: &str) -> Option<u64>;     // `<digits><s|m|h|d>`, overflow is None
```

- `read`: `is_feature_name(feature)` first (`BadFeature`, no path is built from a bad name), then
  `<folder>/<feature>.toml` (`Read`), then `parse`.
- `parse`: `toml::from_str` (`Parse { feature, message }`, the parser's message: an unknown key lands here), then
  the checks of `case_checks.rs` in the order of the enum, each over the whole file before the next; the first
  failure is returned:
  `BadFeature` (the `feature` argument) → `FeatureMismatch { file: <argument>, feature: <the file's field> }` →
  `NoCases` → `DuplicateName` → `NegativeAfterPositive` → `BadPath` (every `dir`, `file` and `link` path and every
  expectation's path) → `InTrash` (every `dir`, `file` and `link` path; an expectation may name the Trash) →
  `PathTwice` → `UnderAFile` → `TextAndSize` → `BadAge` → `BadMode` (`> 0o777`) → `LinkOutside` (every link's target
  and every expectation's `link`) → `ExpectationShape`.
- `PathTwice`: every `dir`, `file` and `link` of the file, with each folder above it down from `home/` (never `home`
  itself), is owned by the first case that names it; a second case naming it, explicitly or as a parent, is
  `PathTwice { path, first, second }`. One case naming a folder both explicitly and as a parent is no clash; one case
  naming one path twice is (`first == second`).
- `UnderAFile`: a path below a `file` or a `link` of any case of the file.
- `link_stays_inside`: an empty or absolute target is outside; from the link's folder (its path's segments without
  the last), each target segment `..` drops one segment (dropping below the sandbox's folder is outside), `.` stays,
  a name is added; a dangling target is allowed.
- `ExpectationShape`: exactly one of `text`, `size`, `folder`, `link`, `absent` is set; `folder` and `absent` must be
  `true`.
- `features`: the stems of the `*.toml` files directly in `folder` (a subfolder such as `golden/` and any other file
  are skipped), sorted; a folder that cannot be read is `Read`.

```rust
// lib.rs
pub use case_file::{Case, CaseFile, CaseFileError, CaseKind, DirSpec, Expect, Expected, FileSpec, LinkSpec, Side,
                    Step};
```

## Tests

- `crates/core/src/sandbox_marker.rs` — negative `rejects_a_text_without_the_signature` (`""` and
  `"childhood-commander sandbox 2\n…"` → `Signature`), `rejects_a_marker_without_now` (signature and a `case-file` line
  → `NoNow`), `rejects_a_marker_naming_no_case_file` (`NoCaseFile`), `rejects_an_unknown_line` (`"owner me"` on line 3 →
  `Line { number: 3, … }`), `rejects_a_blank_line` (`Line`), `rejects_a_feature_that_is_not_kebab_case` (`Demo`,
  `demo_x`, `-demo`, `demo-`, `de--mo` → `BadFeature`), `rejects_a_feature_named_twice` (`Duplicate`, by `parse` and by
  `new`); positive `parses_what_it_renders` (`now 1700000000`, `demo`, `panels`: `render` is the design's text,
  `parse(render) == marker`), `renders_the_features_sorted` (`new(now, ["panels", "demo"])` renders
  `case-file demo.toml` before `case-file panels.toml`).
- `crates/sandbox/src/case_file.rs` — negative, one per variant (each a small TOML text in the test):
  `rejects_an_unknown_key` (`colour = "red"` in a case → `Parse` whose message names `colour`),
  `rejects_a_feature_that_does_not_match_its_file` (`FeatureMismatch { file: "demo", feature: "panels" }`),
  `rejects_a_file_without_cases` (`NoCases`), `rejects_two_cases_of_one_name` (`DuplicateName`),
  `rejects_a_negative_case_after_a_positive_one` (`NegativeAfterPositive`), `rejects_an_absolute_path`
  (`/etc/hosts`), `rejects_a_path_that_climbs_out` (`home/../x`), `rejects_a_path_outside_home` (`left/a.txt`) — the
  three `BadPath` —, `rejects_a_path_in_the_trash` (`home/.Trash/a` → `InTrash`), `rejects_two_cases_writing_one_path`
  (`PathTwice { path: "home/a.txt", first, second }`), `rejects_a_folder_made_implicitly_by_two_cases`
  (`home/left/a.txt` and `home/left/b.txt` → `PathTwice { path: "home/left", … }`), `rejects_a_path_below_a_file`
  (`UnderAFile`), `rejects_a_text_and_a_size` (`TextAndSize`), `rejects_an_age_without_a_unit` (`"3"` → `BadAge`),
  `rejects_a_mode_above_0o777` (`0o1000` → `BadMode`), `rejects_a_link_out_of_the_sandbox` (`home/l` → `../../x`,
  and `/etc` → `LinkOutside`), `rejects_an_expectation_saying_two_things` (`text` and `size` → `ExpectationShape`;
  `folder = false` too); also `rejects_a_bad_feature_name_before_reading` (`read(folder, "../x")` is `BadFeature`).
- positive `reads_the_design_example` (the TOML of "The case file" in the design, with `feature = "demo"`, parses into
  the expected `CaseFile`, two cases, negative first), `reads_an_age_in_each_unit` (`age_seconds`: `"90s"` 90, `"2m"`
  120, `"3h"` 10 800, `"3d"` 259 200; a case with `age = "3d"` parses),
  `lists_the_features_of_a_folder_sorted` (a `FixtureTree` with `panels.toml`, `demo.toml`, `notes.md` and
  `golden/x.toml` → `["demo", "panels"]`), `a_dangling_link_inside_is_accepted` (`home/l` → `missing`),
  `reads_every_step` (one step of each kind, `do = "select"` with `names = [".."]`).
  `every_case_file_of_the_repository_is_valid` lands in 01/03 with the case files.
- `scripts/check-crate-deps.test.ts` — negative `refuses the sandbox crate depending on the engine`; positive
  `allows the sandbox crate on the core`.

## Checks

- `cargo nextest run -p commander-core -p commander-sandbox`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `node --test scripts/check-crate-deps.test.ts`, `npm run check:locks`,
  `npm run check:machete`, `npm run check:deny`
- `git diff Cargo.lock`: only the `commander-sandbox` package and its dependency list are new.

## Docs

- `docs/dependencies.md` — `toml` 1.2.3, MIT OR Apache-2.0, in the table of the crates that only build and check the
  app, "used by `commander-sandbox` (development only: the case files)"; `serde` and `thiserror` name `sandbox` in
  their "Used by"; the package count follows `Cargo.lock`.
- `docs/architecture/README.md` — the crate table gains `commander-sandbox` (`crates/sandbox`, built, "development
  only: the case files, their checks and the generator; never a dependency of the app", may depend on `core`); this
  step owns the row, 04/01 extends it; the core's row names the sandbox marker.
- `docs/quality.md` — the scopes gain `operations` and `sandbox`; the crate guard's row says the table has the
  `sandbox` row (core). This step owns both; 04/04 only checks them.

## Commit

`feat(sandbox): the sandbox marker and the case file with its checks`
