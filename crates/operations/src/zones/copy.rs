//! A confirmed copy or move between two zones, acted in the plan's order: a file placed act by act (`place.rs`), a
//! folder made under its real name or merged with the one that is there. Of a move each source goes after its copy, a
//! folder after everything in it (`transfer.rs`).

use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use commander_core::{
    CancelToken, EntryKind, ErrorDecision, Leftover, LineKind, NameSet, Phase, Placing, REPORT_FAILED_CHANGED,
    REPORT_FAILED_EXISTS, REPORT_FAILED_LEFT_UNLOCKED, REPORT_KEPT_RENAMED, REPORT_KEPT_SOURCE_STOPPED,
    REPORT_REFUSED_MOUNT_POINT, REPORT_SKIPPED_CHANGED, REPORT_SKIPPED_KIND_DIFFERS, Text, TextArg, TraceAct,
    TraceStep, ZoneError, ZoneFacts, ZoneItem,
};

use super::check::answered_about;
use super::conflict::{Resolution, resolve};
use super::disk_files::LEFT_UNLOCKED;
use super::leftover::{left_of_a_folder, may_be_at, may_be_left};
use super::place::copy_file;
use super::plan::{Confirmed, PlannedItem};
use super::replace::{Acted, acted, make_room_proved, rename_once};
use super::route::Route;
use super::run::{ItemEnd, ZoneRun, name_of, said};
use super::side::Side;
use super::transfer::Moving;
use crate::steps::of_zone;

/// How many times a name found taken is looked at again before the item fails: one that keeps coming never holds the
/// run.
pub(super) const TAKEN_ATTEMPTS: usize = 3;

/// What the acts of one copy share.
pub(crate) struct Acting<'a> {
    pub(super) from: &'a Side,
    pub(super) to: &'a Side,
    /// What the destination takes.
    pub(super) facts: &'a ZoneFacts,
    /// Read every written file back and compare it with its source.
    pub(super) verify: bool,
    /// What this run placed or made, and what of the user's it gave another name: never replaced, renamed or merged by
    /// a later item of it, whatever was answered for all.
    placed: Vec<ZoneItem>,
    /// The names of the folders a free name was chosen in, with those this run added since.
    pub(super) names: HashMap<PathBuf, KnownNames>,
    /// How many hidden names were tried for the old files of the run's replacements.
    pub(super) old_names: u32,
    /// How the items get there. One that the zone moves itself and that is kept beside another gets its number in its
    /// own folder first, so it has to be free there too.
    pub(super) way: Route,
    /// The path whose name the user typed: one that is taken is asked again, never as a conflict.
    pub(super) typed: Option<PathBuf>,
}

/// The names of a folder, as far as the run knows them.
pub(super) struct KnownNames {
    pub(super) taken: NameSet,
    /// They were read a second time.
    pub(super) read_again: bool,
}

