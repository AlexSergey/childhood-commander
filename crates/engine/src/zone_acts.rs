//! An eject, an unmount or a mount of a zone: accepted or refused at once, then our own readers let go of the disk and
//! a worker asks the system.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use commander_core::{
    CancelToken, CommandError, DiskError, Event, Location, PanelId, Text, ZoneAct, ZoneId, ZoneInfo, ZoneKey,
};

use crate::breakdown;
use crate::engine::{Inner, PANELS};
use crate::listing::{Keep, Prepared, Refresh, end_as_leaving, prepare_refresh, spawn_prepared};
use crate::lists::let_go_reads;
use crate::operations;
use crate::registry::Registry;
use crate::sizes::end_sizings;
use crate::sorting::{SortJob, spawn_sorts};
use crate::state::State;
use crate::viewer;
use crate::zones::ZoneTable;

/// The name of the thread that asks the system.
const THREAD_NAME: &str = "commander-zone-act";

/// An act that was accepted: what it is done to, and what is let go of once the lock is released.
#[derive(Debug)]
pub(crate) struct Accepted {
    job: Job,
    /// Each panel whose listing in a zone of the act ends, with the token that stands in for the cancelled one.
    listings: Vec<(PanelId, CancelToken)>,
    /// The sorts of the panels whose sizings ended.
    sorts: Vec<SortJob>,
}

/// One act on a zone, as its worker does it.
#[derive(Debug)]
struct Job {
    zone: ZoneId,
    act: ZoneAct,
    /// The zone's key, which the system is asked about, and its mount's epoch.
    key: ZoneKey,
    epoch: u64,
    /// The zone's name, for what is said of it.
    name: String,
    /// The zones it takes and their keys.
    taken: Vec<ZoneId>,
    keys: Vec<ZoneKey>,
    cancel: CancelToken,
}

/// `Engine::act_on_zone`.
pub(crate) fn act_on_zone(inner: &Arc<Inner>, zone: ZoneId, act: ZoneAct) -> Result<(), CommandError> {
    let mut state = inner.state.lock()?;
    let accepted = accept(&inner.registry, &mut state, zone, act)?;
    drop(state);
    inner.send_events();
    if let Some(accepted) = accepted {
        let job = let_go(inner, accepted);
        start(inner, job);
    }
    Ok(())
}

/// Under the lock, the first line that holds: after shutdown nothing; an unknown zone `UnknownZone`; a zone something
/// is being done to already nothing more if it is the same act or an unmount during an eject, else `DiskBusy`; another
/// zone of the act that something is being done to `DiskBusy` with its name, so the act is never dropped without a
/// word; an act it does not offer `ZoneActNotOffered`; a zone of the act that the running operation uses `ZoneInUse`
/// with its title, unless the operation only asks its question and has written nothing. Else the act is accepted: for
/// an eject and an unmount the zones it takes are leaving from now on (`ZonesChanged` queued), an operation that only
/// asks is cancelled and its question closed without a word, and the tokens of all that reads them are set, before
/// anything waits for the readers.
pub(crate) fn accept(
    registry: &Registry,
    state: &mut State,
    zone: ZoneId,
    act: ZoneAct,
) -> Result<Option<Accepted>, CommandError> {
    if state.shut_down {
        return Ok(None);
    }
    let info = state.zones.info(zone).ok_or(CommandError::UnknownZone { zone })?;
    let (key, epoch, name) = (info.key.clone(), info.epoch, info.name.clone());
    if let Some(running) = state.zones.running_act(zone) {
        return if running == act || (running == ZoneAct::Eject && act == ZoneAct::Unmount) {
            Ok(None)
        } else {
            Err(CommandError::DiskBusy { zone: name })
        };
    }
    let taken = state.zones.taken_by(zone, act);
    if let Some(other) = taken.iter().find_map(|other| state.zones.running_act(*other).and(state.zones.info(*other))) {
        return Err(CommandError::DiskBusy { zone: other.name.clone() });
    }
    if !info.volume.as_ref().is_some_and(|volume| volume.acts.contains(&act)) {
        return Err(CommandError::ZoneActNotOffered { zone: name, act });
    }
    if let Some(operation) = operations::using(state, &taken) {
        return Err(CommandError::ZoneInUse { zone: name, operation });
    }
    let keys = taken.iter().filter_map(|zone| state.zones.info(*zone)).map(|info| info.key.clone()).collect();
    state.zones.begin_act(&taken, act);
    let cancel = CancelToken::new();
    state.zone_acts.push(cancel.clone());
    let job = Job { zone, act, key, epoch, name, taken, keys, cancel };
    let (listings, sorts) =
        if act == ZoneAct::Mount { (Vec::new(), Vec::new()) } else { close(registry, state, &job.taken) };
    Ok(Some(Accepted { job, listings, sorts }))
}

