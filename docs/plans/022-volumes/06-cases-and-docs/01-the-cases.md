# 022/06/01 — The cases

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** sandbox, e2e, ui, docs

The disks proved as every feature a person can try is (rules, 6): `fixtures/sandboxes/volumes.toml`, negatives first,
each case on simulated disks of its own whose roots are folders of the sandbox's `home`, with its goldens and its
checklist; `volumes` becomes a feature of the core. A case file learns to hold disks and three steps more. The UI
replays the cases it can. No disk of the Mac is listed, mounted or ejected. The design:
[`../00-design.md`](../00-design.md), "The sandbox cases", "The engine" ("Acts"), "Names", "Acts".

## Consumes

- 01/01: `VolumeKind`, `ZoneAct`, `DiskId`, `DiskInfo`, `DiskError`.
- 02/01: `FakeDisks` (`with`, `plug`, `unplug`), `disk(root, label, kind)`, `startup_volume`, `SpaceProbe`,
  `HostDisks::Simulated`, `Host.space`, `Paths` without `volumes` and `startup_root`, the names of two
  volumes of one label. 02/02: `ZoneView.volume`, `core.operation.refused.read-only-zone`.
- 03/01: the zones' worker. 02/01: `FakeSpace` (`with`). 03/02: `look_again`. 03/03: `Host.slow`.
- 05/01: `FakeDisks::{refusing, acts, assert_kept}` and what a success does to its list; the rule of simulated disks
  (`DiskRule::Simulated`), `DiskError::text`. 05/02: `Engine::act_on_zone`, `CommandError::{ZoneActNotOffered,
  ZoneInUse}`, `Event::ZoneActFailed` and its line in `event_line_in`. 05/03: the tab's button "Eject CARD", `⌘E`.
  05/04: a zone that is `NotMounted`, Mount.
- As built: `Case`, `Step::OpenZone`, `CaseFileError` (`crates/sandbox/src/case_file.rs`); `phone_spec.rs` and
  `phone_checks.rs`, the model of the two new files; `checklist.rs`; `run_with`, `listed_with`, `Player`, `End`,
  `step_words`, `step_side` (`crates/e2e/tests/it/sandboxes/run.rs`); `Seen`, `phones_settle`, `end_step`
  (`sandboxes/run/zones.rs`); `in_order` (`sandboxes/phones.rs`); `event_line_in` (`lines/mod.rs`); `TESTED`,
  `CORE_FEATURES` (`sandboxes.rs`); `CORE_ONLY_STEPS`, `coreOnly`, `caseAnswers`, `zoneNamed`
  (`app/ui/e2e/sandbox-cases.ts`), `play` (`app/ui/e2e/sandboxes.spec.ts`).

## Files

- `crates/sandbox/src/disk_spec.rs` (new) — the disks of a case; `disk_checks.rs` (new) — their checks; `case_file.rs` —
  `Case.disks`, the three steps, the errors; `case_checks.rs` — the calls; `checklist.rs` — their words; `lib.rs`.
- `crates/e2e/tests/it/sandboxes/disks.rs` (new) — `CaseDisks`; `sandboxes/run.rs`, `sandboxes/run/zones.rs` — the host
  of a case with disks, the steps, their ends.
- `crates/e2e/tests/it/sandboxes.rs` — `"volumes"` last in `TESTED` and `CORE_FEATURES`, `the_volumes_cases_hold`.
- `fixtures/sandboxes/volumes.toml` (new); `fixtures/sandboxes/golden/volumes.{txt,json}` (new, by `UPDATE_GOLDEN=1`).
- `app/ui/e2e/sandbox-cases.ts`, `sandboxes.spec.ts`.
- `docs/testing.md`.

## Produces