impl<'a> Acting<'a> {
    pub(super) fn new(from: &'a Side, to: &'a Side, facts: &'a ZoneFacts, verify: bool) -> Acting<'a> {
        let (placed, names) = (Vec::new(), HashMap::new());
        Acting { from, to, facts, verify, placed, names, old_names: 0, way: Route::Stream, typed: None }
    }

    /// Whether a file takes its name by a rename whose answer proves nothing: it counts once it was read there, and
    /// what is left hidden goes by `leftover.rs`.
    pub(super) fn renames(&self) -> bool {
        self.facts.placing == Placing::Rename
    }

    /// Whether a file can have no other name than its real one, from its first byte on.
    pub(super) fn is_direct(&self) -> bool {
        self.facts.placing == Placing::Direct
    }

    /// `there` is at the place of something this run put there.
    pub(super) fn placed_here(&self, there: &ZoneItem) -> bool {
        self.placed.iter().any(|placed| self.to.files().same_place(placed, there))
    }

    /// Whether this run put something somewhere.
    pub(super) fn has_placed(&self) -> bool {
        !self.placed.is_empty()
    }

    /// `placed` is where this run put it.
    pub(super) fn remember(&mut self, placed: ZoneItem) {
        if let Some(names) = placed.path.parent().and_then(|folder| self.names.get_mut(folder)) {
            names.taken.insert(&name_of(&placed.path));
        }
        self.placed.push(placed);
    }

    /// After an act that nobody can tell the end of: what is at either of `paths` may be the user's item it was about, so
    /// no later item of this run takes its place.
    pub(super) fn remember_there(&mut self, paths: [&Path; 2]) {
        for path in paths {
            if let Ok(Some(there)) = self.to.files().look(path, &CancelToken::new()) {
                self.remember(there);
            }
        }
    }

    /// After `error` of a try to take the name `path`: an empty file of ours that stays there is this run's, so no
    /// later item of it is asked about it or takes its place.
    pub(super) fn remember_left(&mut self, error: &ZoneError, path: &Path) {
        if matches!(error, ZoneError::LeftEmpty { .. })
            && let Ok(Some(left)) = self.to.files().look(path, &CancelToken::new())
        {
            self.remember(left);
        }
    }
}

/// One item on its way to the destination.
pub(crate) struct Incoming<'a> {
    /// The item as the plan saw it, or as a Retry found it.
    pub(super) source: &'a ZoneItem,
    /// Where it lands, when nothing is there.
    pub(super) target: PathBuf,
    /// Items come after it: an answer may be given for all.
    pub(super) more: bool,
}

/// Why one attempt at an item stopped.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The item, or the run, ends so.
    End(ItemEnd),
    /// A zone answered so; the user may be asked whether to try again.
    Zone {
        error: ZoneError,
        /// The zone's name.
        zone: String,
    },
}

impl Stop {
    /// `error` of `side`.
    pub(super) fn of(side: &Side, error: ZoneError) -> Stop {
        Stop::Zone { error, zone: side.name().to_owned() }
    }
}

impl From<ItemEnd> for Stop {
    fn from(end: ItemEnd) -> Self {
        Stop::End(end)
    }
}

/// An existing item that was renamed to make room: where it was and where it is.
pub(super) struct Moved {
    pub(super) was: PathBuf,
    pub(super) now: PathBuf,
}

/// A folder whose content is being copied.
struct OpenFolder<'p> {
    source: &'p ZoneItem,
    target: PathBuf,
    /// Everything in it was copied, of a move moved, so far.
    whole: bool,
}

/// The operation's own item at hand, and whether everything of it was copied, of a move moved, so far.
struct Top {
    source: PathBuf,
    whole: bool,
}

/// What is being copied at the moment: the folders from the operation's own item down, and that item.
#[derive(Default)]
struct Underway<'p> {
    open: Vec<OpenFolder<'p>>,
    top: Option<Top>,
    /// Something of some item stayed behind.
    has_left: bool,
}

impl Underway<'_> {
    /// Something of the item stays behind, and so do the folders it is in.
    fn not_whole(&mut self) {
        self.has_left = true;
        for folder in &mut self.open {
            folder.whole = false;
        }
        if let Some(top) = &mut self.top {
            top.whole = false;
        }
    }

    /// The innermost folder is done with: of a move its source goes, when everything in it did. One that holds more
    /// than the plan saw stays, and is said: what stays for an item of it has that item's line.
    fn close(&mut self, run: &mut ZoneRun<'_>, moving: Option<&mut Moving<'_>>) -> Result<(), ItemEnd> {
        let (Some(OpenFolder { source, target, whole }), Some(moving)) = (self.open.pop(), moving) else {
            return Ok(());
        };
        run.next_item();
        let went = if whole { moving.remove_folder(run, source, &target) } else { Ok(false) };
        let went = match went {
            Ok(false) if whole && !moving.left_out_of(source) => {
                Err(ItemEnd::Skip(ZoneError::NotEmpty.text(&name_of(&source.path), moving.zone())))
            }
            went => went,
        };
        if went == Ok(true) {
            run.report.moved_folder(&source.path);
        } else {
            self.not_whole();
        }
        went.map(drop).or_else(|end| noted(run, end))
    }
}