/// Under the lock: the zones are leaving. An operation there that only asks is let go of. A listing of a panel there is
/// cancelled and a fresh token takes its place, for its end once the lock is released; the sizings and counts of a
/// panel that shows one of them end, the breakdown of one ends, the viewer of a file there closes, and a list read
/// there is dropped. A module's action and a user's program go on: whatever they hold open, the system refuses for.
fn close(registry: &Registry, state: &mut State, taken: &[ZoneId]) -> (Vec<(PanelId, CancelToken)>, Vec<SortJob>) {
    state.queue(Event::ZonesChanged { zones: state.zones.views() });
    if let Some(operation) = operations::let_go_of(state, taken) {
        operations::close_question(state, operation);
    }
    let mut listings = Vec::new();
    let mut sorts = Vec::new();
    for panel in PANELS {
        let panel_view = state.panels.get(panel);
        let is_read = taken.contains(&panel_view.heading_to().zone);
        let is_shown = taken.contains(&panel_view.location().zone);
        if is_read && let Some(running) = state.listings.get_mut(&panel) {
            running.cancel();
            *running = CancelToken::new();
            listings.push((panel, running.clone()));
        }
        if is_shown {
            sorts.extend(end_sizings(state, panel));
        }
    }
    breakdown::zones_changed(state);
    viewer::zones_changed(registry, state);
    let_go_reads(state, taken);
    (listings, sorts)
}

/// Once the lock is released: the listings let go of end, each as one its zone refused, and the sorts run; the act, for
/// its worker. The Quick Look panel of a file there is closed before the readers are waited for.
fn let_go(inner: &Arc<Inner>, accepted: Accepted) -> Job {
    let Accepted { job, listings, sorts } = accepted;
    for (panel, cancel) in listings {
        end_as_leaving(inner, panel, &cancel);
    }
    spawn_sorts(inner, sorts);
    viewer::settle_quick_look(inner);
    job
}

/// Starts the worker `commander-zone-act`; one that cannot start is a failure at once.
fn start(inner: &Arc<Inner>, job: Job) {
    let job = Arc::new(job);
    let (worker, working) = (Arc::clone(inner), Arc::clone(&job));
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        // Whatever the readers do by the limit, the system decides: it refuses for what is still open.
        let _ = worker.readers.wait(&working.keys, worker.limits.readers, &working.cancel);
        let acted = match not_asked(&worker, &working) {
            Some(error) => Ok(Err(error)),
            None => catch_unwind(AssertUnwindSafe(|| {
                worker.ports.zones.act(&working.key, working.epoch, working.act, &working.cancel)
            })),
        };
        let failure = match acted {
            Ok(Ok(())) => None,
            Ok(Err(error)) => Some(error.text(&working.name, working.act)),
            Err(_) => Some(CommandError::Internal.text()),
        };
        end(&worker, &working, failure);
    });
    if spawned.is_err() {
        end(inner, &job, Some(CommandError::Internal.text()));
    }
}

/// Under the lock, just before the system is asked: why it is not. A set token (shutdown) asks nothing; a zone that is
/// not the one accepted any more, gone or another mount at its key, is `Gone`. This table may lag the disks' own: the
/// zones are asked with the epoch accepted, and refuse another mount at the key on the list they act by.
fn not_asked(inner: &Inner, job: &Job) -> Option<DiskError> {
    let state = inner.state.lock_lenient();
    if job.cancel.is_cancelled() {
        return Some(DiskError::Cancelled);
    }
    let is_the_one = |info: &ZoneInfo| info.key == job.key && info.epoch == job.epoch;
    (!state.zones.info(job.zone).is_some_and(is_the_one)).then_some(DiskError::Gone)
}