```rust
// crates/sandbox/src/disk_spec.rs; kebab-case, `deny_unknown_fields`, the derives of `PhoneSpec`
/// A volume the runner simulates. Its root is a folder of the sandbox's `home`.
pub struct DiskSpec {
    /// Its label. Two may have one.
    pub name: String,
    pub kind: DiskKind,
    /// Below `home`; left out for one that is not mounted at the start.
    pub root: Option<String>,
    /// The same for the volumes of one disk; a disk of its own when left out.
    pub device: Option<String>,
    #[serde(default)] pub read_only: bool,
    /// 1 000 000 000 free of 2 000 000 000 when left out.
    pub space: Option<SpaceSpec>,
    /// What the system answers to an act, each once.
    #[serde(default)] pub refuses: BTreeMap<DiskAct, DiskRefusal>,
}
/// `VolumeKind`'s five, in its words on the wire.
pub enum DiskKind { Internal, External, Removable, Network, DiskImage }
/// `ZoneAct`'s three.
pub enum DiskAct { Eject, Unmount, Mount }
/// `in-use-by` names the program `Some program`; `refused` says `Some reason`.
pub enum DiskRefusal { InUse, InUseBy, Refused, NoAnswer }
pub struct SpaceSpec { pub free: u64, pub total: u64 }
impl DiskSpec {
    /// The name of its zone: the label, or the last part of the root where a mounted disk of `all` has the same.
    pub fn zone_in(&self, all: &[DiskSpec]) -> String;
}

// crates/sandbox/src/case_file.rs
pub struct Case { /* … */ #[serde(default, rename = "disk")] pub disks: Vec<DiskSpec> }
pub enum Step { /* … */
    /// Eject, unmount or mount the zone named `zone`, as its tab's button or menu does.
    ZoneAct { panel: Side, zone: String, act: DiskAct },
    /// Pull the disk out, every volume of its device with it; put it back in.
    UnplugDisk { disk: String },  PlugDisk { disk: String },
}
pub enum CaseFileError { /* … */
    #[error("`{case}`: the disk `{disk}` is not valid: {reason}")]
    BadDisk { case: String, disk: String, reason: String },
    #[error("`{case}`: no disk is named `{disk}`")] UnknownDisk { case: String, disk: String },
}
```

- **Checks**: a name is not empty and has no `/`; a root is a plain relative path, a folder the case lays out, in no
  other disk's root and not the same; two disks of one label are both mounted, their roots' last parts different; a
  disk without a root is not read only, has no space and is never mounted or plugged by a step; `free` is at most
  `total`; `unplug-disk` and `plug-disk` name a label only one disk has. `open-zone` and `zone-act` name a zone of the
  case: a phone's or a disk's, else `UnknownZone`, whose words become "nothing has the zone".
- **The checklist** says before the steps: "Proved by the runner on a simulated disk. By hand it needs a disk of your
  own; a development build ejects disk images only." Steps: "In the left panel, eject “CARD”.", "… unmount …",
  "… mount …", "Pull out “CARD”.", "Plug “CARD” in again.".

### The runner

```rust
// crates/e2e/tests/it/sandboxes/disks.rs
/// The disks of one case: the startup disk, whose root is the sandbox, and those of the case file.
pub(crate) struct CaseDisks { /* disks: Arc<FakeDisks>, space: Arc<FakeSpace>, each spec and what it shows */ }
impl CaseDisks {
    pub(crate) fn of(case: &Case, sandbox: &Path) -> Self;
    pub(crate) fn is_empty(&self) -> bool;                   // no disk but the startup one
    /// For the app's host, simulated.
    pub(crate) fn disks(&self) -> Arc<dyn Disks>;
    pub(crate) fn space(&self) -> Arc<dyn SpaceProbe>;
    /// Whether the zones say of every disk what it shows now, its space and that no one is leaving among it.
    pub(crate) fn are_told_by(&self, zones: &[ZoneView]) -> bool;
    /// Plays `unplug-disk` or `plug-disk`; one that changes nothing is the case's mistake.
    pub(crate) fn play(&mut self, step: &Step) -> Result<(), String>;
    /// An accepted act ended well: what the disks show from now on.
    pub(crate) fn acted(&mut self, zone: &str, act: DiskAct);
    /// `FakeDisks::assert_kept`: a case fails when a refusal was never asked for.
    pub(crate) fn assert_kept(&self);
}
```

- **The start**: the runner waits until the snapshot lists every zone of the case with its space, then drops the events
  so far. A case without disks runs on `FakeDisks` with the startup disk alone, so no other golden changes.
- **The end of `zone-act`**: refused, at once. Accepted: the first of its `zone-act-failed` and the disk's change in
  `FakeDisks::acts`; then, as for a phone (`phones_settle`, which becomes `places_settle` and asks both), the zones say
  so, no operation runs, both panels are `Ready`; then the barrier. **Not "no question"**: the step before may have left
  one open, which a refused act keeps. `unplug-disk` and `plug-disk` end in the same way, and there no question is left.
- **One order of lines**: such a step's events go through `in_order`: the question's close, the operation's lines and
  `zone-act-failed`, the last `zones-changed`, the left panel's, the right one's. So "leaving", which may or may not be
  seen before the disk is gone, is never in a golden; `crates/engine`'s tests hold it.
