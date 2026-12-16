# 022/05/04 — Not mounted

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** core, macos, system, engine, testing,
e2e, app, ui, docs

A partition of a connected disk that is not mounted has a tab, muted, with Mount in its menu. Nothing is ever looked for
under it: it has no path. The design: [`../00-design.md`](../00-design.md), "The core: disks" ("Names", "Keys", "Acts"),
"The zones of the disk", "What each kind does", "The IPC and the UI"; the user's decision of 2026-12-08; agent's call 4.

## Consumes

- 01/01: `MacDisks` lists such a volume with `root: None`; which ones is its rule.
- 02/01: `LocalZones`, which leaves them out until now, its keys, `names_of` (`local_zones/names.rs`). 02/02:
  `VolumeInfo`, `VolumeKind::acts` (of a mounted volume), `VolumeView`, `VolumeModel`, the kits' tab.
- 05/01: `ZoneAct::Mount` through `MacDisks::act`. 05/02: `ZoneTable::{closed, zone_at, taken_by}`, `act_on_zone`.
  `FakeDisks`' mount (05/01). 05/03: `zone_menu`, the tab's menu and its key.
- As built: the notice of a zone (`ZoneState::refusal`), the exclamation mark of the kits.

## Files

- `crates/core/src/zone.rs` — `ZoneState::NotMounted`, `VolumeView.mounted`; `source.rs` — `SourceError::NotMounted`;
  `texts.rs`, `locales/en.json`.
- `crates/macos/src/disks.rs`, `disks/table.rs` — a disk under eject shows no volume as not mounted.
- `crates/mtp/src/files.rs` — its match of every `SourceError` (with `Failed`).
- `crates/system/src/local_zones.rs`, `local_zones/names.rs` — the zones not mounted.
- `crates/engine/src/zones.rs` — `closed`, the view; `crates/engine/tests/it/zone_acts.rs`.
- `crates/testing/src/fake_zones.rs` — after an unmount the zone comes back as one not mounted; a mount gives another
  zone.
- `app/ui/src/ipc/bindings.generated.ts` (generated); `app/ui/src/logic/{models.ts,use-zone-tabs.ts}` and its test
  (`VolumeModel.mounted`); `app/ui/src/themes/modern/{zone-tabs.tsx,zone-tabs.css,
  zone-tabs.test.tsx}`; `app/ui/src/test/plain-kit/index.tsx`; `app/ui/src/test/fixtures.ts`, `app/ui/e2e/fixtures/`,
  `app/ui/e2e/eject.spec.ts`; the screenshots that change.
- `docs/architecture/README.md`.

## Produces

```rust
// crates/core/src/zone.rs
pub enum ZoneState { /* …, */ /// A volume of a connected disk that is not mounted.
    NotMounted }
pub struct VolumeView { /* kind, read_only, can_eject, what, then: */
    /// Whether it is mounted: one that is not is drawn muted.
    pub mounted: bool }
// crates/core/src/source.rs: `not-mounted`, `is_of_the_source` true
/// The volume is not mounted.
NotMounted,
```

| Key | English |
| --- | --- |
| `core.source.not-mounted` | This disk is not mounted. Choose Mount in the menu of its tab. |

The view on the wire gains `"mounted": false` in `volume`; its `notice` is the key above, `space` is `null`, `canEject`
is `false`.

**The zone** (`LocalZones`): a disk with `root: None` gives the key `unmounted:<DiskId>`, `kind` `Volume`, the name by
the design's rule (the label; where two listed volumes have one label, the label and the system's short name), an
**empty root**, no space, `state` `NotMounted`, `epoch` as listed, `volume` with its kind, `device`, `read_only` false
and `acts: [Mount]`. `source` and `files` of such a key are `None`, and its space is never asked for. The other volumes
keep their names by 02/01's rule, counted among the mounted alone; the short name (`CARD (disk4s1)`) is the unmounted
one's, when its label is also another listed volume's.