/// The act's end, unless the engine is shut down. A success marks its zones done and asks for a look at the zones,
/// which tells it: its panels go home as for any zone that went. A failure opens the zones again, says why and lists
/// again each panel that shows a folder of them, its selection and its cursor kept.
fn end(inner: &Arc<Inner>, job: &Job, failure: Option<Text>) {
    let mut guard = inner.state.lock_lenient();
    let state = &mut *guard;
    job.cancel.cancel();
    state.zone_acts.retain(|running| !running.is_cancelled());
    if state.shut_down {
        return;
    }
    let Some(reason) = failure else {
        state.zones.act_done(&job.taken);
        drop(guard);
        inner.zone_wakes.wake();
        return;
    };
    state.zones.act_failed(&job.taken);
    state.queue(Event::ZonesChanged { zones: state.zones.views() });
    state.queue(Event::ZoneActFailed { zone: job.zone, reason });
    let is_changed = |_: &ZoneTable, at: &Location| job.taken.contains(&at.zone);
    let kept = || Refresh { keep: Keep::AllBut(Vec::new()), land_on: None };
    let listings: Vec<Prepared> =
        PANELS.into_iter().filter_map(|panel| prepare_refresh(state, panel, kept(), &is_changed)).collect();
    drop(guard);
    inner.send_events();
    for listing in listings {
        spawn_prepared(inner, listing);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};
    use std::time::Duration;

    use commander_core::{
        Capabilities, DiskError, FolderSource, ListingSink, ListingState, SourceError, VolumeInfo, VolumeKind,
        ZoneFiles, ZoneInfo, ZoneKind, Zones, ZonesWatcher,
    };
    use commander_testing::{FakeFolderSource, FakeZones, Gate, Node, startup_disk};

    use super::*;
    use crate::Engine;
    use crate::engine::{LIMITS, Limits};
    use crate::listing::{Arrival, start_listing};
    use crate::testing::{Setup, engine_on, engine_over_zones, engine_with_limits, next_event, root};

    const GUARD: Duration = Duration::from_secs(10);

    fn stick() -> ZoneInfo {
        let acts = VolumeKind::Removable.acts().to_vec();
        let volume =
            VolumeInfo { kind: VolumeKind::Removable, read_only: false, device: "disk4".to_owned(), acts, uuid: None };
        ZoneInfo {
            key: ZoneKey::new("/Volumes/STICK"),
            kind: ZoneKind::Volume,
            volume: Some(volume),
            ..startup_disk(Path::new("/Volumes/STICK"), "STICK")
        }
    }

    fn files() -> FakeFolderSource {
        FakeFolderSource::new(Path::new("/Volumes/STICK"), &[Node::File("photo.jpg", 9)]).unwrap()
    }

    /// The id of the stick, once the zones the engine sends hold it.
    fn plugged(events: &std::sync::mpsc::Receiver<Event>) -> ZoneId {
        let event = next_event(
            events,
            |event| matches!(event, Event::ZonesChanged { zones } if zones.iter().any(|zone| zone.name == "STICK")),
        );
        let Event::ZonesChanged { zones } = event else { unreachable!("only zones are awaited") };
        zones.iter().find(|zone| zone.name == "STICK").unwrap().id
    }

    fn plug(setup: &Setup, source: Arc<dyn FolderSource>) -> ZoneId {
        setup.zones.add(stick(), source);
        plugged(&setup.events)
    }

    /// `FakeZones` whose acts panic.
    struct Panicking(FakeZones);

    impl Zones for Panicking {
        fn list(&self) -> Vec<ZoneInfo> {
            self.0.list()
        }

        fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
            self.0.source(zone)
        }

        fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
            self.0.files(zone)
        }

        fn act(&self, _: &ZoneKey, _: u64, _: ZoneAct, _: &CancelToken) -> Result<(), DiskError> {
            std::panic::resume_unwind(Box::new("an adapter that breaks"))
        }

        fn watch(&self, watcher: ZonesWatcher) {
            self.0.watch(watcher);
        }
    }

    /// Tells when a listing has begun, then waits on its gate whatever the cancel says.
    struct Stubborn {
        entered: Mutex<Sender<()>>,
        gate: Gate,
    }

    impl FolderSource for Stubborn {
        fn capabilities(&self) -> Capabilities {
            Capabilities::none()
        }

        fn list(&self, _: &Path, _: &CancelToken, _: &mut dyn ListingSink) -> Result<(), SourceError> {
            self.entered.lock().unwrap().send(()).unwrap();
            self.gate.wait_or_cancel(&CancelToken::new());
            Ok(())
        }
    }

    fn engine_of(engine: &Engine) -> &Arc<Inner> {
        engine.inner()
    }

    mod negative {
        use super::*;

        #[test]
        fn an_act_that_panics_is_said() {
            let disk = FakeFolderSource::new(&root(), &[Node::Folder("home")]).unwrap();
            let zones = FakeZones::new().with(startup_disk(&root(), "Disk"), Arc::new(disk));
            let zones = Arc::new(Panicking(zones));
            let (engine, events) = engine_over_zones(Arc::clone(&zones) as _, GUARD);
            zones.0.add(stick(), Arc::new(files()));
            let zone = plugged(&events);

            engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

            let event = next_event(&events, |event| matches!(event, Event::ZoneActFailed { .. }));
            assert_eq!(event, Event::ZoneActFailed { zone, reason: CommandError::Internal.text() });
            assert!(engine.wait_idle(GUARD));
            let zones = engine.snapshot().unwrap().zones;
            assert_eq!(zones.iter().find(|shown| shown.id == zone).unwrap().notice, None);
        }

        #[test]
        fn another_volume_mounted_at_the_same_path_is_never_acted_on() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let zone = plug(&setup, Arc::new(files()));
            let inner = engine_of(&setup.engine);
            let accepted =
                accept(&inner.registry, &mut inner.state.lock_lenient(), zone, ZoneAct::Eject).unwrap().unwrap();
            let job = let_go(inner, accepted);

            // Between the accept and the system's call, the stick is pulled and another volume mounts at its path.
            setup.zones.remove(&stick().key);
            setup.zones.add(ZoneInfo { epoch: stick().epoch + 1, ..stick() }, Arc::new(files()));
            next_event(&setup.events, |event| {
                matches!(event, Event::ZonesChanged { zones }
                    if zones.iter().any(|shown| shown.name == "STICK" && shown.id != zone))
            });
            start(inner, job);

            let event = next_event(&setup.events, |event| matches!(event, Event::ZoneActFailed { .. }));
            assert_eq!(event, Event::ZoneActFailed { zone, reason: DiskError::Gone.text("STICK", ZoneAct::Eject) });
            assert_eq!(setup.zones.acts(), []);
        }

        #[test]
        fn a_worker_whose_token_is_set_never_asks_the_system() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            let zone = plug(&setup, Arc::new(files()));
            let inner = engine_of(&setup.engine);
            let accepted =
                accept(&inner.registry, &mut inner.state.lock_lenient(), zone, ZoneAct::Eject).unwrap().unwrap();
            let job = let_go(inner, accepted);

            job.cancel.cancel();
            start(inner, job);

            next_event(&setup.events, |event| matches!(event, Event::ZoneActFailed { .. }));
            assert_eq!(setup.zones.acts(), []);
        }

        #[test]
        fn a_reader_that_does_not_stop_is_not_waited_for_past_the_limit() {
            let setup =
                engine_with_limits(&[Node::Folder("home")], Vec::new(), Limits { readers: Duration::ZERO, ..LIMITS });
            let (entered, began) = channel();
            let stubborn = Arc::new(Stubborn { entered: Mutex::new(entered), gate: Gate::new() });
            let zone = plug(&setup, Arc::clone(&stubborn) as _);
            setup.engine.open_zone(PanelId::Left, zone).unwrap();
            began.recv_timeout(GUARD).unwrap();

            setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

            next_event(
                &setup.events,
                |event| matches!(event, Event::ZonesChanged { zones } if !zones.iter().any(|shown| shown.id == zone)),
            );
            assert_eq!(setup.zones.acts(), [(stick().key, ZoneAct::Eject)], "asked while the reader is still there");
            stubborn.gate.open();
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_folder_opened_elsewhere_meanwhile_wins() {
            let setup = engine_on(&[Node::Folder("home/docs")], Vec::new());
            let (held, gate) = files().held();
            let zone = plug(&setup, Arc::new(held));
            let inner = engine_of(&setup.engine);
            setup.engine.open_zone(PanelId::Left, zone).unwrap();
            assert!(gate.wait_until_reached());
            let accepted =
                accept(&inner.registry, &mut inner.state.lock_lenient(), zone, ZoneAct::Eject).unwrap().unwrap();

            // Between the act's lock and the end of the listing it let go of, the user opens a folder of the disk.
            let docs = Location {
                zone: inner.state.lock_lenient().zones.startup_disk().unwrap(),
                path: root().join("home/docs"),
            };
            start_listing(inner, PanelId::Left, docs, Arrival::Opened).unwrap();
            let job = let_go(inner, accepted);

            let event = next_event(&setup.events, |event| {
                matches!(event, Event::OpenFailed { .. })
                    || matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                        if view.listing == ListingState::Ready && view.folder.segments.last().map(String::as_str) == Some("docs"))
            });
            assert!(matches!(event, Event::PanelChanged { .. }), "{event:?}");
            start(inner, job);
            gate.open();
        }
    }
}
