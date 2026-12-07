# 004/04/01 — The tree's snapshot and every case run

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** testing, e2e, docs

`TreeSnapshot` records a tree as it is on disk, never following a link, so a test can say "byte for byte unchanged".
`crates/e2e/tests/sandboxes.rs` runs every case of `panels` and `demo`: a temporary folder holding the sandbox and an
outside canary, the case file generated into it, the app composed in sandbox mode on a fixed probe and a fake clock,
the steps played through the engine's commands with entries found by name, the events recorded until the engine is
quiet; then the checks and the report against `fixtures/sandboxes/golden/<feature>.txt`. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("Every case, run", `TreeSnapshot`, "The golden report",
"Tests": testing and e2e); agent's calls 16 and 22 of the design; agent's calls 1–5 of [the plan](./readme.md);
review focus 1, 3, 4 and 8 of [the global plan](../readme.md).

## Consumes

Plan 01: `CaseFile` (`read`, `features`, `cases`), `Case` (`name`, `kind`, `dirs`, `steps`, `expect`), `CaseKind`,
`DirSpec.mode`, `Step` (`Open`, `Parent`, `Cursor`, `Select`, `Activate`, `Run`), `Side`, `Expected`, `generate`, the
case files `fixtures/sandboxes/panels.toml` and `demo.toml`. Plan 02/01: `SandboxRoot` (`open`, `path`, `home`,
`data_folder`). Step 03/01: `compose`, `Paths`, `Host`, `Mode::Sandbox`, `Composition.engine`. Plan 003:
`tests/lines/mod.rs` (`Names`, `remember`, `event_line`), the golden convention (`UPDATE_GOLDEN`), the wait pattern
of `tests/demo.rs` and `tests/browse.rs` (`settle`, `wait_for`, `assert_golden`, `GUARD`, moved to `tests/support/`
by this step), `tests/browse/probe.rs` (`Probe`), `tests/support/mod.rs` (`engine`), `ReportError`
(`commander-testing`), `VolumeProbe` (`commander-system`), `Space` (`commander-core`), `DataFolder::open`
(`commander-store`), `FixtureTree`, `Node`, `FakeClock`, `Timestamp::from_secs`, `ActionId::parse`,
`CommandError::refusal`.

## Files

- `crates/testing/src/tree_snapshot.rs` (new) — `TreeSnapshot` and its tests; `crates/testing/src/lib.rs` —
  `mod tree_snapshot; pub use tree_snapshot::TreeSnapshot;`.
