# 022/02/02 — Kinds and read only

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, engine, system, testing, e2e,
app, ui, docs

A zone that is a volume says what it is on and whether it is read only. The tab shows the kind's icon and a lock, its
bubble says both in words, and the engine refuses an operation that would write to a read-only volume before anything is
planned. The design: [`../00-design.md`](../00-design.md), "The core: disks", "The engine" ("Refused when accepted"),
"The IPC and the UI", "Privacy and access", "Dictionary keys"; agent's calls 6 and 7.

**After this step** a delete and a move from a read-only volume are refused at once; today only its destination is
looked at, and by the executor.

## Consumes

- 02/01: `LocalZones` over `Disks`, `FakeDisks`, `disk`, `startup_volume`, `ZoneInfo.epoch`.
- 01/01: `VolumeKind`, `ZoneAct`, `DiskInfo { device, kind, read_only, startup }`.
- As built: `operations::request`, `Operation::locations`, `ZoneTable::views`, `OPERATION_REFUSED_READ_ONLY_ZONE` (in
  the dictionary since plan 023, without the quotation marks), `SpaceProbe`.

## Files

- `crates/core/src/`: `zone.rs`, `disks.rs` (`VolumeKind::text`, `VolumeKind::acts`), `operation.rs` (`written`),
  `texts.rs`, `lib.rs`; `crates/core/locales/en.json`.
- `crates/system/src/local_zones.rs`; `crates/engine/src/zones.rs`, `operations.rs`.
- Every literal of `ZoneInfo` (the list of 02/01) takes `volume: None`.
- `app/tauri/Info.plist` (new), `app/tauri/tests/config.rs`.
- `app/ui/src/ipc/bindings.generated.ts` (by its command), `logic/models.ts`, `logic/use-zone-tabs.ts`,
  `locales/en.json`, `themes/modern/{zone-tabs,zone-notice,icons}.tsx`, `themes/modern/zone-tabs.css`,
  `test/plain-kit/index.tsx`, `test/fixtures.ts`, `e2e/fixtures/browse.ts`; the tests beside them,
  `themes/modern/modern.test.tsx`.
- `fixtures/sandboxes/golden/android.json` (its zones gain `"volume": null`).

## Produces

```rust
// crates/core/src/zone.rs
/// What a volume is, for its tab; `None` for the startup disk, a phone, a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VolumeInfo { pub kind: VolumeKind, pub read_only: bool,
    /// The same for the volumes of one whole disk.
    pub device: String,
    /// What can be done to it as a whole.
    pub acts: Vec<ZoneAct> }
pub struct ZoneInfo { /* as today, then: */ pub volume: Option<VolumeInfo> }
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VolumeView { pub kind: VolumeKind, pub read_only: bool, pub can_eject: bool, /// Its kind, worded.
    pub what: Text }
pub struct ZoneView { /* as today, then: */ pub volume: Option<VolumeView> }

// crates/core/src/disks.rs: VolumeKind gains Serialize, TS and #[serde(rename_all = "kebab-case")]
impl VolumeKind {
    /// `core.volume.<kind>`.
    pub fn text(self) -> Text;
    /// What a mounted volume of this kind can be asked: `Network`: `[Eject]`; `External`, `Removable`, `DiskImage`:
    /// `[Eject, Unmount]`; `Internal`: none.
    pub fn acts(self) -> &'static [ZoneAct];
}

// crates/core/src/operation.rs
impl Operation {
    /// The places it changes: the destination; of a move, a move to a new folder and a delete, the items too.
    pub fn written(&self) -> Vec<&Location>;
}

// crates/engine/src/operations.rs
/// Why `operation` is refused before it is planned, by the zones it names; the first place it writes decides.
fn refused_by_zones(zones: &ZoneTable, operation: &Operation) -> Option<Text>;
```

```ts
// app/ui/src/logic/models.ts
export type VolumeModel = {
  readonly kind: VolumeKind;
  readonly readOnly: boolean;
  /** Its kind in words. */
  readonly what: string;
};
export type ZoneTabModel = { /* as today, then: */ readonly volume: null | VolumeModel };
// app/ui/src/themes/modern/icons.tsx: IconName gains 'card', 'disk-image', 'network'
export const iconForZone: (zone: Pick<ZoneTabModel, 'kind' | 'volume'>) => IconName;
```

The wire form of a volume's view is the design's without `"mounted"`, which 05/04 adds, with `"canEject"` already true
where `acts` holds `Eject`; the UI has no use for it before 05/03 and leaves it out of `VolumeModel`.

| Key | English |
| --- | --- |
| `core.volume.internal` | Disk in this Mac |
| `core.volume.external` | External disk |
| `core.volume.removable` | Removable disk |
| `core.volume.network` | Network disk |
| `core.volume.disk-image` | Disk image |
| `core.operation.refused.read-only-zone` | “{zone}” is read only; nothing was done. (changed: the quotation marks) |
| `ui.zone.read-only` | Read only |

**The startup disk is never read only**: its `volume` is `None`, whatever its `DiskInfo` says (01/01 leaves its mount's
mark out too).

**The refusal.** In `request`, under the lock, after `check_listed` and `places_of`: a place of `written()` in a zone
whose `volume` is read only ends it `OperationOutcome::Refused` with `{zone}` the zone's name. No port is called, no
name is kept for Restore, no `OperationStarted` is sent. "Busy", "not listed" and "the place is gone" come before it, as
today. 03/03 and 05/02 put their reasons into the same function **before** this one: closed, not answering, read only. A
copy **from** such a volume goes on. The executor's own looks (`plan.rs`, `make.rs`, `write.rs`, `transfer.rs`) stay as
they are: they guard a destination alone, a folder typed in the question or a volume that became read only since.

