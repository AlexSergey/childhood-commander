# 005/03/07 — The composition

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** app, operations, docs

The executor goes behind the guard in every composition: `GuardedOperations::new(reach.clone(),
Arc::new(Executor::new(reach, ports)))`, the ports being the Trash chosen by the mode (the sandbox's, the refusing
one for a dry run, the system's in a release build), `DiskCopier` and `Host.volumes`. The stand-in `NoOperations`,
`adapters.rs` and the hack "No file operations until plan 005" are removed. The composition's tests now prove real
acts in a sandbox and nothing in a dry run. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The
executor": the guard in front, "The app and the UI": `compose`, "Tests": app); agent's call 8 of the design; agent's
call 12 of [the plan](./readme.md); review focus 4 of [the global plan](../readme.md).

## Consumes

Steps 03/01–03/06: `Executor`, `DiskPorts`, every operation acted. Plan 02: `SandboxTrash::new(root, volumes)`,
`RefusingTrash`, `commander_macos::MacTrash`, `DiskCopier`, `Host.volumes` (`Host::system()` with `LocalVolumes`).
Plan 004: `compose`, `Mode`, `Reach`, `GuardedOperations`, `compose/tests.rs` (`fixture`, `sandbox`, `run`,
`report`).

## Files

- `app/tauri/src/compose.rs` — the reach is cloned into the executor; the ports by mode; `NoOperations` gone; the doc
  comments of `compose` and `Composition.operations` name the executor.
- `app/tauri/src/compose/trash.rs` (new) — the Trash of each mode.
- `app/tauri/src/adapters.rs` — removed; `app/tauri/src/lib.rs` — `mod adapters;` removed.
- `app/tauri/Cargo.toml` — `commander-macos = { path = "../../crates/macos" }` (the release Trash).
- `app/tauri/src/compose/tests.rs` — below.
- `docs/hacks/README.md`, `docs/architecture/README.md`, `docs/restrictions/deletion-safety.md` — below.

## Produces

```rust
// app/tauri/src/compose/trash.rs
/// Which Trash a mode gets: the sandbox's (it stands in for a volume without a Trash through `Volumes`), none for a
/// dry run (it acts on nothing), the system's in a release build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrashChoice { Sandbox, Refusing, #[cfg(not(debug_assertions))] System }
pub(crate) fn trash_choice(mode: &Mode) -> TrashChoice;
pub(crate) fn trash_for(mode: &Mode, volumes: &Arc<dyn Volumes>) -> Arc<dyn Trash>;
```

```rust
// app/tauri/src/compose.rs, in `compose`
let trash = trash_for(&mode, &host.volumes);
let ports = DiskPorts { trash, copier: Arc::new(DiskCopier), volumes: Arc::clone(&host.volumes) };
let executor: Arc<dyn Operations> = Arc::new(Executor::new(reach.clone(), ports));
let operations: Arc<dyn Operations> = Arc::new(GuardedOperations::new(reach, executor));
```

`MacTrash` is constructed only in `trash_for`'s `System` arm, compiled only without `debug_assertions`; no test
calls it.

## Tests

`app/tauri/src/compose/tests.rs` (and the `trash.rs` unit tests); `run` answers with a `ScriptedQuestions` given per
test.

- Negative:
  - `the_dry_run_composition_refuses_to_act_and_logs` (kept: a new folder answered `new` is logged
    `make-folder`, nothing made).
  - `the_dry_run_logs_a_new_file_and_a_rename` (`MakeFile { name: "New file" }` and a `Move` with `As`: two records
    `make-file` and `rename`, nothing changed).
  - `the_sandbox_composition_refuses_a_path_outside` (kept).
  - `a_damaged_marker_refuses_every_act_after` (kept: now a make-folder after the marker is damaged is refused by the
    executor's own admit, not only by the guard).
  - `a_dry_run_gets_the_refusing_trash` (`trash_choice(&Mode::DryRun { log: None })` is `Refusing`).
  - `cancel_on_the_question_changes_nothing_in_the_sandbox` (a copy of `home/a.txt` to `home/b/`, Cancel: the
    sandbox's tree unchanged).
- Positive:
  - `an_admitted_new_folder_is_made` (replaces `an_admitted_act_reaches_the_executor`: `MakeFolder { parent: home,
    name: "New folder" }` answered `left`: `home/left` is a folder, `land_on` `left`).
  - `a_copy_in_the_sandbox_writes_the_file` (`home/a.txt` "abc" into `home/b`: `home/b/a.txt` "abc").
  - `the_sandbox_trash_takes_a_deleted_item` (Trash of `home/a.txt` answered Confirm: `home/.Trash/a.txt`).
  - `a_sandbox_gets_the_sandbox_trash` (`trash_choice` is `Sandbox`).
  - `the_release_composition_uses_the_mac_trash` (`#[cfg(not(debug_assertions))]`: `trash_choice(&Mode::Release)` is
    `System`; the Trash itself is not called).
  - `each_mode_names_its_build`, `module_ids_lists_demo_in_a_debug_build` (kept).

## Checks

- `cargo nextest run -p commander-app -p commander-operations`
- `cargo check -p commander-app --release`, `cargo clippy -p commander-app --release -- -D warnings`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run check:machete`, `npm run test:e2e:core` (no golden changes: no case runs an
  operation yet)
- `npm run pre-push` (the end of plan 03)

## Docs

- `docs/hacks/README.md`: "No file operations until plan 005" removed.
- `docs/architecture/README.md`: "No file operations yet" replaced by the executor behind the guard in every mode;
  "Development builds and sandboxes": the Trash by mode (sandbox, refusing in a dry run, the system's in a release);
  the `commander-operations` row "built" (the executor, the single deletion point, the ports' adapters it composes).
- `docs/restrictions/deletion-safety.md`, "A development build writes only inside a sandbox": the executor admits each
  act again (`Reach::admit`), behind the guard; "Tests never touch the real Trash": `MacTrash` composed only in a
  release build, no test calls it.

## Commit

`feat(app): compose the executor behind the guard in every mode`
