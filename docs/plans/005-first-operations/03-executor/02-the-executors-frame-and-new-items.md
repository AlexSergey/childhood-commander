# 005/03/02 — The executor's frame and new items

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** operations, core, docs

The executor's frame — `Executor`, `DiskPorts`, the run's private context and the phases told in the progress — runs
its first two operations: a new folder and a new file. The module's start name (a plain name, never empty) is
proposed in `name_question`; the answered name is checked against the destination's limits, admitted again right
before the create and created exclusively (`mkdirat`, `openat` with `O_EXCL`), never replacing; a name taken
meanwhile asks again; a read-only volume refuses the run; the report lands on the new name. Nothing composes the
executor yet, and nothing here deletes or renames. The design: [`../00-design.md`](../00-design.md),
"Implementation" ("The executor": the frame, the phases, "New folder, new file"); agent's call 9 of the design;
agent's calls 5 and 6 of [the plan](./readme.md); review focus 1 and 6 of [the global plan](../readme.md).

## Consumes

Step 03/01: the widened ban (`mkdirat` and `openat` are not banned). Plan 01: `Operation::{MakeFolder, MakeFile}`
(`parent`, `name`: a plain, non-empty start name), `Operation::kind()`, `OperationProgress { phase, items_done,
items_total, bytes_done, bytes_total, current, seconds_left }`, `Phase`, `OperationReport { items_done, bytes_done,
lines, dry_run, land_on, written_to }` (`Default`), `name_question`, `NamePurpose::{NewFolder, NewFile}`. Plan 02: the
core's `Trash`, `Copier`, `Volumes`, `VolumeFacts` (`read_only`, `limits`), `DestinationLimits::check_name`,
`LimitProblem::text`, `CopyError` (`text`); `DiskCopier`; `FakeTrash::new`, `FakeCopier::new`, `FakeVolumes::with`,
`apfs_volume`. Plan 006: `NameSet`, `NameProblem::Taken`, `FieldProblem`, `Question::with_problems`, `Values::text`,
`ScriptedQuestions` (`questions`), `ScriptedReply`, `FieldAnswer`. Plan 004: `Reach`, `Admitted`, `Role`,
`ReachError::text`, `SandboxRoot`, `SandboxMarker::render`, `FixtureTree`, `Node`, `TreeSnapshot`.

## Files

- `crates/operations/src/executor.rs` (new) — `Executor`, `DiskPorts`, `impl Operations`, the private `Run`.
- `crates/operations/src/executor/make.rs` (new).
- `crates/operations/src/lib.rs` — `mod executor;`, `pub use executor::{DiskPorts, Executor};`; the crate's doc
  comment names the executor.
- `crates/operations/Cargo.toml` — the description drops "the executor comes with plan 005"; `[dev-dependencies]`
  keep `commander-testing`.