/// The line of an item that was left out or failed; any other end is the run's.
pub(super) fn noted(run: &mut ZoneRun<'_>, end: ItemEnd) -> Result<(), ItemEnd> {
    match end {
        ItemEnd::Skip(text) => run.line(LineKind::Skipped, text),
        ItemEnd::Fail(text) => run.line(LineKind::Failed, text),
        end => return Err(end),
    }
    Ok(())
}

/// Acts the plan (`act_all`). An item that is not copied has its line, and what is inside a folder that was not is left
/// out; an error that ends the run comes with everything before it in the report. `moving` takes the sources away.
pub(super) fn act(
    run: &mut ZoneRun<'_>,
    from: &Side,
    confirmed: &Confirmed,
    moving: Option<Moving<'_>>,
) -> Result<(), ItemEnd> {
    let Confirmed { plan, to, options } = confirmed;
    let mut acting = Acting::new(from, to, &plan.facts, options.verify);
    acting.way = plan.way;
    act_all(run, &mut acting, &plan.acts, moving, false)?;
    run.tell(Phase::Acting, None);
    Ok(())
}

/// Acts `acts`, in their order; whether everything of them was copied, of a move moved. `more` items come after them.
pub(super) fn act_all(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    acts: &[PlannedItem],
    mut moving: Option<Moving<'_>>,
    more: bool,
) -> Result<bool, ItemEnd> {
    let mut underway = Underway::default();
    let mut left_out: Vec<&Path> = Vec::new();
    for (index, planned) in acts.iter().enumerate() {
        let source = &planned.source;
        while underway.open.last().is_some_and(|folder| !source.path.starts_with(&folder.source.path)) {
            underway.close(run, moving.as_mut())?;
        }
        if planned.top {
            count(run, underway.top.replace(Top { source: source.path.clone(), whole: true }));
            if let Some(moving) = moving.as_mut() {
                moving.top_met(&source.path);
            }
        }
        if left_out.iter().any(|folder| source.path.starts_with(folder)) {
            continue;
        }
        let more = more || index + 1 < acts.len();
        let item = Incoming { source, target: landing(planned, underway.open.last()), more };
        run.next_item();
        run.tell(Phase::Acting, source.path.file_name());
        let acted = if source.kind == EntryKind::Folder {
            make_folder(run, acting, &item).map(|target| {
                underway.open.push(OpenFolder { source, target, whole: true });
                None
            })
        } else {
            one_file(run, acting, &item, moving.as_mut())
        };
        let end = match acted {
            Ok(None) => continue,
            Ok(Some(end)) => {
                // This item is copied; only what comes after it is not.
                if planned.top {
                    count(run, underway.top.take());
                }
                return Err(end);
            }
            Err(end) => end,
        };
        underway.not_whole();
        if source.kind == EntryKind::Folder {
            left_out.push(&source.path);
        }
        noted(run, end)?;
    }
    while !underway.open.is_empty() {
        underway.close(run, moving.as_mut())?;
    }
    count(run, underway.top);
    Ok(!underway.has_left)
}

/// One file copied, and of a move its source removed. With an end the copy is done and the run ends after it; a move that
/// ends there has not removed the source, so it is an error.
fn one_file(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    moving: Option<&mut Moving<'_>>,
) -> Result<Option<ItemEnd>, ItemEnd> {
    let placed = copy_file(run, acting, item)?;
    let Some(moving) = moving else { return Ok(placed.end) };
    match placed.end {
        // Its lines are of the old file alone.
        Some(end) => {
            run.line(LineKind::Failed, said(REPORT_KEPT_SOURCE_STOPPED, &placed.source.path));
            Err(end)
        }
        None => moving.remove_source(run, &placed).map(|()| None),
    }
}