- `crates/e2e/Cargo.toml` — `[dev-dependencies]` gain `commander-app = { path = "../../app/tauri" }`,
  `commander-operations = { path = "../operations" }`, `commander-sandbox = { path = "../sandbox" }`; `Cargo.lock`
  follows (`commander-e2e`'s dependency list).
- `crates/e2e/tests/sandboxes.rs` (new) — the tests below; `mod lines;`, `mod support;`,
  `#[path = "browse/probe.rs"] mod probe;` (ruling R11: the existing probe, no new one),
  `#[path = "sandboxes/run.rs"] mod run;` (a nested `mod` of a test crate's root file looks in `tests/`, plan
  003/05/02's note).
- `crates/e2e/tests/sandboxes/run.rs` (new) — the runner.
- `crates/e2e/tests/support/mod.rs` — gains `GUARD`, `settle`, `wait_for` and `assert_golden`, moved from `demo.rs`
  and `browse.rs` (ruling R12: no third copy).
- `crates/e2e/tests/demo.rs`, `crates/e2e/tests/browse.rs` — their own `GUARD`, `settle`, `wait_for` and
  `assert_golden` removed; they use `support`'s (`browse.rs` gains `mod support;`); every golden byte for byte the
  same.
- `crates/e2e/tests/lines/mod.rs` — two lines more (below).
- `fixtures/sandboxes/golden/panels.txt`, `fixtures/sandboxes/golden/demo.txt` (new) — written by
  `UPDATE_GOLDEN=1 npm run test:e2e:core`, read before the commit.
- `docs/testing.md`, `docs/restrictions/deletion-safety.md`, `docs/architecture/README.md` — below.

## Produces

```rust
// commander-testing, tree_snapshot.rs
/// A tree as it is on disk: each entry's kind, size, mode, modification time, link target and, for a file of at most
/// 64 KiB, its bytes; never follows a link; a folder it cannot read is recorded as such.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeSnapshot(BTreeMap<PathBuf, EntryState>);        // paths relative to the root; the root itself is ""
impl TreeSnapshot {
    pub fn take(root: &Path) -> Result<TreeSnapshot, ReportError>;
    /// The paths that differ, one per line, `+`, `-` or `~` first, a space, the path; sorted; empty when equal.
    pub fn diff(&self, other: &TreeSnapshot) -> String;
}
/// Private: `Folder { mode, modified }`, `Unreadable { mode, modified }`, `File { size, mode, modified,
/// bytes: Option<Vec<u8>> }` (bytes up to 64 KiB), `Link { target: PathBuf, mode, modified }`. Every value read with
/// `symlink_metadata`; `mode` is `permissions().mode() & 0o7777`; `modified` the metadata's time.
```

```rust
// e2e, browse/probe.rs (existing, unchanged; ruling R11): `Probe::new(<tree>/no-volumes)` — device 1 for every path
// of the case (none is below the missing folder), one fixed space; no report or JSON shows a zone's space.

// e2e, support/mod.rs (ruling R12) — moved, not rewritten; one copy for demo.rs, browse.rs and sandboxes.rs
pub(crate) const GUARD: Duration = Duration::from_secs(10);
/// Waits until both panels are `Ready`, then for the barrier (`activate_panel(Left)`'s `ActivePanelChanged`).
pub(crate) fn settle(engine: &Engine, events: &Receiver<Event>) -> Snapshot;
/// The first event `wanted` accepts, skipping the others; fails the test after `GUARD`.
pub(crate) fn wait_for(events: &Receiver<Event>, wanted: impl Fn(&Event) -> bool) -> Event;
/// Compares `actual` with `fixtures/<golden>` (`golden/demo-peek.txt`, `sandboxes/golden/demo.txt`); `UPDATE_GOLDEN`
/// set rewrites it first. `demo.rs` and `browse.rs` pass `golden/<file>` where they passed `<file>`.
pub(crate) fn assert_golden(actual: &str, golden: &str);
// A test crate that uses only part of `support` (or of `browse/probe.rs`) puts
// `#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]` on that `mod` line
// (`settings.rs`, `browse.rs`, `sandboxes.rs` as needed), never a bare `#[allow]`.

// e2e, sandboxes/run.rs
pub(crate) const NOW: u64 = 1_700_000_000;
/// `fixtures/sandboxes` of the repository, from `CARGO_MANIFEST_DIR`.
pub(crate) fn case_files_folder() -> PathBuf;
/// Every case of `feature`, negatives first as the file has them: the report, or why a case failed.
pub(crate) fn run_feature(feature: &str) -> Result<String, String>;
/// One expectation against the sandbox at `root`: its report text (`home/a.txt size 2048`), or what was found instead.
pub(crate) fn check_expected(root: &Path, expected: &Expected) -> Result<String, String>;
/// A case's tree diff judged by its kind: a negative case must leave it empty.
/// `Ok("tree unchanged")`, `Ok("tree changed\n<diff lines, four spaces in>")`, or `Err` for a changed negative case.
pub(crate) fn judge(kind: CaseKind, diff: &str) -> Result<String, String>;
```

**One case** (`run_case`, private), each in a fresh temporary folder:

1. `FixtureTree::build(&[Node::Folder("sandbox"), Node::File("outside/canary.txt", 6)])`;
   `generate(&case_file, &<tree>/sandbox, Timestamp::from_secs(NOW))`. A guard declared after the tree gives every
   folder of the case file with a `mode` the mode `0o700` back in its `Drop` (a mode change, never a removal), so the
   tree is always removed (review focus 8). When a folder of mode `0o000` can still be read (the tests run as root), the
   feature's test prints `skipped: root reads a folder of mode 000` and returns.
2. `SandboxRoot::open(<tree>/sandbox)`, then `compose(paths, host, Mode::Sandbox { root })`: `paths.data_folder` is
   `DataFolder::open(root.data_folder())`, `home` is `root.home()`, `volumes` is `<tree>/no-volumes` (missing),
   `startup_root` is `root.path()`; `host` is `Host { probe, clock }` with `Arc::new(Probe::new(<tree>/no-volumes))` and
   `Arc::new(FakeClock::at(NOW))`.
3. Wait until both panels are `Ready` and the barrier came back (`support::settle`); remember the names of both
   panels' rows; `before = TreeSnapshot::take(root)`, `outside = TreeSnapshot::take(<tree>/outside)`.
4. Each step, written `step <n> <do> <panel> <argument>` (`open left photos`, `parent right`, `cursor left a.txt`,
   `select left a, b`, `activate right`, `run left demo.peek`): an entry is found by its name in the panel's current
   rows (`engine.snapshot()`), else the case fails "`<name>` is not in the <panel> panel's rows"; the command is
   sent (`open_entry`, `open_parent`, `move_cursor` to the entry, `toggle_select` per name, `activate_panel`,
   `run_action(ActionId::parse(action))`). A refused command is the line `    refused <refusal code>` and nothing is
   awaited. Otherwise the runner waits for the step's end — `open`: the panel's `panel-changed` with listing `Ready`
   on another folder, or its `open-failed`; `parent`: the same, unless the panel was at the zone's root; `run`: a
   `module-shows`, `action-failed` or `operation-finished`; the others: nothing — then for the barrier
   (agent's call 1). Every event before the barrier is a line `    <event_line>`, `panel-changed` included.
5. `judge(case.kind, &before.diff(&TreeSnapshot::take(root)))` (review focus 1 and 4: a negative case is byte for
   byte unchanged); then each `after`: `  after <check_expected>: ok`; then the outside canary unchanged, else the
   case fails "nothing outside the sandbox may change" with the diff.

**The report**: `feature <feature>`, then per case `case <n> <kind>: <name>`, its step lines, `  tree unchanged` (or
`  tree changed` and its diff lines), its `after` lines. A failure names the feature, the case and the step.

**`check_expected`**: `text` — a file whose bytes are the text (`home/r.txt text "old"`); `size` — a file of that
length (`home/a.jpg size 2048`); `folder` — a folder, not through a link (`home/x folder`); `link` — a link whose
target is the text (`home/l link ../x`); `absent` — nothing there, a dangling link counting as there
(`home/gone absent`). Read with `symlink_metadata` and `read_link`, never following a link.

**`lines/mod.rs`** gains `Event::ActivePanelChanged { panel }` → `active-panel-changed panel=<panel:?>` and
`Event::ActionFailed { action, reason }` → `action-failed action=<id> reason=<text_line>`.

## Tests

- `tree_snapshot.rs`, over fixture trees, times set with `File::set_times` to fixed instants (never the wall clock):
  - Negative: `a_changed_byte_differs` (one byte of a 3-byte file: `~ a.txt`), `a_changed_mode_differs`,
    `a_changed_time_differs`, `a_new_entry_differs` (`+ b.txt`; and the other way, `- b.txt`).
  - Positive: `an_untouched_tree_is_equal` (two takes: `diff` empty), `a_link_is_recorded_not_followed` (a link to a
    file outside the tree: its target recorded, the outside file's change not seen),
    `an_unreadable_folder_is_recorded` (mode `0o000`, given `0o700` back by a guard; skipped as root as above).
- `sandboxes.rs`:
  - Negative: `an_expectation_that_does_not_hold_is_reported` (`check_expected` of `size = 5` on a file of 3 bytes:
    `Err` naming the path, 5 and 3; `absent` on an existing file; `link` on a file), `a_change_in_a_negative_case_fails`
    (`judge(CaseKind::Negative, "~ home/a.txt")` is `Err`; `judge(CaseKind::Positive, …)` is `Ok("tree changed…")`).
  - Positive: `the_panels_cases_hold` (`run_feature("panels")` against `panels.txt`), `the_demo_cases_hold`
    (`demo.txt`), `every_case_file_has_its_test` (`CaseFile::features(case_files_folder())` equals the tested list
    `["demo", "panels"]`).
- Every wait is `recv_timeout(GUARD)` on the engine's channel; no `thread::sleep`, no wall clock, no path outside the
  temporary folder; `NO_COMMIT/` and the repository's `sandbox/` are never read.

## Checks

- `cargo nextest run -p commander-testing`
- `npm run test:e2e:core` before `UPDATE_GOLDEN` is set (the moved helpers leave `demo.rs`'s and `browse.rs`'s goldens
  as they are), then once with `UPDATE_GOLDEN=1`, the two new goldens read and `git status` showing no other golden
  changed
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run check:machete`

## Docs

- `docs/testing.md` (ruling R6): "Sandboxes" (owned by 01/03) gains the runner — each case in a temporary folder with an
  outside canary, composed by `commander_app::compose` in sandbox mode on the fixed `Probe` and `FakeClock`, the steps
  by the engine's commands, the barrier, `TreeSnapshot`, a negative case byte for byte unchanged, the `0o000` guard —
  and the `.txt` goldens (`fixtures/sandboxes/golden/<feature>.txt`, `UPDATE_GOLDEN=1 npm run test:e2e:core`); the
  kinds' table gains the row "Sandbox cases" (Rust: `crates/e2e/tests/sandboxes.rs`; the UI cell is 04/03's); "Where
  things live" names `fixtures/sandboxes/`; "Not set up yet" no longer lists sandboxes.
- `docs/restrictions/deletion-safety.md`, "Tests never touch the real home folder": the sandboxes' runner (every
  sandbox a temporary folder, the outside canary checked). 03/01 owns the rule "A development build writes only
  inside a sandbox".
- `docs/architecture/README.md`, the crate table: `commander-testing` names `TreeSnapshot`; the `commander-sandbox`
  row (owned by 01/01) says it is a dev-dependency of `commander-e2e` alone.

## Commit

`test(e2e): every case of every case file runs through the sandbox composition`