**The tab.** Icons: `removable` `card`, `network` `network`, `disk-image` `disk-image`, `external` and `internal` the
`volume` of today. A read-only volume has the icon `lock` after its name. The bubble of a volume shows on hover and on
the keyboard's focus even when its name fits: the cut name, the kind, "Read only", the notice, each a paragraph; its
tone is `warning` only with a notice. The same lines are the tab's accessible description (the hidden text that
`aria-describedby` names today), so the lock is not told by its drawing alone. The plain kit writes them as text.

**`app/tauri/Info.plist`**: `NSRemovableVolumesUsageDescription` and `NSNetworkVolumesUsageDescription`, both "To show
and copy the files on this disk when you open it." Tauri merges the file beside its config into the bundle's own.

## Concurrency: what the tests must prove

| Risk | Rule |
| --- | --- |
| a stale fact: the volume became read only after the panel was drawn | `refused_by_zones` reads the table under the lock of `request`, never what a panel knew |
| a volume remounted writable keeps its lock | a changed `VolumeInfo` is a changed view, so `ZonesChanged` is sent, with the same `ZoneId` when the epoch stays |
| the zone goes between the check and the run | as today: `zones_gone` cancels the run, as its zones are set under the same lock |

No thread and no lock is new.

## Tests

`crates/core/src/disks.rs`: `an_internal_volume_offers_no_act`; `each_kind_has_its_text_and_its_acts`.
`crates/core/src/operation.rs`, negative: `a_copy_does_not_write_where_it_reads`; positive:
`a_move_and_a_delete_write_where_their_items_are` (a row for each variant, no wildcard).
`crates/core/src/zone.rs`: `zone_view_serializes_camel_case` gains the design's JSON of "CARD".

`crates/system/src/local_zones.rs`, negative: `the_startup_disk_is_never_read_only`; positive:
`a_volume_has_its_kind_its_device_and_its_acts`, `a_read_only_volume_says_so`.

`crates/engine/src/operations.rs`, negative: `a_write_to_a_read_only_volume_is_refused_and_reaches_no_port` (a table: a
new folder, a new file, a copy to it, a move to it, a move from it, both deletes, a move to a new folder, a saved list),
`a_refused_write_keeps_no_names_for_restore`; positive: `a_copy_from_a_read_only_volume_runs`,
`a_phone_is_not_refused_by_the_volumes_rule`. `crates/engine/src/zones.rs`, positive:
`a_volume_that_became_read_only_is_a_change_and_keeps_its_id`, `a_volumes_view_has_its_kind_in_words`.

`app/tauri/tests/config.rs`, negative: `the_reasons_for_the_access_to_disks_are_not_empty`.

`app/ui`: `use-zone-tabs.test.tsx`, negative: `a zone that is no volume has none`; positive: `a volume has its kind in
words`. `zone-tabs.test.tsx`, negative: `a writable volume has no lock`, `the startup disk has nothing to say`, `a kind
is no warning`; positive: `a read-only volume has a lock and is described by it`, `the kind shows on hover though the
name fits`, `the kind, read only and the notice are said together`. `icons.test.tsx`: `each kind of volume has its icon`
(every `VolumeKind`). `kit-swap.test.tsx` covers the plain kit: `both kits say the kind and read only`.

Screenshots: one new in `e2e/screens.spec.ts`, `zone-kinds.png` (the five kinds, one read only, its bubble open).

## Checks

- `cargo nextest run -p commander-core -p commander-system -p commander-engine -p commander-mtp -p commander-operations
  -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then the same without the variable
- `UPDATE_GOLDEN=1 npm run test:e2e:core`; the diff read: only `"volume": null`
- `npm run test:ui`, `npm run lint`, `npx knip`; `npm run test:e2e:ui` with `=missing` for the new screenshot
- `plutil -lint app/tauri/Info.plist`

## Docs

`docs/architecture/README.md`: "Zones" (`VolumeInfo`, `VolumeView`, the refusal), the tab's marks where the zone tabs
are described. `docs/restrictions/privacy.md`: what is read of a volume unasked (its name, its kind, its space), the two
questions macOS asks. `docs/deferred/signing-and-notarization.md`: the bundle has an `Info.plist` of its own, to be
looked at in the first signed build.

## Commit

`feat(engine): a volume says its kind, and nothing is written to a read-only one`

## Pre-flight

- The IPC changes here in one commit: the core's view, the bindings, the UI's models, the fixtures of the UI and of its
  e2e, the golden JSON of `android`. The number of commands stays thirty-eight.
- `VolumeKind::acts` is of a **mounted** volume; `[Mount]` of one that is not is 05/04's.

## Notes from the implementation

- `written()` of a copy is its destination; of every other variant it is `locations()`, so what an operation names is
  listed in one place. Where both the items and the destination are read only, the items' zone is named.
- A saved list is requested by the engine itself and goes through the same `request`: the tests try each write as an
  action's and as the engine's.
- A volume reached through a folder of another zone (the startup disk's `/Volumes/CARD`) is not known by the zones an
  operation names. There the executor's own looks refuse it as a destination only: a delete on it and the source of a
  move away from it are looked at by nobody, so by the code (not tried) macOS refuses them, the delete after its
  question and the move once its copy is made. No file is lost. 04/05 refuses both before the question.
- The description of a tab is its lines joined with a space in one hidden text: paragraphs in a hidden element may be
  read as one word.
- `Backup`, the volume of the UI's fixtures, is an external disk now, as the core always says what a volume is.
- Tests beyond the list: a volume that became read only after its panel was drawn.