/// An item of the operation that was copied whole, of a move moved whole, is done and named in the report.
fn count(run: &mut ZoneRun<'_>, top: Option<Top>) {
    if let Some(Top { source, whole: true }) = top {
        run.report.finished(source);
    }
}

/// Where an item lands: in the folder its own folder became, which has another name after Keep both.
fn landing(planned: &PlannedItem, folder: Option<&OpenFolder<'_>>) -> PathBuf {
    let inside = folder.filter(|folder| planned.source.path.parent() == Some(folder.source.path.as_path()));
    match (inside, planned.source.path.file_name()) {
        (Some(folder), Some(name)) => folder.target.join(name),
        _ => planned.target.clone(),
    }
}

/// The folder made, or the one that is there merged; where it is.
fn make_folder(run: &mut ZoneRun<'_>, acting: &mut Acting<'_>, item: &Incoming<'_>) -> Result<PathBuf, ItemEnd> {
    until_done(run, item, |run, aside| one_folder(run, acting, item, aside))
}

/// Tries until it is done, until the item ends or until the user wants no other try. An existing item that was renamed
/// for an item that then was not placed keeps its new name, and it is said.
pub(super) fn until_done<T>(
    run: &mut ZoneRun<'_>,
    item: &Incoming<'_>,
    mut attempt: impl FnMut(&mut ZoneRun<'_>, &mut Vec<Moved>) -> Result<T, Stop>,
) -> Result<T, ItemEnd> {
    let bytes = run.report.bytes_done;
    let mut aside = Vec::new();
    let end = loop {
        let end = match attempt(run, &mut aside) {
            Ok(done) => return Ok(done),
            Err(Stop::End(end)) => Err(end),
            Err(Stop::Zone { error, zone }) => again(run, item, &error, &zone),
        };
        // What was told of a failed attempt is taken back.
        run.report.bytes_done = bytes;
        if let Err(end) = end {
            break end;
        }
    };
    for Moved { was, now } in aside {
        let kept = TextArg::Path(now.to_string_lossy().into_owned());
        run.line(LineKind::Failed, said(REPORT_KEPT_RENAMED, &was).with("kept", kept));
    }
    Err(end)
}

/// What `error` means for the item: the run's end, with a line for the item under way; the item's, when another try
/// cannot help; else the user is asked, and `Ok` is another try.
fn again(run: &mut ZoneRun<'_>, item: &Incoming<'_>, error: &ZoneError, zone: &str) -> Result<(), ItemEnd> {
    let path = &item.source.path;
    let text = words(error, path, zone);
    if let Some(end) = ItemEnd::of_run(error) {
        if end != ItemEnd::Cancelled {
            run.line(LineKind::Failed, text);
        }
        return Err(end);
    }
    match error {
        ZoneError::PermissionDenied | ZoneError::Unsupported | ZoneError::Failed { .. } if !left_unlocked(error) => {
            match run.policies.error(path, text.clone(), item.more, run.questions) {
                Ok(ErrorDecision::Retry) => run.stop_if_cancelled(),
                Ok(ErrorDecision::Skip) => Err(ItemEnd::Skip(text)),
                Err(_) => Err(ItemEnd::Cancelled),
            }
        }
        _ => Err(ItemEnd::left_for(error, text)),
    }
}

fn left_unlocked(error: &ZoneError) -> bool {
    matches!(error, ZoneError::Failed { kind } if kind == LEFT_UNLOCKED)
}

/// What the report says of the item `path` after `error` of the zone named `zone`.
fn words(error: &ZoneError, path: &Path, zone: &str) -> Text {
    if left_unlocked(error) { said(REPORT_FAILED_LEFT_UNLOCKED, path) } else { error.text(&name_of(path), zone) }
}

/// `stop` once something was made for `source`: an item that is no longer itself is the copy's failure.
pub(super) fn after_an_act(source: &ZoneItem, stop: Stop) -> Stop {
    match stop {
        Stop::Zone { error: ZoneError::Changed | ZoneError::NotFound, .. } => {
            ItemEnd::Fail(said(REPORT_FAILED_CHANGED, &source.path)).into()
        }
        stop => stop,
    }
}

/// `stop` as the item's end: the user is not asked whether to try again.
pub(super) fn without_a_question(source: &ZoneItem, stop: Stop) -> ItemEnd {
    match stop {
        Stop::End(end) => end,
        Stop::Zone { error, zone } => {
            ItemEnd::of_run(&error).unwrap_or_else(|| ItemEnd::left_for(&error, words(&error, &source.path, &zone)))
        }
    }
}

/// The clean-up after `stop` met `end`, the run's: the item has its line, and no question follows. A stop that ends the
/// run itself stays.
pub(super) fn ended_by(run: &mut ZoneRun<'_>, source: &ZoneItem, stop: Stop, end: Option<ItemEnd>) -> Stop {
    let Some(end) = end else { return stop };
    let (kind, text) = match stop {
        Stop::End(ItemEnd::Skip(text)) => (LineKind::Skipped, text),
        Stop::End(ItemEnd::Fail(text)) => (LineKind::Failed, text),
        Stop::Zone { error, zone } if ItemEnd::of_run(&error).is_none() => {
            let kind = if ItemEnd::is_left_out(&error) { LineKind::Skipped } else { LineKind::Failed };
            (kind, words(&error, &source.path, &zone))
        }
        // The zone is lost, so no name is asked again.
        Stop::End(ItemEnd::Taken(_)) => return end.into(),
        stop => return stop,
    };
    run.line(kind, text);
    end.into()
}

/// One attempt at a folder.
fn one_folder(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    item: &Incoming<'_>,
    aside: &mut Vec<Moved>,
) -> Result<PathBuf, Stop> {
    run.stop_if_cancelled()?;
    let source = item.source;
    let now = look(run, acting.from, &source.path)?;
    // A folder's date changes with its content, which is looked at item by item.
    if !now.is_some_and(|now| (&now.id, now.kind) == (&source.id, source.kind)) {
        return Err(ItemEnd::Skip(said(REPORT_SKIPPED_CHANGED, &source.path)).into());
    }
    let to = acting.to;
    let mut target = item.target.clone();
    for _ in 0..TAKEN_ATTEMPTS {
        // Nothing is asked about what is listed there.
        if run.is_shut(to, &target) {
            break;
        }
        if let Some(there) = look(run, to, &target)? {
            if to.is_mounted_at(&there) {
                return Err(ItemEnd::Skip(said(REPORT_REFUSED_MOUNT_POINT, &there.path)).into());
            }
            match resolve(run, acting, item, &target, &there, run.cancel)? {
                // On in the path the zone lists, so that one folder has one path in the run: what is below is listed so.
                Resolution::Merge => return Ok(there.path),
                Resolution::Skip(text) => return Err(ItemEnd::Skip(text).into()),
                Resolution::Fail(text) => return Err(ItemEnd::Fail(text).into()),
                Resolution::Replace { .. } => {
                    return Err(ItemEnd::Skip(said(REPORT_SKIPPED_KIND_DIFFERS, &source.path)).into());
                }
                Resolution::KeepBoth(name) => target = target.with_file_name(name),
                Resolution::RenameExisting(name) => {
                    if make_room(run, acting, source, &there, &target, &name, aside)? == Room::Taken {
                        continue;
                    }
                }
            }
        }
        let admitted = run.reach.admit_new(&to.zone, &target).map_err(|error| run.refused(&target, &error))?;
        run.acted = true;
        let answer = admitted.files().make_folder(admitted.path());
        run.trace.step(|| TraceStep::new(TraceAct::Call("zone-make-folder"), vec![target.clone()], of_zone(&answer)));
        if let Err(error) = &answer
            && left_of_a_folder(error) == Leftover::Unknown
        {
            may_be_left(run, to, source, &target);
            run.shut(to, &target);
            // Another try would take what may lie there for a folder of the user's.
            return Err(without_a_question(source, Stop::of(to, error.clone())).into());
        }
        match acted(answer) {
            Acted::Done(made) => {
                let path = made.path.clone();
                acting.remember(made);
                return Ok(path);
            }
            Acted::Refused(ZoneError::Exists) => {}
            Acted::Unknown(error) => return Err(unanswered(run, to, &source.path, &error).into()),
            Acted::Refused(error) => return Err(Stop::of(to, error)),
            Acted::OnlySaid => return Err(Stop::of(to, ZoneError::OnlySaid)),
        }
    }
    Err(ItemEnd::Fail(said(REPORT_FAILED_EXISTS, &source.path)).into())
}

/// What is at `path` before anything of the item is made: a zone that is lost by then ends the run without a line. Once
/// an old file was deleted for the item its loss is said.
pub(super) fn look(run: &ZoneRun<'_>, side: &Side, path: &Path) -> Result<Option<ZoneItem>, Stop> {
    let found = side.files().look(path, run.cancel);
    found.map_err(|error| match ItemEnd::of_run(&error) {
        Some(end) if run.deleted_first.is_none() => Stop::End(end),
        _ => Stop::of(side, error),
    })
}

/// Whether a name was freed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Room {
    Made,
    /// Another item is there by now, or the free name was taken: nothing was renamed.
    Taken,
}

