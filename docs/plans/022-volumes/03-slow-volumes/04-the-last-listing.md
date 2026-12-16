# 022/03/04 — The last listing

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-14 · **Modules:** engine, docs

The engine keeps the last listing of each network zone in memory. A user who opens a network volume that does not answer
sees what it held when it last did, marked as not current, instead of nothing. The design:
[`../00-design.md`](../00-design.md), "The engine" ("The last listing"); decision 2; agent's call 5.

**After this step** decision 2 is whole: an unreachable place fails fast and shows its last known listing.

## Consumes

- 03/03: `SourceError::NotAnswering`, `PanelView.stale`, `Missed`, `Arrival::AnswersAgain`. 02/02: `VolumeInfo.kind`.
- As built: `end_listing` and its loop in `finish` (`Step`), `SortedListing`, `State`, `refresh_table`.

## Files

- `crates/engine/src/last_listing.rs` (new), `listing.rs`, `panels.rs`, `state.rs`, `engine.rs`, `lib.rs`.

## Produces

```rust
// crates/engine/src/last_listing.rs
/// What a folder of a network zone held when it last answered.
#[derive(Debug)]
pub(crate) struct LastListing { pub(crate) folder: PathBuf, pub(crate) entries: Vec<Entry> }

// crates/engine/src/state.rs, in State
/// The last listing of each network zone, whatever its folder; dropped with the zone. Never written to disk.
pub(crate) last_listings: BTreeMap<ZoneId, Arc<LastListing>>,

// crates/engine/src/listing.rs, in Step
/// The zone opened anew does not answer: its last listing is to be put in the order asked, with the lock released.
ShowLast(Arc<LastListing>, Order),

// crates/engine/src/panels.rs
impl Panel {
    /// Shows `listing` of `location` as one the zone did not confirm: `Missed::Waits`, the cursor on the first row,
    /// nothing selected.
    pub(crate) fn listed_from_last(&mut self, location: Location, root: PathBuf, listing: SortedListing,
        ids: &mut IdCounter) -> Result<(), CommandError>;
}
```

**Kept.** The listing's thread copies the entries with no lock held, only when the zone is `VolumeKind::Network`;
`end_listing` puts the copy in the state in the same moment as it stores the listing in its panel, so a cancelled
listing is never kept. One a zone: the newest wins. Disks on a cable and phones keep none. One folder's entries are held
twice; a folder is bounded by what a panel holds already.

**Shown.** In `end_listing`, for `NotAnswering` and a zone with a last listing, when either the open was of **another
zone** than the panel shows, or the panel has no rows. The panel then shows that folder, which may be another than the
one asked for: its path says which. `OpenFailed` with `core.source.not-answering` is queued after it, so the notice says
why. Otherwise the panel keeps its rows (03/03).

**Read only while it is marked.** Operations there are refused (03/03), and a folder opened in it is refused at once,
as the volume is silent: the panel keeps these rows. When the volume answers, the folder **asked for** is listed by
`Missed::Waits`, so the panel ends where the user wanted to go (ruling C32); one that is refused then says so, and the
panel keeps these rows, marked. It is the folder of the user's newest open on the silent zone: one that is not answered
either takes the place of the one before, so pressing the tab again changes nothing. Only an open that succeeds, or one
of another zone, forgets it. The last part of the path asks for the folder shown.

**Dropped** in `refresh_table` with each zone in `gone`, also one mounted anew (02/01), and at `shutdown`.

## Concurrency: what the tests must prove

| Risk | Rule | Test |
| --- | --- | --- |
| a stale result applied late: the last listing is sorted with the lock released, and meanwhile the user opened another folder, or asked another order | the loop of `finish` looks at the token and the order again before it stores | `a_folder_opened_while_the_last_listing_is_sorted_wins`, `an_order_asked_meanwhile_is_the_one_shown` |
| the zone goes in that moment | the zone must be in the table when it is stored, else `Gone` as today | `a_zone_gone_while_its_last_listing_is_sorted_is_not_shown` |
| a listing kept for a zone that is gone: an entry nobody drops | kept only while the zone is in the table | `a_listing_that_ends_after_its_zone_is_gone_is_not_kept` |
| the listing of an earlier mount shown for a new one | a new epoch is a new `ZoneId` | `a_volume_mounted_anew_has_no_last_listing` |
| the lock held for a large copy | the copy and the sort are outside it; inside, an `Arc` changes hands | read in the review |

No thread is new.

## Tests

`crates/engine/src/listing.rs` (unit, over `end_listing` with a `meanwhile`, as `denied` does): the first three rows.

`crates/engine/tests/it/slow_volumes.rs`, negative: the other rows, `a_disk_on_a_cable_keeps_no_last_listing`,
`without_a_last_listing_the_panel_stays_where_it_is`, `another_failure_shows_no_last_listing` (`PermissionDenied`),
`a_cancelled_listing_is_not_kept`, `an_operation_on_a_last_listing_is_refused`; positive:
`a_silent_volume_opened_anew_shows_its_last_listing_marked`, `the_last_listing_is_in_the_order_of_its_panel`,
`it_is_listed_again_when_the_volume_answers`.

## Checks

- `cargo nextest run -p commander-engine`, `cargo nextest run -p commander-engine --stress-count 20 slow_volumes`
- `npm run test:e2e:core` (no golden changes), `npm run lint:rust`

## Docs

`docs/architecture/README.md`: "Zones" (the last listing, what drops it). `docs/restrictions/privacy.md`: names of files
on a network volume stay in memory for the session and are never written.

## Commit

`feat(engine): a network volume that does not answer shows its last listing`

## Pre-flight

- `Missed::Waits` is set by `listed_from_last`, so the one try of 03/03 holds here too: no endless turn.
- An eject (05/02) ends a listing with `Leaving`, never `NotAnswering`: no last listing is shown for it.

## Notes from the implementation

- "The panel has no rows" is "it has no listing in" (`Panel::opens_anew`): an empty folder is a listing, and one that is
  listed again by itself in vain would else be left for another folder nobody asked for.
- What `finish` compared with the lock released is one value (`Compared`): the places of the rows that stay, or the last
  listing sorted. The last one is shown only if it is still the zone's newest, as the other panel may have listed the
  volume meanwhile.
- A `NotAnswering` whose zone is gone by then is `Gone`.
- The folder asked for is the panel's (`Panel::asked_for`), set as long as it shows a last listing; the try that lists
  it, when it is another than the one shown, is `Arrival::AnswersAsked`. A run that ends in between does not forget it:
  its refresh is put off, and the folder shown is listed again only if the one asked for is refused. When the user's
  own listing of the folder shown is under way, that folder is the one asked for, and its listing begins anew with what
  was put off.
- A panel without rows that is listed again by itself, or after a run, shows no last listing: the user did not ask then.
- The selection, the cursor and the counted sizes of the panel it was read in are not kept, only entries.
- `a_listing_that_ends_after_its_zone_is_gone_is_not_kept` is a unit test of `listing.rs`: a `ZoneId` is never used
  again, so no event could show such an entry.
- `a_panel_on_another_zone_is_not_stale` opens the silent volume before it was ever listed, as it stays where it is only
  then.
- With this step, from the review of 03/03: a listing hears its cancel after each entry read (`Pages::send`), so a
  thread that was given up says once that its volume answers, not with every entry.