- **Lines**: `zone-act left CARD eject`, `unplug-disk CARD`, `plug-disk CARD`; `zone-act-failed zone=CARD
  reason=<text>`; `zones-changed [CARD, SCANS:core.source.not-mounted]`.
- **The JSON** holds `zones` for a case with disks, as for one with phones. `holds_a_key` fails a case whose golden
  holds `unmounted:` or a `DiskId` of the fake.
- **All roots of a case are on the Mac's one disk**, whatever the case says: between two "volumes" a move is a rename.
  The copy and check between two devices is proved by `crates/operations` and by 06/03, never here.

### The case file

`L`, `R`: the left and the right panel. Each case has its folder `home/n1/` …; a disk **`CARD`** is `removable` with the
root `n1/CARD` and `a.txt` (3 bytes) in it unless said. "mac" is `open L n1`, "card X" `open-zone X "CARD"`. A run is
answered with `confirm` unless said.

| # | Name | Disks | Steps, and what the golden shows |
| --- | --- | --- | --- |
| n1 | nothing is copied to a read-only disk | CARD `read-only` | mac L; card R; cursor `b.txt`; run `copy` → refused before a question, `core.operation.refused.read-only-zone` |
| n2 | nothing is deleted on a read-only disk | the same | card R; cursor `a.txt`; run `trash`, then `delete` → each refused so |
| n3 | nothing is moved off a read-only disk | the same | card L; `open R n3`; cursor `a.txt`; run `move` → refused so; `a.txt` there, nothing in `home/n3` |
| n4 | a disk is not ejected while an operation waits for an answer | | mac L; card R; run `copy`, its question open; `zone-act R CARD eject` → refused `zone-in-use`, naming the operation; answer `cancel` |
| n5 | nor is the other volume of its disk | CARD and `SCANS`, `device = "one"` | the same, `zone-act R SCANS eject` → refused `zone-in-use` |
| n6 | a disk with an open file stays and the reason is told | `refuses = { eject = "in-use" }` | card L; eject → `zone-act-failed`, `core.disk.in-use`; the panel stays, its rows there |
| n7 | the program that holds a disk is named | `in-use-by` | the same, `core.disk.in-use-by` |
| n8 | a disk that does not finish is said to | `unmount = "no-answer"` | unmount → `core.disk.no-answer`; the zone stays |
| n9 | a partition of the Mac's own disk is not ejected | CARD `internal` | card L; eject → refused `zone-act-not-offered` |
| n10 | a disk that is not mounted says how to mount it | `SCANS`, no root | `open-zone R SCANS` → the command is refused: `refused source`, in the JSON with the text `core.source.not-mounted`; no `open-failed`, the panel keeps its folder |
| n11 | a disk pulled out while its question is open gets nothing | | mac L; card R; run `copy`; `unplug-disk CARD` → the question closed, the run failed `core.operation.zone-gone`, the panel home |
| p1 | two disks of one name are told apart | two `CARD`, roots `p1/CARD`, `p1/CARD 1` | `open-zone L CARD`, `open-zone R "CARD 1"`: the rows of each |
| p2 | an eject takes both volumes of a disk | CARD and `SCANS`, `device = "one"` | `open-zone L CARD`, `open-zone R SCANS`; `zone-act L CARD eject` → both gone, both panels home |
| p3 | an unmounted volume leaves its disk, and is mounted again | the same | card L; unmount → `CARD:core.source.not-mounted`, L home, `SCANS` as it was; mount → `CARD` without a notice; card L |
| p4 | a file goes to a disk and back | | mac L; card R; run L `copy` on `b.txt`, then run R `copy` on `a.txt` → each done, the file of each in the other's folder |
| p5 | a read-only disk is copied from | CARD `read-only` | card L; `open R p5`; run `copy` → done |
| p6 | a disk pulled out sends its panel home, and comes back | | card L; `unplug-disk CARD` → L home; `plug-disk CARD`; card L → its rows |
| p7 | a disk image is ejected | `kind = "disk-image"` | `zone-act L CARD eject`, no panel there → the zone gone, the panels as they were |
| p8 | a network disk is ejected, never only unmounted | `kind = "network"` | card L; unmount → refused `zone-act-not-offered`; eject → gone, L home |

- p4 in full: mac L; card R; cursor L `b.txt`; run L `copy`; `confirm`; then cursor R `a.txt`; run R `copy`;
  `confirm`. `home/p4/CARD/b.txt` and `home/p4/a.txt` are there.