/// The item the user answered about leaves `target` for the name `free`; no other item ever does.
pub(super) fn make_room(
    run: &mut ZoneRun<'_>,
    acting: &mut Acting<'_>,
    source: &ZoneItem,
    answered: &ZoneItem,
    target: &Path,
    free: &OsStr,
    aside: &mut Vec<Moved>,
) -> Result<Room, Stop> {
    let to = acting.to;
    if acting.renames() {
        return make_room_proved(run, acting, source, answered, &target.with_file_name(free), aside);
    }
    // The name is taken at once or not at all: no cancel comes in between.
    let Some(now) = to.files().look(target, &CancelToken::new()).map_err(|error| Stop::of(to, error))? else {
        return Ok(Room::Made);
    };
    if !answered_about(answered, &now) {
        return Ok(Room::Taken);
    }
    let path = target.with_file_name(free);
    match rename_once(run, to, &now, &path)? {
        Acted::Done(renamed) => {
            aside.push(Moved { was: target.to_path_buf(), now: renamed.path.clone() });
            acting.remember(renamed);
            Ok(Room::Made)
        }
        Acted::Refused(ZoneError::Exists | ZoneError::Changed | ZoneError::NotFound) => Ok(Room::Taken),
        Acted::Refused(error) => {
            acting.remember_left(&error, &path);
            Err(Stop::of(to, error))
        }
        Acted::OnlySaid => {
            acting.remember_there([target, &path]);
            may_be_at(run, to, target, (target, &path));
            Err(ItemEnd::Fail(ZoneError::Unconfirmed.text(&name_of(&source.path), to.name())).into())
        }
        Acted::Unknown(error) => {
            may_be_at(run, to, target, (target, &path));
            Err(ItemEnd::lost(&error).into())
        }
    }
}

/// An act on `path` that nobody answered: it is done or not, it is not repeated, and it is said. The run's end.
pub(super) fn unanswered(run: &mut ZoneRun<'_>, side: &Side, path: &Path, error: &ZoneError) -> ItemEnd {
    let text = ZoneError::Unconfirmed.text(&name_of(path), side.name());
    run.line(LineKind::Failed, text.clone());
    ItemEnd::of_run(error).unwrap_or(ItemEnd::Lost(text))
}