- `crates/core/src/texts.rs`, `crates/core/locales/en.json` — `core.operation.refused.read-only` ("The destination is
  read only; nothing was done."), the first key the executor emits (plan's call 13).
- `crates/operations/tests/support/mod.rs` (new), `crates/operations/tests/make.rs` (new).
- `docs/architecture/README.md` — below.

## Produces

```rust
// crates/operations/src/executor.rs
/// The ports of the executor.
pub struct DiskPorts { pub trash: Arc<dyn Trash>, pub copier: Arc<dyn Copier>, pub volumes: Arc<dyn Volumes> }
/// Runs every operation on the disk the reach admits; each act's paths admitted again right before it.
pub struct Executor { reach: Reach, ports: DiskPorts }   // `runs: AtomicU64` comes with the temporary names (03/05)
impl Executor { pub fn new(reach: Reach, ports: DiskPorts) -> Executor; }
impl Operations for Executor { fn run(…) -> Result<OperationReport, OperationError>; }
impl fmt::Debug for Executor   // the reach only, `finish_non_exhaustive`
impl fmt::Debug for DiskPorts  // `finish_non_exhaustive`

/// One run's context (private): the ports, the token, the sink, the asker and the report so far.
struct Run<'a> {
    reach: &'a Reach, ports: &'a DiskPorts, cancel: &'a CancelToken,
    progress: &'a mut dyn ProgressSink, questions: &'a dyn Questions,
    report: OperationReport, items_total: Option<u64>, bytes_total: Option<ByteSize>,
}
impl Run<'_> {
    fn admit(&self, path: &Path, role: Role) -> Result<Admitted, OperationError>;   // ReachError → Refused { reason: error.text() }
    fn tell(&mut self, phase: Phase, current: Option<&OsStr>);                    // `seconds_left: None`, the engine fills it
    fn stop_if_cancelled(&self) -> Result<(), OperationError>;                    // `Cancelled { report }`
    fn ask(&self, question: Question) -> Result<Reply, OperationError>;           // Unanswered → Cancelled { report }
}
```

`Run` holds only what this step reads; later steps add what they first read: `line` and `policies: RunPolicies` with
the delete (03/03), `number` (the run number) with the temporary names (03/05). `Executor::run` makes the `Run` and
dispatches on the operation: `MakeFolder` and `MakeFile` to `make::run`; `Copy`, `Move` and `Delete` answer
`Err(OperationError::Unavailable)` until steps 03–06 (no composition holds the executor before 07).

**New folder, new file** (`make.rs`, `pub(crate) fn run(run: &mut Run, purpose: NamePurpose, parent: &Location,
name: &str) -> Result<OperationReport, OperationError>`):

1. `tell(Planning, None)`; `parent` admitted `Role::Existing` and read with `symlink_metadata` (a folder, not a link,
   else `Refused` with the reach's text); `run.ports.volumes.facts(parent)`: `read_only` → `Refused` with
   `core.operation.refused.read-only`, `Unreadable` → `Refused` with the reach's `Unreadable` text; `taken` = the
   folder's names now, each `to_string_lossy`, in a `NameSet`.
2. `tell(Confirming, None)`; `name_question(purpose, name, kind, taken)` (`kind` `Folder` or `File`; `name` the
   module's start name, proposed as it is); Cancel ends the run `Cancelled` with an empty report.
3. The answered name checked with `facts.limits.check_name`: refused → the same question asked again
   `with_problems(vec![FieldProblem { field: name, text: problem.text(answer) }])`, the answer as the field's value.
4. `stop_if_cancelled`; `tell(Acting, Some(answer))`; the path `parent.join(<answer>)` admitted `Role::New` right
   before the act (the new item's path, never the parent: the reach never admits `home` itself; the plan's own admission
   is `parent.join(<start name>)`, also `Role::New`, as built); the parent opened `O_DIRECTORY | O_NOFOLLOW`;
   `mkdirat(dir, answer, 0o777)` or `openat(dir, answer, O_CREAT | O_EXCL | O_WRONLY | O_NOFOLLOW | O_CLOEXEC, 0o666)`
   then closed.
5. `EEXIST`: `taken` read again and the same question asked again `with_problems(vec![FieldProblem { field: name,
   text: NameProblem::Taken.text(answer) }])`, the answer as the field's value; any other error fails the run
   `Failed { reason: <CopyError>.text(answer), report }` (`PermissionDenied` → `CopyError::PermissionDenied`,
   `StorageFull` → `NoSpace`, else `Failed { kind }` with the IO error's kind name).
6. Done: `items_done = 1`, `land_on = Some(<answer>)`.

```rust
// crates/operations/tests/support/mod.rs — shared by every executor test file of this plan
pub struct Sandbox { pub tree: FixtureTree, pub root: SandboxRoot }
/// `<tree>/sandbox` with a valid marker, `home/`, `home/.Trash/`, `.commander-data/`, then `nodes` under `home/`.
pub fn sandbox(nodes: &[Node<'_>]) -> Sandbox;
impl Sandbox {
    pub fn home(&self, relative: &str) -> PathBuf;                 // under the canonical root
    pub fn at(&self, relative: &str) -> Location;                 // zone 1
    pub fn executor(&self, ports: DiskPorts) -> Executor;         // `Reach::Sandbox(root.clone())`
}
/// `FakeTrash::new()`, `FakeCopier::new(Arc::new(DiskCopier))`, `FakeVolumes` answering `apfs_volume(1)` for the
/// sandbox (`commander-testing`'s helper, never a copy of it).
pub fn fakes(sandbox: &Sandbox) -> (DiskPorts, Arc<FakeTrash>, Arc<FakeCopier>);
/// Runs `operation` with a fresh token and a recording sink, asking `questions`.
pub fn run(executor: &Executor, operation: &Operation, questions: &dyn Questions) -> Ran;
pub struct Ran { pub result: Result<OperationReport, OperationError>, pub progress: Vec<OperationProgress> }
/// A Confirm answer with field values (`name`, `destination`, `only`, `verify`).
pub fn confirm(values: &[(&str, FieldValue)]) -> ScriptedReply;
/// Answers by script, but first runs `change` once, when question number `at` (from 0) is asked (plan's call 5).
pub struct Meanwhile<F: FnOnce() + Send> { … }   // implements `Questions`
impl<F: FnOnce() + Send> Meanwhile<F> {
    pub fn new(replies: Vec<ScriptedReply>, at: usize, change: F) -> Self;
    pub fn questions(&self) -> Vec<Question>;    // every question asked, in order
}
```

A test reads the asked questions from its `ScriptedQuestions` or `Meanwhile`. `make.rs` declares `mod support;` with
or without the dead-code expectation as [the plan](./readme.md) says.

## Tests

`crates/operations/tests/make.rs` (`support::sandbox`, `fakes`):

- negative `cancel_on_the_name_question_changes_nothing` (Cancel: `Cancelled`, the tree unchanged by `TreeSnapshot`),
  `a_new_file_never_replaces` (`home/a.txt` "old" exists; the question answered `a.txt` — refused by the field's
  `NewName` rule, the next scripted answer `b.txt` creates `b.txt`, `a.txt` still "old"),
  `make_folder_asks_again_on_a_taken_name` (a `Meanwhile` makes `home/new` after the question is asked; the answer `new`
  meets `EEXIST`; the second question carries the problem `core.field.problem.taken` under `name` and the value `new`;
  the answer `new 2` makes it), `a_dot_name_is_refused_under_its_field` (`.`, then `a/b`: both refused by `check`,
  nothing made), `a_parent_through_a_link_is_refused` (the parent's folder replaced by a link: `Refused` with
  `core.operation.refused.through-link`), `a_read_only_volume_refuses_a_new_folder` (`FakeVolumes` answering `read_only:
  true`: `Refused` with `core.operation.refused.read-only`, no question), `a_name_the_volume_refuses_is_asked_again`
  (`FakeVolumes` with `DestinationLimits::of("msdos", Some(255), Some(false), Some(32))`: `a:b` asked again under `name`
  with `core.report.refused.invalid-character`, then `ab` made).
- positive `makes_a_folder_and_lands_on_it` (`items_done` 1, `land_on` `new`, a folder of mode `0o777 & !umask`),
  `makes_an_empty_file_and_lands_on_it` (size 0), `the_phases_are_told_in_order` (`Planning`, `Confirming`,
  `Acting`), `the_start_name_is_proposed` (`MakeFolder { name: "New folder" }`: the asked question equals
  `name_question(NewFolder, "New folder", Folder, taken)`; Confirm makes `New folder`).

## Checks

- `cargo nextest run -p commander-operations -p commander-core`
- `cargo check -p commander-operations --release`
- `cargo clippy --workspace --all-targets -- -D warnings` (no field or method of `Run` unread), `cargo fmt --all
  --check`
- `npm run check:crate-deps`, `npm run check:machete`

## Docs

`docs/architecture/README.md`, the `commander-operations` row: the executor's frame (new folder, new file; the rest
with plan 005's next steps); the row stays "built in part".

## Commit

`feat(operations): the executor's frame, the new folder and the new file`