- A negative case leaves the sandbox byte for byte; a refused act or an act that failed is no change.
- The keys and the place of a refusal are those of the steps that built them; where this table and a built step differ,
  the step is right and the table is corrected in this commit, never the golden alone.
- A volume that does not answer and the last listing are no cases: they need a source that is held, which the tests of
  03/03 and 03/04 have.

### The UI

- `SandboxStep` gains `zone-act` (`panel`, `zone`, `act`) and the core-only `unplug-disk`, `plug-disk`. `coreOnly` is
  true for a `zone-act` of `unmount` or `mount` too: both are in the native menu alone, whose flow 05/03 and 05/04 test.
- An `eject` is played by `⌘E` when the step's panel shows that zone, else by the tab's button "Eject CARD" in that
  panel; either sends `act_on_zone` with the zone's id and `eject`. Then the refusal or the failure in the notice line,
  or the zones the core sent last and the rows of each panel that went home.
- `caseAnswers` gains `actOnZone` (`zone-act`), answered as `run` is. An open question takes the keys: n4 and n5 cannot
  be given by a person, as the dialog is modal; `playable` says so of a `zone-act` while a question is shown, and the
  replay passes over it.
- Replayed: all but n8, n11, p3, p6 and p8.

## Tests

- `crates/sandbox/src/case_file.rs`, negative: `rejects_a_disk_whose_root_climbs_out`,
  `rejects_a_disk_whose_root_is_no_folder_of_the_case`, `rejects_a_disk_inside_another`,
  `rejects_two_disks_of_one_name_and_one_last_part`, `rejects_space_of_a_disk_that_is_not_mounted`,
  `rejects_more_free_than_there_is`, `rejects_a_step_that_names_no_disk`, `rejects_an_act_on_a_zone_no_disk_has`,
  `rejects_a_mount_of_a_disk_without_a_root`. Positive: `reads_a_disk_with_its_refusals`,
  `two_disks_of_one_name_have_zones_of_their_own`, `every_case_file_of_the_repository_is_valid` (with `volumes`).
- `crates/sandbox/src/checklist.rs`, positive: `a_disks_case_says_what_it_needs_by_hand`.
- `crates/e2e/tests/it/sandboxes.rs`, negative: `a_refusal_of_a_disk_never_asked_for_fails_the_case`,
  `a_key_of_a_disk_that_reaches_a_golden_fails_the_case`. Positive: `the_volumes_cases_hold`,
  `every_case_file_has_its_test`, `every_registered_module_has_a_case_file`.
- `app/ui/e2e/sandboxes.spec.ts`, the cases above.

## Checks

- `cargo nextest run -p commander-sandbox`
- `npm run test:e2e:core` (fails only for the missing goldens), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the two goldens
  read against the table, `git status` shows **no other golden changed**, then `npm run test:e2e:core` again
- `for i in $(seq 20); do cargo nextest run -p commander-e2e the_volumes_cases_hold || break; done`: twenty times the
  same (the zones, the space and the acts have threads of their own)
- `npm run test:e2e:ui`, every screenshot unchanged
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `taplo fmt --check`
- `npm run lint:ts`, `npm run lint:code`, `npx knip`, `npm run check:typos`
- `npm run sandbox -- volumes` once: `EXPECTED.md` lists the nineteen cases

The app is not started: it would list the Mac's own disks.

## Docs

`docs/testing.md`, "Sandboxes": `[[case.disk]]` with its keys, the three steps and their ends, the order of lines, that
the roots are folders of one disk; `volumes.toml`, 11 negative and 8 positive cases, which of them the UI replays;
`CORE_FEATURES` with `volumes`.

## Commit

`test(sandbox): the disks' cases`

## Pre-flight

- **The order of the refusals**, as the steps build it. An operation: busy, not listed, the place is gone; then closed
  (leaving, not mounted), not answering, read only. n1 to n3 meet read only alone. An act: the zone unknown, something
  being done already, not offered, in use. n4 and n5 meet "in use", n9 and p8 "not offered".
- n1 and n3 differ from a refusal by the executor (`core.operation.refused.read-only`): the key must be
  `read-only-zone`, and no question is asked.
- `Host.slow` of the runner is `SlowLimits { listing: Duration::MAX }` (03/03), for p8.
- Two disks of one label or of one device: the runner gives each its own `id`, the same `device` where the case says so.
- p3 rests on 05/02: an unmount takes its own zone alone, so `SCANS` stays and its panel with it.
- The runner waits by `are_told_by`, not by `settle_with_space`: `SCANS` without a root never has a space.
