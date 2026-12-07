# 004/01/03 — The binary and the two case files

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** sandbox, repo, docs

`npm run sandbox -- <feature|all>` writes `sandbox/<feature>/` at the repository's root from
`fixtures/sandboxes/<feature>.toml`, and refuses a wrong working folder, a wrong argument, an unknown feature and a
broken case file before it writes anything. The two case files of this plan, `panels` (the core's browsing) and
`demo` (the demo module), and the test that every case file of the repository is valid. The design:
[`../00-design.md`](../00-design.md), "The generator", "Implementation" ("The generator": the binary and
`.gitignore`; "The case files of this plan"); agent's calls 1, 7, 8 and 22 of the design; agent's calls 6–8 of
[the plan](./readme.md); review focus 4 (the output says what was kept), 5 and 8 (`panels`' `0o000` folder) of
[the global plan](../readme.md).

## Consumes

01/01: `CaseFile` (`read`, `features`), `CaseFileError`. 01/02: `generate`, `Generated`, `GenerateError`,
`checklist`. Plan 002: `FixtureTree`.

## Files

- `crates/sandbox/src/cli.rs` (new) — `run`, `Run`, `Line`: the binary's logic, with no IO of its own but the case
  files read and the sandbox written.
- `crates/sandbox/src/main.rs` (new) — the binary `commander-sandbox`: `#![forbid(unsafe_code)]`, reads the
  arguments, the working folder and the wall clock, calls `cli::run`, prints, exits.
- `crates/sandbox/src/lib.rs` — `mod cli;` and `pub use cli::{Line, Run, run};` (`main.rs` calls
  `commander_sandbox::run`).
- `crates/sandbox/src/case_file.rs` — the test `every_case_file_of_the_repository_is_valid`.
- `fixtures/sandboxes/panels.toml`, `fixtures/sandboxes/demo.toml` (new) — below, formatted by `taplo fmt`.
- `package.json` — `"sandbox": "cargo run --quiet --locked -p commander-sandbox --"`; `test:cov:rust`'s
  `--ignore-filename-regex` becomes `'(app/tauri|crates/sandbox)/src/main.rs'`.
- `.gitignore` — `/sandbox/` under the comment "Sandboxes made by `npm run sandbox`, never committed", beside
  `NO_COMMIT/`.
- `README.md` — "Develop" gains `npm run sandbox -- <feature|all>   # writes sandbox/<feature> from its case file`.
- `CLAUDE.md` — the repository map gains the row `sandbox/` | sandboxes made by `npm run sandbox`; ignored by git,
  never committed | — (before `NO_COMMIT/`).
- `docs/testing.md` — below.

## Produces

```rust
// cli.rs
/// One line the binary prints.
#[derive(Debug, PartialEq, Eq)]
pub enum Line { Out(String), Err(String) }
/// What a run prints and its exit status.
#[derive(Debug, PartialEq, Eq)]
pub struct Run { pub lines: Vec<Line>, pub status: u8 }
/// `npm run sandbox -- <feature|all>` in the working folder `root`, at `now`.
pub fn run(args: &[String], root: &Path, now: Timestamp) -> Run;

// main.rs
fn main() -> ExitCode;        // args_os (lossy) without the program's name, current_dir, SystemTime::now(),
                              // then commander_sandbox::run, print, ExitCode::from(status)
#[expect(clippy::print_stdout, clippy::print_stderr, reason = "the generator's output")]
fn print(lines: &[Line]);     // Out to stdout, Err to stderr, one per line
```

`run`, in order; every refusal is one `Line::Err` and `status: 1`, and nothing more is written:

1. Not exactly one argument: `usage: npm run sandbox -- <feature|all>`.
2. `<root>/fixtures/sandboxes` is not a folder: `run it at the repository's root: <root> has no fixtures/sandboxes/`.
3. `CaseFile::features` of that folder; an argument that is neither `all` nor one of them:
   ``unknown feature `<x>`; the known ones: demo, panels``.
4. Every chosen case file is read and checked (`CaseFile::read`) before anything is written: a `CaseFileError` is
   `<feature>: <error>`; so `all` with one broken file writes no folder at all.
5. For each chosen feature, in order: `generate(case_file, <root>/sandbox/<feature>, now)`; one `Out` per written path,
   `written sandbox/<feature>/<path>`, and per kept one, `kept sandbox/<feature>/<path>`; when the kept `EXPECTED.md` is
   not `checklist(case_file)`,
   `sandbox/<feature>/EXPECTED.md differs from the case file; it was kept (remove it and run again to rewrite it)`; then
   `sandbox/<feature>: made` (`fresh`) or `sandbox/<feature>: topped up`. A `GenerateError` is `<feature>: <error>`,
   status 1, and no later feature is written.

`main`: a working folder that cannot be read prints `cannot read the working folder: <error>` and exits 1; a clock
before 1970 is `0`. It holds no other logic, so the coverage ignores it.

`fixtures/sandboxes/panels.toml`:

```toml
feature = "panels"

[[case]]
name = "a folder that cannot be read keeps the panel where it was"
kind = "negative"
[[case.dir]]
path = "home/locked"
mode = 0o000
[[case.step]]
do = "open"
panel = "left"
name = "locked"
[case.expect]

[[case]]
name = "the parent row cannot be selected"
kind = "negative"
[[case.file]]
path = "home/inner/inside.txt"
text = "inside"
[[case.step]]
do = "open"
panel = "left"
name = "inner"
[[case.step]]
do = "select"
panel = "left"
names = [".."]
[case.expect]
after = [{ path = "home/inner/inside.txt", text = "inside" }]

[[case]]
name = "folders come before files, each in name order"
kind = "positive"
[[case.dir]]
path = "home/sorted-b"
[[case.dir]]
path = "home/sorted-a"
[[case.file]]
path = "home/c-sorted.txt"
text = "c"
[[case.file]]
path = "home/a-sorted.txt"
text = "a"
[case.expect]
after = [{ path = "home/sorted-a", folder = true }, { path = "home/a-sorted.txt", text = "a" }]

[[case]]
name = "a folder is opened and left by its parent row"
kind = "positive"
[[case.file]]
path = "home/projects/plan.txt"
text = "plan"
[[case.step]]
do = "open"
panel = "right"
name = "projects"
[[case.step]]
do = "parent"
panel = "right"
[case.expect]
after = [{ path = "home/projects/plan.txt", text = "plan" }]

[[case]]
name = "sizes and ages are shown as the case gives them"
kind = "positive"
[[case.file]]
path = "home/big.bin"
size = 2147483648
age = "3d"
[[case.file]]
path = "home/old.txt"
text = "old"
age = "400d"
[[case.step]]
do = "cursor"
panel = "left"
name = "big.bin"
[case.expect]
after = [{ path = "home/big.bin", size = 2147483648 }]
```

`fixtures/sandboxes/demo.toml`:

```toml
feature = "demo"

[[case]]
name = "a peek at a file shows that it is not a folder and changes nothing"
kind = "negative"
[[case.file]]
path = "home/notes.txt"
text = "notes"
[[case.step]]
do = "cursor"
panel = "left"
name = "notes.txt"
[[case.step]]
do = "run"
panel = "left"
action = "demo.peek"
[case.expect]
after = [{ path = "home/notes.txt", text = "notes" }]

[[case]]
name = "a peek lists a folder's entries with their sizes"
kind = "positive"
[[case.file]]
path = "home/photos/a.jpg"
size = 2048
[[case.file]]
path = "home/photos/b.jpg"
size = 4096
[[case.step]]
do = "cursor"
panel = "left"
name = "photos"
[[case.step]]
do = "run"
panel = "left"
action = "demo.peek"
[case.expect]
after = [{ path = "home/photos/a.jpg", size = 2048 }, { path = "home/photos/b.jpg", size = 4096 }]
```

Every case has its `[case.expect]` (`expect` has no default); a negative case with nothing more to assert leaves
`after` out (the first case of `panels`: its tree is checked unchanged by plan 04's runner).

## Tests

Each test builds a working folder in a `FixtureTree` with `fixtures/sandboxes/<feature>.toml` files written by the
test; `now` is `Timestamp::from_secs(1_700_000_000)`.

- `cli.rs` — negative `refuses_no_argument_and_two_arguments` (the usage line, status 1, no `sandbox/`),
  `refuses_a_folder_that_is_not_the_repository_root` (no `fixtures/sandboxes/`),
  `refuses_an_unknown_feature_and_lists_the_known_ones` (``unknown feature `nope`; the known ones: demo, panels``),
  `all_with_one_broken_case_file_writes_nothing` (`demo.toml` valid, `panels.toml` with an unknown key: status 1, the
  `Err` line starts `panels: `, no `sandbox/` folder), `a_folder_of_another_feature_is_refused` (`sandbox/demo` holds
  a `panels` marker: `demo: <OtherFeature's message>`, status 1); positive `makes_a_sandbox_and_says_made` (the
  `written` lines in order, the last line `sandbox/demo: made`, status 0), `a_second_run_tops_up_and_says_what_was_kept`
  (`kept sandbox/demo/home/notes.txt`, last line `sandbox/demo: topped up`), `says_when_the_checklist_differs`
  (`EXPECTED.md` edited by hand: the "differs" line, the file unchanged), `all_makes_one_folder_per_case_file`
  (`sandbox/demo` and `sandbox/panels`, each `made`). A test whose sandbox holds `home/locked` gives it `0o700` back
  before the tree is dropped.
- `case_file.rs` — positive `every_case_file_of_the_repository_is_valid` (`CaseFile::features` of
  `<CARGO_MANIFEST_DIR>/../../fixtures/sandboxes` is `["demo", "panels"]` and each `read`s; the repository is only
  read).

## Checks

- `cargo nextest run -p commander-sandbox`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`,
  `taplo fmt --check fixtures/sandboxes/*.toml`
- `npm run check:crate-deps` (the binary's root forbids unsafe code), `npm run check:machete`
- By hand, at the repository's root: `npm run sandbox -- demo` (made), again (topped up, every path kept),
  `npm run sandbox -- all`, `npm run sandbox -- nope` (exit 1), `git status` shows no `sandbox/`; then
  `chmod -R u+rwx sandbox && rm -rf sandbox`.
- `npm run test:cov:rust` (lines ≥ 90 % with the binary's `main.rs` ignored)

## Docs

- `docs/testing.md`, "Coverage ≥ 90 %": the excluded files are `app/tauri/src/main.rs` and
  `crates/sandbox/src/main.rs`.
- `docs/testing.md`, a new section "Sandboxes" (this step owns it; 04/01, 04/02 and 04/03 extend it, 04/04 checks
  it): the case files (`fixtures/sandboxes/<feature>.toml`, one per feature, negatives first, every path under
  `home/`, the checks they pass), the sandbox folder (marker, `home/`, `home/.Trash/`, `EXPECTED.md`,
  `.commander-data/`), the generator (`npm run sandbox -- <feature|all>`, run at the repository's root; tops up, never
  removes or overwrites; a fresh start is `rm -rf sandbox/<feature>`, after `chmod -R u+rwx` for a `0o000` folder);
  "Commands" gains `npm run sandbox -- <feature|all>`.
- `README.md` and `CLAUDE.md` as above.

## Commit

`feat(sandbox): npm run sandbox and the case files of panels and demo`
