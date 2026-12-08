# 005/04/03 — The case file grows

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-08 · **Modules:** sandbox, macos, repo, docs

What `file-operations.toml` needs to say that today's case file cannot: a simulated volume for the whole case
(`[case.volume]`: its file system, case rule, name length, file size limit, read-only, whether it has a Trash), a locked
file and a FIFO laid out by the generator, and two more things an expectation can check (the permission bits and the
locked flag). The checklist of `EXPECTED.md` marks a case with a volume as proved by the runner only. Nothing runs the
new fields yet: step 04's runner reads them. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The
sandbox cases": `Case.volume`, `Expected.mode|locked`; "Tests": sandbox); agent's call 19 of the design; agent's calls 6
and 11 of [the plan](./readme.md); review focus 3, 4 and 5 of [the global plan](../readme.md).

## Consumes

Plan 004: `CaseFile`, `Case`, `FileSpec`, `Expected`, `case_checks::check`, `generate`, `checklist`, `CaseFileError`.
Plan 02: `commander_macos::{set_flags, UF_IMMUTABLE, is_locked}` (`set_flags(fd, flags)`, the safe wrapper of
`fchflags`), `rustix` in the workspace.

## Files

- `crates/sandbox/src/case_file.rs` — `VolumeSpec`, `FifoSpec`; `Case.volume`, `Case.fifos`; `FileSpec.locked`;
  `Expected.mode`, `Expected.locked`; new `CaseFileError` variants.
- `crates/sandbox/src/case_checks.rs` — the checks below.
- `crates/sandbox/src/generate.rs` — a locked file locked after it is written (and its time set) with
  `set_flags(fd, UF_IMMUTABLE)`; a FIFO made with
  `rustix::fs::mknodat(dir, name, FileType::Fifo, Mode::from(0o644), 0)`; both recorded like a file.
- `crates/sandbox/src/checklist.rs` — the lines below.
- `crates/sandbox/Cargo.toml` — `commander-macos = { path = "../macos" }`, `rustix.workspace = true`.
- `scripts/check-crate-deps.ts` — the table's row `['commander-sandbox', ['commander-core', 'commander-macos']]`;
  `scripts/check-crate-deps.test.ts` — `allows the sandbox crate on the core and macos` (replacing `allows the
  sandbox crate on the core`), the negative `refuses the sandbox crate depending on the engine` kept.
- `docs/testing.md`, `docs/architecture/README.md`, `docs/architecture/modules.md` — below.

## Produces

```rust
// crates/sandbox/src/case_file.rs
pub struct Case {
    // … as today, then:
    /// The volume the runner simulates for every path of the case; `None` is the real one.
    pub volume: Option<VolumeSpec>,
    /// The FIFOs to make.
    #[serde(default, rename = "fifo")] pub fifos: Vec<FifoSpec>,
}
/// A simulated volume; a key left out takes the value of the sandbox's own volume.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct VolumeSpec {
    pub file_system: Option<String>,      // `msdos`, `exfat`, `ntfs`, `apfs`, a driver's name
    pub case_sensitive: Option<bool>,
    pub name_max: Option<u32>,
    pub file_size_bits: Option<u32>,
    pub read_only: Option<bool>,
    pub trash: Option<bool>,
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct FifoSpec { pub path: String }
pub struct FileSpec { /* … as today, then: */ pub locked: Option<bool> }   // `uchg` set after the file is written
pub struct Expected {
    // … as today, then:
    /// The permission bits, at most `0o777`, read without following a link.
    pub mode: Option<u32>,
    /// Whether the `uchg` flag is set.
    pub locked: Option<bool>,
}
```

New `CaseFileError` variants: `ModeOutOfRange { case, path, mode }` (an `Expected.mode` or a `DirSpec`/`FileSpec`
`mode` over `0o777`), `BadVolume { case, reason }` (`name-max` 0 or over 1024, `file-size-bits` not 32–64, an empty
`file-system`), `NothingToCheck { case, path }` (an `Expected` with none of its checks, extended to count `mode` and
`locked`). An unknown key under `[case.volume]` is refused by serde (`deny_unknown_fields`), its message naming the
key. A FIFO path is a laid-out path: under `home/`, not in the Trash, not twice in the file (the existing checks).

**The checklist** (`EXPECTED.md`): a case with a volume opens with the line "Proved by the runner; trying it by hand
needs a disk of this kind: `<file-system>`, case <sensitive|insensitive>, names up to `<name-max>`, files up to
`<size>`, <read only>, <no Trash>." (only the keys given); with `trash = false` it adds "On such a disk, check by hand
that the system's Trash refuses the item and the no-Trash question is asked: no test reaches a real volume without a
Trash."; a locked file adds "`<path>` is locked: to remove it, run
`chflags nouchg <path>` first."; a FIFO "`<path>` is a FIFO: never open it."; an `Expected.mode` reads "`<path>` has
the permissions `<rwx…>`", `locked` "`<path>` is still locked".

## Tests

- `crates/sandbox/src/case_file.rs` / `case_checks.rs`, negative:
  `rejects_an_unknown_volume_key` (`[case.volume] colour = "red"`: refused, the message names `colour`),
  `rejects_a_mode_over_0o777_in_expect` (`mode = 0o1777` in `after`: `ModeOutOfRange`),
  `rejects_a_name_max_of_zero` (`BadVolume`), `rejects_a_fifo_in_the_trash` (`InTrash`),
  `rejects_a_fifo_path_written_twice` (`PathTwice` with a file of the same path).
- positive: `reads_a_volume` (every key: the `VolumeSpec` equals the written one; no key: `Some(VolumeSpec::default())`
  for an empty table, `None` without one), `reads_a_locked_file_and_a_fifo`, `reads_mode_and_locked_in_expect`.
- `crates/sandbox/src/generate/tests.rs`, negative `a_locked_file_is_locked_after_its_content` (its bytes are the
  text and `is_locked(st_flags)`; a drop guard clears it so the temporary folder is removed); positive
  `makes_a_fifo_never_opening_it` (`symlink_metadata` is a FIFO; generation returns: nothing opened it).
- `crates/sandbox/src/checklist.rs`, negative `a_case_without_a_volume_has_no_runner_mark`; positive
  `a_case_with_a_volume_is_marked_runner_only` (the line names `msdos`, case insensitive, `4 GB`, no Trash, and the
  by-hand check of the system's Trash follows),
  `a_locked_file_says_how_to_remove_it`, `mode_and_locked_have_their_sentences`.
- `scripts/check-crate-deps.test.ts`: positive `allows the sandbox crate on the core and macos`.

## Checks

- `cargo nextest run -p commander-sandbox`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run check:crate-deps`, `npm run test:scripts`, `npm run check:machete`
- `npm run test:e2e:core` (no golden changes: no case file uses the new fields yet)

## Docs

- `docs/testing.md`, "Sandboxes": the case file's `[case.volume]` (every key, simulated by the runner's
  `FakeVolumes`, a case with it marked runner-only in `EXPECTED.md`), `[[case.fifo]]`, `locked` on a file,
  `Expected.mode` and `Expected.locked`.
- `docs/architecture/modules.md`, "`fixtures/sandboxes/<id>.toml`": the volume, the FIFO, the locked file and the two
  new checks, one line each.
- `docs/architecture/README.md`, "Crates": `commander-sandbox` depends on the core and `commander-macos` (the locked
  flag); the dependency table of `check-crate-deps.ts` says so.

## Commit

`feat(sandbox): a simulated volume, locked files, FIFOs and permission checks in the case file`