**No path under it.** An empty root joined with a name is a path beside the app's own folder, so the engine never gets
that far: `ZoneTable::closed` answers `NotMounted` for such a zone, and everything that 05/02 refuses on a closed zone
is refused here with this text: an open (`open_zone`, so a press on the tab says the notice and the panel stays), a
navigation, an operation, an action, a list. `zone_at` leaves it out already.

**Mount**: offered alone, by the menu. Its zone stays as it is while macOS works; a second Mount is accepted and asks
nothing more. A success makes another zone, at its mount point, with a new `ZoneId`; no panel moves. A refusal is said
as any act's: a disk that is locked with a password is refused in macOS's words.

**While a disk is ejected** its volumes are unmounted one after the other before it goes. `MacDisks` does not list a
volume as not mounted while an eject of its `device` is under way (the devices under eject are kept beside the table,
from the call to the act's end, whatever it is, taken away by a guard), so no tab comes up for a moment. An eject that
failed half way lists them after it: they are truly not mounted, and Mount brings them back. An unmount shows its volume
as not mounted at once, which is what was asked.

**The tab**: both kits draw it muted, **without** the exclamation mark, with the icon of its kind, its notice in the
bubble and as the tab's description; it stays a tab that can be pressed. The modern kit: the class `mk-zone-unmounted`,
the tertiary text colour and a dashed border from the tokens, so it is not told by colour alone. No eject button.

**Change of the design**, made in it already: `VolumeView.mounted`, as the UI reads no text key to choose a look.

## Tests

- `crates/core/src/zone.rs`: `every_other_state_has_its_refusal` and the serialized view gain their rows; `source.rs`:
  the code, the text, `is_of_the_source`.
- `crates/macos/src/disks/table.rs` and `disks.rs`, negative:
  `a_volume_of_a_disk_under_eject_is_not_listed_as_not_mounted`. Positive: `after_a_failed_eject_it_is_listed`,
  `an_unmounted_volume_is_listed_without_a_root`.
- `crates/system/src/local_zones.rs`, negative: `a_disk_not_mounted_has_no_source_no_files_and_no_space` (`FakeSpace`
  was never asked), `it_offers_no_eject`. Positive: `a_disk_not_mounted_is_a_zone_that_offers_mount`,
  `two_of_one_label_show_their_short_names`, `a_mounted_one_keeps_its_label_beside_one_that_is_not`.
- `crates/engine/tests/it/zone_acts.rs`, negative: `a_press_on_a_zone_not_mounted_says_why_and_keeps_the_panel`,
  `no_operation_takes_a_zone_not_mounted`, `a_second_mount_asks_once`, `a_refused_mount_is_said`. Positive:
  `a_mounted_volume_is_another_zone_and_no_panel_moves`, `an_unmounted_volume_can_be_mounted_again`.
- `app/ui`: `zone-tabs.test.tsx`, negative `has no exclamation mark and no button when it is not mounted`, positive `is
  drawn muted and describes itself by its notice`; `kit-swap.test.tsx`, positive: both kits open its menu alike;
  `e2e/eject.spec.ts`, negative `Enter on a tab that is not mounted says what to do`, positive `Mount in the tab's menu
  asks the core`. One screenshot of the muted tab.

## Checks

- `cargo nextest run -p commander-core -p commander-macos -p commander-system -p commander-engine -p commander-testing
  -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`; `npm run test:e2e:core` (a golden that holds a
  volume's view gains `mounted`: `UPDATE_GOLDEN=1`, the diff read)
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `npm run lint:ts`,
  `npm run lint:code`, `npx knip`, `npm run test:ui`, `npm run test:e2e:ui`; every rewritten picture opened

## Docs

- `docs/architecture/README.md`, "Zones": what is listed without being mounted, its key, why it has no path, its tab.

## Commit

`feat(system): a volume that is not mounted is shown and mounted`

## Pre-flight

- The refusal of an open is the command's own (`code` `source`, the text `core.source.not-mounted`), never an
  `open-failed`: `prepare_listing` answers it before a listing begins.
- `VolumeInfo` does not say whether it is mounted: the view's `mounted` is `state != NotMounted`.
- `settle_with_space` (03/02) does not wait for the space of such a zone.
- No golden holds a volume's view before 06/01; `android.json` has `"volume": null`.
