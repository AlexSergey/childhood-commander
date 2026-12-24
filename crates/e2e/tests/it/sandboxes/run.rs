//! The runner of the case files: each case in a fresh temporary folder, the app composed in sandbox mode, the steps
//! played through the engine's commands, the tree and the expectations checked, one report per feature.

pub(crate) mod agent;
mod viewer;
mod zones;

use std::collections::BTreeMap;
use std::fs::{self, File, Permissions};
use std::io::ErrorKind;
use std::os::fd::AsFd;
use std::os::macos::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use commander_app::{Composition, Host, HostDisks, Mode, Paths, compose};
use commander_control::{Call, PlayError, Played, Player, Witness, plays, settled, typed};
use commander_core::{
    ActionId, ActionView, Answerer, Arg, CaseRule, DestinationLimits, Dictionary, EntryKind, EntryView, Event,
    FOLDERS_FIRST_SETTING, FolderArg, FunctionKeys, KeyBinding, KeyChord, KeyCommand, KeyContext, KeymapEdit,
    ListingState, MaskMode, Modifier, Output, PanelId, PanelView, PickerKind, PlaceState, Placeholder, PreviewError,
    QuestionView, Refusal, SettingUpdate, SizeView, Snapshot, Sort, Text, TextArg, Timestamp, UserCommandDraft,
    UserCommandsEdit, VolumeFacts, Volumes, ZoneView, core_commands,
};
use commander_engine::Engine;
use commander_macos::{is_locked, set_flags};
use commander_operations::SandboxRoot;
use commander_sandbox::{Case, CaseFile, CaseKind, DiskAct, Expected, Side, Step, generate, setting_words};
use commander_store::DataFolder;
use commander_system::{LocalVolumes, SystemPrograms};
use commander_testing::{
    FakeClock, FakeDesktop, FakePreviews, FakeVolumes, FixedKeyboard, FixtureTree, Node, TreeSnapshot,
};
use serde::Serialize;

use crate::lines::{Names, SANDBOX_PATH, remember, text_line};
use crate::phones::support::phone_rules;
use crate::sandboxes::answer::{answer_words, given, key, masked, secrets};
use crate::sandboxes::disks::{self, CaseDisks};
use crate::sandboxes::phones::{CasePhones, holds_a_key};
use crate::support::{GUARD, NO_LIMIT, settle_with_space, view_of};
use agent::{AgentAnswers, AgentCase, AgentRun};
use zones::Seen;

/// The sandbox's "now", the generator's and the clock's.
pub(crate) const NOW: u64 = 1_700_000_000;

/// The language the window tells: the goldens' words are its.
const LANGUAGE: &str = "en";

/// The mode a folder of the case file is given back before the temporary folder is removed.
const RESTORED_MODE: u32 = 0o700;

/// `fixtures/sandboxes` of the repository, from `CARGO_MANIFEST_DIR`.
pub(crate) fn case_files_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sandboxes")
}

/// Whether a folder of mode `0o000` can still be read, as it can when the tests run as root.
pub(crate) fn root_reads_a_locked_folder() -> bool {
    let tree = FixtureTree::build(&[Node::Folder("locked")]).expect("a fixture tree");
    let locked = tree.root().join("locked");
    fs::set_permissions(&locked, Permissions::from_mode(0o000)).expect("the folder's mode");
    let _restore = Restore { locked: Vec::new(), folders: vec![locked.clone()] };
    fs::read_dir(&locked).is_ok()
}

/// Who plays a case's steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Driver {
    /// The runner on its own player, as built.
    Direct,
    /// An agent's session in the sandbox: each step with a tool as a `tools/call`, the others on the session's player.
    Agent,
}

/// What a feature's run gives: the text report and the JSON of what the core answered, for the UI's tests.
pub(crate) struct FeatureRun {
    pub(crate) report: String,
    pub(crate) answers: String,
    /// In agent mode, what the session left of each case, in the file's order.
    pub(crate) agent: Vec<AgentCase>,
}

/// The JSON of a feature: `fixtures/sandboxes/golden/<feature>.json`. What every case answered alike is written once:
/// the actions, the keymap and each folder whose rows every case listed the same (`home`, as the generator lays out
/// the whole case file for each case).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiCases {
    feature: String,
    now: u64,
    actions: Vec<ActionView>,
    keymap: Vec<KeyBinding>,
    folders: BTreeMap<String, Vec<UiEntry>>,
    cases: Vec<UiCase>,
}

impl UiCases {
    /// The cases of `feature`, what they share lifted out of them; `Err` when two cases were shown other actions or
    /// another keymap.
    fn of(feature: &str, mut cases: Vec<UiCase>) -> Result<UiCases, String> {
        let (actions, keymap) =
            cases.first().map(|case| (case.actions.clone(), case.keymap.clone())).unwrap_or_default();
        if cases.iter().any(|case| case.actions != actions || case.keymap != keymap) {
            return Err(format!("{feature}: the cases were shown other actions or another keymap"));
        }
        let shared: Vec<String> = cases
            .first()
            .map(|first| {
                first
                    .folders
                    .iter()
                    .filter(|(folder, rows)| cases.iter().all(|case| case.folders.get(*folder) == Some(*rows)))
                    .map(|(folder, _)| folder.clone())
                    .collect()
            })
            .unwrap_or_default();
        let mut folders = BTreeMap::new();
        for case in &mut cases {
            for folder in &shared {
                if let Some(rows) = case.folders.remove(folder) {
                    folders.insert(folder.clone(), rows);
                }
            }
        }
        Ok(UiCases { feature: feature.to_owned(), now: NOW, actions, keymap, folders, cases })
    }
}

/// What the core answered to one case; its actions and keymap are written once for the feature.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiCase {
    name: String,
    kind: CaseKind,
    #[serde(skip)]
    actions: Vec<ActionView>,
    #[serde(skip)]
    keymap: Vec<KeyBinding>,
    /// The zones at the start, of a case with phones or disks alone; each `id` is its place in the list, from 1.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    zones: Vec<ZoneView>,
    folders: BTreeMap<String, Vec<UiEntry>>,
    steps: Vec<UiStep>,
    /// Whether the case expects something of a viewer: the UI's mock has none of its own and leaves such a case out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    expects_viewer: bool,
    /// The case's sandbox, written `SANDBOX_PATH` in the JSON.
    #[serde(skip)]
    sandbox: String,
    /// What the agent's session left, in agent mode.
    #[serde(skip)]
    pub(crate) agent: Option<AgentCase>,
}

/// A row as the core lists it, without its id (listing-scoped) and its selection; a date later than the sandbox's
/// "now", which only an operation writes (by the machine's clock), is written as `NOW`, so the JSON does not depend
/// on when the test ran.
#[derive(PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct UiEntry {
    name: String,
    kind: EntryKind,
    size: SizeView,
    modified: Option<Timestamp>,
    hidden: bool,
    extension: Option<String>,
}

impl From<&EntryView> for UiEntry {
    fn from(entry: &EntryView) -> Self {
        Self {
            name: entry.name.clone(),
            kind: entry.kind,
            size: entry.size,
            modified: entry.modified.map(|at| if at.secs() > NOW { Timestamp::from_secs(NOW) } else { at }),
            hidden: entry.hidden,
            extension: entry.extension.clone(),
        }
    }
}

/// A step, the folder its panel showed after it, with its zone when that is not the startup disk (`open-zone` has a
/// `zone` of its own), the events it brought but `panel-changed`, its refusal, and the rows
/// of each panel the operation it ended listed again.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiStep {
    #[serde(flatten)]
    step: Step,
    #[serde(skip_serializing_if = "Option::is_none")]
    folder_zone: Option<String>,
    folder: String,
    events: Vec<Event>,
    refusal: Option<Refusal>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    listed: BTreeMap<PanelId, UiListing>,
}

/// A panel listed again after an operation: its folder, by its segments joined with `/`, with its zone when that is not
/// the startup disk, and its rows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiListing {
    #[serde(skip_serializing_if = "Option::is_none")]
    zone: Option<String>,
    folder: String,
    rows: Vec<UiEntry>,
}

/// Every case of `feature`, negatives first as the file has them: the report and the answers, or why a case failed.
pub(crate) fn run_feature(feature: &str) -> Result<FeatureRun, String> {
    run_feature_with(feature, Driver::Direct)
}

/// `run_feature` with `driver`. `Agent` never writes a golden, whatever `UPDATE_GOLDEN` says.
pub(crate) fn run_feature_with(feature: &str, driver: Driver) -> Result<FeatureRun, String> {
    let case_file = CaseFile::read(&case_files_folder(), feature).map_err(|error| format!("{feature}: {error}"))?;
    let mut lines = vec![format!("feature {feature}")];
    let mut cases = Vec::new();
    for (index, case) in case_file.cases.iter().enumerate() {
        let number = index + 1;
        lines.push(format!("case {number} {}: {}", kind_word(case.kind), case.name));
        let (case_lines, ui_case) = run_case(&case_file, case, driver)
            .map_err(|failure| format!("feature {feature}, case {number} `{}`: {failure}", case.name))?;
        lines.extend(case_lines);
        cases.push(ui_case);
    }
    let agent = cases.iter_mut().filter_map(|case| case.agent.take()).collect();
    let ui = UiCases::of(feature, cases)?;
    let pretty = serde_json::to_string_pretty(&ui).map_err(|error| format!("{feature}: {error}"))? + "\n";
    let answers = ui.cases.iter().fold(pretty, |json, case| json.replace(&case.sandbox, SANDBOX_PATH));
    Ok(FeatureRun { report: lines.join("\n") + "\n", answers, agent })
}

/// One expectation against the sandbox at `root`: its report text (`home/a.txt size 2048`), or what was found instead.
pub(crate) fn check_expected(root: &Path, expected: &Expected) -> Result<String, String> {
    let shown = &expected.path;
    let path = root.join(shown);
    let metadata = fs::symlink_metadata(&path).ok();
    let found = || found(&path, metadata.as_ref());
    let (report, holds) = if let Some(text) = &expected.text {
        let holds = metadata.as_ref().is_some_and(fs::Metadata::is_file)
            && fs::read(&path).is_ok_and(|bytes| bytes == text.as_bytes());
        (format!("{shown} text {text:?}"), holds)
    } else if let Some(size) = expected.size {
        let holds = metadata.as_ref().is_some_and(|meta| meta.is_file() && meta.len() == size);
        (format!("{shown} size {size}"), holds)
    } else if expected.folder == Some(true) {
        (format!("{shown} folder"), metadata.as_ref().is_some_and(fs::Metadata::is_dir))
    } else if let Some(target) = &expected.link {
        let holds = metadata.as_ref().is_some_and(fs::Metadata::is_symlink)
            && fs::read_link(&path).is_ok_and(|read| read == Path::new(target));
        (format!("{shown} link {target}"), holds)
    } else if expected.absent == Some(true) {
        (format!("{shown} absent"), metadata.is_none())
    } else if let Some(mode) = expected.mode {
        let report = format!("{shown} mode {mode:#o}");
        return match metadata.as_ref().map(|meta| meta.permissions().mode() & 0o777) {
            Some(found) if found == mode => Ok(report),
            Some(found) => Err(format!("expected {report}, found mode {found:#o}")),
            None => Err(format!("expected {report}, found nothing")),
        };
    } else if let Some(locked) = expected.locked {
        let word = |locked: bool| if locked { "locked" } else { "unlocked" };
        let report = format!("{shown} {}", word(locked));
        return match metadata.as_ref().map(|meta| is_locked(meta.st_flags())) {
            Some(found) if found == locked => Ok(report),
            Some(found) => Err(format!("expected {report}, found {}", word(found))),
            None => Err(format!("expected {report}, found nothing")),
        };
    } else {
        return Err(format!("{shown}: the expectation says nothing"));
    };
    if holds { Ok(report) } else { Err(format!("expected {report}, found {}", found())) }
}

/// A case's tree diff judged by its kind: a negative case must leave it empty.
pub(crate) fn judge(kind: CaseKind, diff: &str) -> Result<String, String> {
    if diff.is_empty() {
        return Ok("tree unchanged".to_owned());
    }
    let lines = indented(diff);
    match kind {
        CaseKind::Negative => Err(format!("a negative case changed the sandbox:\n{lines}")),
        CaseKind::Positive => Ok(format!("tree changed\n{lines}")),
    }
}

/// What is at `path`, for a failed expectation.
fn found(path: &Path, metadata: Option<&fs::Metadata>) -> String {
    match metadata {
        None => "nothing".to_owned(),
        Some(meta) if meta.is_symlink() => match fs::read_link(path) {
            Ok(target) => format!("a link to {}", target.display()),
            Err(error) => format!("a link that cannot be read ({error})"),
        },
        Some(meta) if meta.is_dir() => "a folder".to_owned(),
        Some(meta) => format!("a file of {} bytes", meta.len()),
    }
}

fn indented(lines: &str) -> String {
    lines.lines().map(|line| format!("    {line}")).collect::<Vec<_>>().join("\n")
}

fn kind_word(kind: CaseKind) -> &'static str {
    match kind {
        CaseKind::Negative => "negative",
        CaseKind::Positive => "positive",
    }
}

/// When dropped, clears the locked flag of each locked file, then gives each folder the mode `RESTORED_MODE` back (a
/// flag and a mode change, never a removal), so the temporary folder can always be removed.
pub(crate) struct Restore {
    locked: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

impl Restore {
    /// Every file the case file locks and every folder it gives a mode, in the sandbox `folder`.
    fn of(case_file: &CaseFile, folder: &Path) -> Restore {
        let cases = || case_file.cases.iter();
        Restore {
            locked: cases()
                .flat_map(|case| &case.files)
                .filter(|file| file.locked == Some(true))
                .map(|file| folder.join(&file.path))
                .collect(),
            folders: cases()
                .flat_map(|case| &case.dirs)
                .filter(|dir| dir.mode.is_some())
                .map(|dir| folder.join(&dir.path))
                .collect(),
        }
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        for path in &self.locked {
            if let Ok(file) = File::open(path) {
                let _ = set_flags(file.as_fd(), 0);
            }
        }
        for folder in &self.folders {
            let _ = fs::set_permissions(folder, Permissions::from_mode(RESTORED_MODE));
        }
    }
}

/// The volumes of a case: `LocalVolumes`, or a `FakeVolumes` answering, for every path under the sandbox, the
/// sandbox's own `LocalVolumes` facts with the case's `VolumeSpec` laid over them (`limits` rebuilt with
/// `DestinationLimits::of(file_system, name_max, case_sensitive, file_size_bits)`).
pub(crate) fn volumes_of(case: &Case, sandbox: &Path) -> Result<Arc<dyn Volumes>, String> {
    let Some(spec) = &case.volume else { return Ok(Arc::new(LocalVolumes::default())) };
    let own = LocalVolumes::default().facts(sandbox).map_err(|error| error.to_string())?;
    let file_system = spec.file_system.clone().unwrap_or_else(|| own.file_system.clone());
    let name_max = spec.name_max.unwrap_or(own.limits.name_max);
    let case_sensitive = spec.case_sensitive.unwrap_or(own.limits.case == CaseRule::Sensitive);
    // A limit of `2^bits - 1` bytes; none is 64 bits.
    let size_bits = spec.file_size_bits.or_else(|| own.limits.max_file_size.map(|max| 64 - max.get().leading_zeros()));
    let facts = VolumeFacts {
        limits: DestinationLimits::of(&file_system, Some(name_max), Some(case_sensitive), size_bits),
        file_system,
        read_only: spec.read_only.unwrap_or(own.read_only),
        trash: spec.trash.unwrap_or(own.trash),
        ..own
    };
    Ok(Arc::new(FakeVolumes::new().with(sandbox, facts)))
}

/// The app's host for a case: its disks simulated, its volumes, its phones' bus.
fn host_of(case: &Case, sandbox: &Path, disks: &CaseDisks, phones: &CasePhones) -> Result<Host, String> {
    Ok(Host {
        disks: HostDisks::Simulated(disks.disks()),
        space: disks.space(),
        slow: NO_LIMIT,
        clock: Arc::new(FakeClock::at(NOW)),
        volumes: volumes_of(case, sandbox)?,
        keyboard: Arc::new(FixedKeyboard::new(FunctionKeys::Standard)),
        programs: Arc::new(SystemPrograms),
        previews: Arc::new(FakePreviews::refusing(PreviewError::Unreadable)),
        desktop: Arc::new(FakeDesktop::new()),
        usb: phones.usb(),
        phone_rules: phone_rules(),
    })
}

/// One case in a fresh temporary folder: its lines after the case's own and what the core answered, or why it failed.
/// Its tree and its phones are asked last, once the app and its threads are gone.
pub(crate) fn run_case(case_file: &CaseFile, case: &Case, driver: Driver) -> Result<(Vec<String>, UiCase), String> {
    let mut phones = CasePhones::of(case);
    let run = run_with(case_file, case, &mut phones, driver);
    if run.is_ok() {
        phones.assert_kept();
    } else {
        phones.forget_cues();
    }
    run
}

/// A case composed in sandbox mode, its panels not listed yet.
pub(crate) struct ComposedCase {
    /// The app. Its fields drop in this order: the app and its threads first, then the case's flags and modes given
    /// back, then the temporary folder removed, which a locked file or a closed folder would keep.
    pub(crate) composition: Composition,
    /// Gives the case's locked files and folder modes back when it is dropped.
    pub(crate) restore: Restore,
    /// The case's disks, which the app's host simulates.
    pub(crate) disks: CaseDisks,
    /// The sandbox's root, as the app opened it.
    pub(crate) sandbox: PathBuf,
    /// The sandbox's data folder, relative to `sandbox`: a setting written there is no change of the tree.
    pub(crate) data: PathBuf,
    /// The folder beside the sandbox that nothing may change.
    pub(crate) outside: PathBuf,
    /// The temporary folder: `sandbox/` and `outside/canary.txt`.
    pub(crate) tree: FixtureTree,
}

/// `case` of `case_file` in a fresh temporary folder: the case file generated into its sandbox, the app composed in
/// sandbox mode on the case's disks and on `phones`. The disks are made here, since their roots are below the sandbox
/// the app opens.
pub(crate) fn compose_case(case_file: &CaseFile, case: &Case, phones: &CasePhones) -> Result<ComposedCase, String> {
    compose_case_with(case_file, case, phones, |_| {})
}

/// `compose_case`, the host changed by `prepare` before the app is composed on it.
pub(crate) fn compose_case_with(
    case_file: &CaseFile,
    case: &Case,
    phones: &CasePhones,
    prepare: impl FnOnce(&mut Host),
) -> Result<ComposedCase, String> {
    let tree = FixtureTree::build(&[Node::Folder("sandbox"), Node::File("outside/canary.txt", 6)])
        .map_err(|error| error.to_string())?;
    let folder = tree.root().join("sandbox");
    let restore = Restore::of(case_file, &folder);
    generate(case_file, &folder, Timestamp::from_secs(NOW)).map_err(|error| error.to_string())?;

    let root = SandboxRoot::open(&folder).map_err(|error| error.to_string())?;
    let sandbox = root.path().to_path_buf();
    // A setting a case writes lands in the data folder: it is not a change of the tree.
    let data = root.data_folder().strip_prefix(&sandbox).map_err(|error| error.to_string())?.to_path_buf();
    let paths = Paths {
        data_folder: DataFolder::open(root.data_folder()).map_err(|error| error.to_string())?,
        home: root.home(),
        applications: root.applications(),
    };
    let disks = CaseDisks::of(case, &sandbox);
    let mut host = host_of(case, &sandbox, &disks, phones)?;
    prepare(&mut host);
    let composition = compose(paths, host, Mode::Sandbox { root }).map_err(|error| error.to_string())?;
    let outside = tree.root().join("outside");
    Ok(ComposedCase { composition, restore, disks, sandbox, data, outside, tree })
}

/// The steps' player: the runner's own, or an agent's session on the same receiver.
enum Plays<'e> {
    Direct(Player<'e>),
    Agent(AgentRun<'e>),
}

impl<'e> Plays<'e> {
    /// The player the steps are played on: an agent's session has its own.
    fn player(&mut self) -> &mut Player<'e> {
        match self {
            Plays::Direct(player) => player,
            Plays::Agent(agent) => agent.player(),
        }
    }

    /// Ends the play: in agent mode, every answer counted was reported, and what the session left.
    fn finish(self, recorder: &Recorder<'_>) -> Result<Option<AgentCase>, String> {
        match self {
            Plays::Direct(_) => Ok(None),
            Plays::Agent(agent) => {
                recorder.agent.as_ref().map_or(Ok(()), AgentAnswers::left)?;
                agent.finish().map(Some)
            }
        }
    }
}

fn run_with(
    case_file: &CaseFile,
    case: &Case,
    phones: &mut CasePhones,
    driver: Driver,
) -> Result<(Vec<String>, UiCase), String> {
    let ComposedCase { tree, sandbox, data, outside, mut disks, composition, restore: _restore } =
        compose_case(case_file, case, phones)?;
    let engine = &composition.engine;
    let events = engine.subscribe();
    // As the window does first: until then the names of the favourites removed wait for it.
    engine.hello(&[LANGUAGE.to_owned()]).map_err(|error| error.to_string())?;
    let snapshot = listed_with(engine, &events, phones, &disks)?;
    let mut recorder = Recorder::new(&sandbox, &snapshot, phones, &mut disks);
    remember(&mut recorder.names, &snapshot.left);
    remember(&mut recorder.names, &snapshot.right);
    recorder.keep_folder(&snapshot.left);
    recorder.keep_folder(&snapshot.right);
    let mut plays = match driver {
        Driver::Direct => Plays::Direct(Player::new(engine, events, GUARD)),
        Driver::Agent => {
            recorder.agent = Some(AgentAnswers::new(&case.name));
            Plays::Agent(AgentRun::open(engine, events, &mut recorder)?)
        }
    };

    let before = TreeSnapshot::take_without(&sandbox, &data).map_err(|error| error.to_string())?;
    let canary = TreeSnapshot::take(&outside).map_err(|error| error.to_string())?;

    let mut ui_steps = Vec::new();
    let mut kept_secret = Vec::new();
    for (index, step) in case.steps.iter().enumerate() {
        let number = index + 1;
        let shown = engine.snapshot().map_err(|error| error.to_string())?;
        let question = shown.question;
        recorder.lines.push(format!("  step {number} {}", step_words(step, question.as_ref(), &shown.keymap)));
        recorder.begin_step();
        let played = match &mut plays {
            Plays::Direct(player) => play_step(player, &mut recorder, step, question.as_ref()),
            Plays::Agent(agent) => agent.play_step(&mut recorder, step, number, question.as_ref()),
        };
        played
            .and(recorder.failure.take().map_or(Ok(()), Err))
            .map_err(|failure| format!("step {number}: {failure}"))?;
        kept_secret.extend(secrets(step, question.as_ref()));
        let events = recorder.end_step();
        recorder.lines.extend(recorder.phones.opened_line(step).map(|line| format!("    {line}")));
        recorder.lines.extend(viewer::switched(step, engine)?);
        let panel = panel_for(engine, step_side(step))?;
        let (folder, folder_zone) = (folder_of(engine, panel)?.join("/"), recorder.seen.zone_of(panel));
        let refusal = recorder.refusal.take();
        let listed = std::mem::take(&mut recorder.listed);
        let step = masked(step, question.as_ref());
        ui_steps.push(UiStep { step, folder_zone, folder, events, refusal, listed });
    }
    viewer::check(plays.player(), &mut recorder, &case.expect, GUARD)?;
    // A report's check that failed after the last step's own check, in its end.
    if let Some(failure) = recorder.failure.take() {
        return Err(failure);
    }
    let serialized = serde_json::to_string(&ui_steps)
        .map_err(|error| error.to_string())?
        .replace(&*sandbox.to_string_lossy(), SANDBOX_PATH);
    let report = recorder.lines.join("\n");
    let holds =
        |path: &Path| serialized.contains(&*path.to_string_lossy()) || report.contains(&*path.to_string_lossy());
    if [tree.root(), sandbox.as_path()].iter().any(|path| holds(path)) {
        return Err("a golden would hold a path of this machine".to_owned());
    }
    if kept_secret.iter().any(|secret| serialized.contains(secret) || report.contains(secret)) {
        return Err("a golden would hold a secret".to_owned());
    }
    let agent = plays.finish(&recorder)?;
    let ui_case = UiCase {
        name: case.name.clone(),
        kind: case.kind,
        actions: snapshot.actions,
        keymap: snapshot.keymap,
        zones: std::mem::take(&mut recorder.seen.at_start),
        folders: std::mem::take(&mut recorder.folders),
        steps: ui_steps,
        expects_viewer: case.expect.viewer.is_some() || case.expect.quick_view.is_some(),
        sandbox: sandbox.to_string_lossy().into_owned(),
        agent,
    };

    let mut lines = recorder.lines;
    // What is left on the disk and on the phones is looked at once the app and its threads are gone.
    drop(composition);
    let answers = serde_json::to_string(&ui_case).map_err(|error| error.to_string())?;
    if let Some(leak) = leaked(&answers).or_else(|| leaked(&lines.join("\n"))) {
        return Err(leak.to_owned());
    }
    let after = TreeSnapshot::take_without(&sandbox, &data).map_err(|error| error.to_string())?;
    let judged = judge(case.kind, &before.diff(&after))?;
    lines.push(format!("  {judged}"));
    if !phones.is_empty() {
        lines.push(format!("  {}", phones.judge(case.kind)?));
    }
    for expected in &case.expect.phone {
        lines.push(format!("  phone {}: ok", phones.check(expected)?));
    }
    for expected in &case.expect.after {
        lines.push(format!("  after {}: ok", check_expected(&sandbox, expected)?));
    }
    disks.assert_kept();
    let changed = canary.diff(&TreeSnapshot::take(&outside).map_err(|error| error.to_string())?);
    if !changed.is_empty() {
        return Err(format!("nothing outside the sandbox may change:\n{}", indented(&changed)));
    }
    Ok((lines, ui_case))
}

/// Why `text` may not be a golden: it holds an address of the view channel, a serial number or a key of a phone, or the
/// id or the key of a disk.
fn leaked(text: &str) -> Option<&'static str> {
    if text.contains("view://") {
        Some("a golden would hold an address of the view channel")
    } else if holds_a_key(text) {
        Some("a golden would hold a serial number or a key of a phone")
    } else if disks::holds_a_key(text) {
        Some("a golden would hold the id or the key of a disk")
    } else {
        None
    }
}

/// Both panels listed and the zones of the case's phones and disks there, with their space, every event so far
/// received: no phone or disk comes in a step unless the step says so.
pub(crate) fn listed_with(
    engine: &Engine,
    events: &Receiver<Event>,
    phones: &CasePhones,
    disks: &CaseDisks,
) -> Result<Snapshot, String> {
    let snapshot = settle_with_space(engine, events);
    if phones.is_empty() && disks.is_empty() {
        return Ok(snapshot);
    }
    loop {
        let zones = engine.snapshot().map_err(|error| error.to_string())?.zones;
        if phones.are_told_by(&zones) && disks.are_told_by(&zones) {
            break;
        }
        events.recv_timeout(GUARD).map_err(|_| "the phones and the disks did not come within the guard")?;
    }
    Ok(settle_with_space(engine, events))
}

/// A step as its report line writes it: `open left photos`, `select left a, b`, `run left demo.peek`, `key left ⇧F6`
/// (then ` unbound` or ` ui-only`), `setting hotkeys.preset mac`, `save-command <name>`, `run-command left <name>`,
/// `command left compare-panels`, `pick Home` (then ` other`), `open-zone right My phone — Internal`,
/// `unplug My phone`, `zone-act left CARD eject`, `unplug-disk CARD`.
fn step_words(step: &Step, question: Option<&QuestionView>, keymap: &[KeyBinding]) -> String {
    match step {
        Step::Open { panel, name } => format!("open {} {name}", side_word(*panel)),
        Step::Parent { panel } => format!("parent {}", side_word(*panel)),
        Step::View { panel, name } => format!("view {} {name}", side_word(*panel)),
        Step::Cursor { panel, name } => format!("cursor {} {name}", side_word(*panel)),
        Step::Select { panel, names } => format!("select {} {}", side_word(*panel), names.join(", ")),
        Step::Activate { panel } => format!("activate {}", side_word(*panel)),
        Step::Run { panel, action } => format!("run {} {action}", side_word(*panel)),
        Step::Filter { panel, text } => format!("filter {} {text}", side_word(*panel)),
        Step::QuickSearch { panel, text } => format!("quick-search {} {text}", side_word(*panel)),
        Step::Pick { label, other } => format!("pick {label}{}", if *other { " other" } else { "" }),
        Step::SelectByMask { panel } => format!("select-by-mask {}", side_word(*panel)),
        Step::UnselectByMask { panel } => format!("unselect-by-mask {}", side_word(*panel)),
        Step::Key { panel, key, modifiers } => key_words(*panel, key, modifiers, keymap),
        Step::Setting { key, value } => format!("setting {key} {}", setting_words(value)),
        Step::Bind { chord, command } => format!("bind {} {command}", chord.label()),
        Step::Unbind { chord } => format!("unbind {}", chord.label()),
        Step::ResetKeys {} => "reset-keys".to_owned(),
        Step::SaveCommand { name, .. } => format!("save-command {name}"),
        Step::RunCommand { panel, name } => format!("run-command {} {name}", side_word(*panel)),
        Step::Command { panel, command } => format!("command {} {command}", side_word(*panel)),
        Step::Answer { answer, for_all, values } => answer_words(answer, *for_all, values, question),
        Step::OpenZone { panel, zone } => format!("open-zone {} {zone}", side_word(*panel)),
        Step::Unplug { phone } => format!("unplug {phone}"),
        Step::Plug { phone } => format!("plug {phone}"),
        Step::Unlock { phone } => format!("unlock {phone}"),
        Step::AllowAccess { phone } => format!("allow-access {phone}"),
        Step::ZoneAct { panel, zone, act } => format!("zone-act {} {zone} {}", side_word(*panel), act_word(*act)),
        Step::UnplugDisk { disk } => format!("unplug-disk {disk}"),
        Step::PlugDisk { disk } => format!("plug-disk {disk}"),
    }
}

fn act_word(act: DiskAct) -> &'static str {
    match act {
        DiskAct::Eject => "eject",
        DiskAct::Unmount => "unmount",
        DiskAct::Mount => "mount",
    }
}

fn key_words(panel: Side, key: &str, modifiers: &[Modifier], keymap: &[KeyBinding]) -> String {
    let Ok(chord) = KeyChord::new(key, modifiers) else { return format!("key {} {key}", side_word(panel)) };
    let mut words = format!("key {} {}", side_word(panel), chord.label());
    match keymap.iter().find(|binding| binding.chord == chord) {
        None => words.push_str(" unbound"),
        Some(binding) if !plays(&binding.command) => words.push_str(" ui-only"),
        Some(_) => {}
    }
    words
}

/// The panel a step is about; an answer is about the question, not a panel, and a cable about a phone or a disk.
fn step_side(step: &Step) -> Option<Side> {
    match step {
        Step::Open { panel, .. }
        | Step::Parent { panel }
        | Step::Cursor { panel, .. }
        | Step::View { panel, .. }
        | Step::Select { panel, .. }
        | Step::Activate { panel }
        | Step::Run { panel, .. }
        | Step::Key { panel, .. }
        | Step::Filter { panel, .. }
        | Step::QuickSearch { panel, .. }
        | Step::SelectByMask { panel }
        | Step::UnselectByMask { panel }
        | Step::RunCommand { panel, .. }
        | Step::Command { panel, .. }
        | Step::OpenZone { panel, .. }
        | Step::ZoneAct { panel, .. } => Some(*panel),
        Step::Pick { .. }
        | Step::Setting { .. }
        | Step::Bind { .. }
        | Step::Unbind { .. }
        | Step::ResetKeys {}
        | Step::SaveCommand { .. }
        | Step::Answer { .. }
        | Step::Unplug { .. }
        | Step::Plug { .. }
        | Step::Unlock { .. }
        | Step::AllowAccess { .. }
        | Step::UnplugDisk { .. }
        | Step::PlugDisk { .. } => None,
    }
}

fn side_word(side: Side) -> &'static str {
    match side {
        Side::Left => "left",
        Side::Right => "right",
    }
}

fn panel_of(side: Side) -> PanelId {
    match side {
        Side::Left => PanelId::Left,
        Side::Right => PanelId::Right,
    }
}

/// Writes the events the steps of one case bring, one line each, as the player's `Witness`, and keeps what the JSON
/// of the UI's cases holds.
struct Recorder<'a> {
    names: Names,
    root: &'a Path,
    phones: &'a mut CasePhones,
    disks: &'a mut CaseDisks,
    lines: Vec<String>,
    seen: Seen,
    /// The rows of each folder a panel showed, by its segments joined with `/`, its zone and a `:` before them when that
    /// is not the startup disk.
    folders: BTreeMap<String, Vec<UiEntry>>,
    /// The events of the step being played that have a line.
    step_events: Vec<Event>,
    /// The refusal of the step's last refused command.
    refusal: Option<Refusal>,
    /// Each panel the operation the step ended listed again.
    listed: BTreeMap<PanelId, UiListing>,
    /// The panel whose sizing or count the step waits for, and whether its first unsettled `panel-changed` was
    /// written: the later unsettled ones are not (their number follows the machine's speed).
    settling: Option<(PanelId, bool)>,
    /// A phone failed as the step's end came: the runner ends the step itself, once the places settle.
    took_over: bool,
    /// How many refusals the player told: a tool's refusal the engine gave was told before it answered.
    refusals: usize,
    /// In agent mode, the agent's answers whose report lines are checked and taken out.
    agent: Option<AgentAnswers>,
    /// Why the case fails, found by the agent mode's check of a report.
    failure: Option<String>,
}

impl<'a> Recorder<'a> {
    fn new(root: &'a Path, start: &Snapshot, phones: &'a mut CasePhones, disks: &'a mut CaseDisks) -> Self {
        let seen = Seen::of(start, !phones.is_empty() || !disks.is_empty());
        Self {
            names: Names::new(),
            root,
            phones,
            disks,
            lines: Vec::new(),
            seen,
            folders: BTreeMap::new(),
            step_events: Vec::new(),
            refusal: None,
            listed: BTreeMap::new(),
            settling: None,
            took_over: false,
            refusals: 0,
            agent: None,
            failure: None,
        }
    }
}

impl Witness for Recorder<'_> {
    /// Writes the line of `event`, if it has one; `false` for one that no step waits for.
    fn saw(&mut self, event: &Event) -> bool {
        // How many of a viewer's events come depends on how fast a file is read, and their bodies hold what is in it:
        // no line, and no wait ends on one by what the recorder says (`viewer::check` looks at the snapshot).
        if matches!(event, Event::ViewerChanged { .. } | Event::QuickViewChanged { .. }) {
            return false;
        }
        let Some(event) = self.as_direct(event) else { return false };
        let event = event.as_ref();
        if self.seen.is_only_space(event) {
            return false;
        }
        if let Event::PanelChanged { panel, view } = event {
            remember(&mut self.names, view);
            self.keep_folder(view);
            if let Some((settling, written)) = &mut self.settling
                && panel == settling
                && !settled(view)
            {
                if *written {
                    return true;
                }
                *written = true;
            }
        }
        self.step_events.push(event.clone());
        self.lines.push(self.line_of(event));
        true
    }

    fn refused(&mut self, refusal: &Refusal) {
        self.refusals += 1;
        self.lines.push(format!("    {}", refusal_line(refusal, self.root)));
        self.refusal = Some(refusal.clone());
    }

    fn settling(&mut self, panel: Option<PanelId>) {
        self.settling = panel.map(|panel| (panel, false));
    }

    fn listed_again(&mut self, panel: PanelId, view: &PanelView) {
        let listing = self.listing_of(view);
        self.listed.insert(panel, listing);
    }

    fn takes_over(&mut self) -> bool {
        self.took_over = self.phones.have_failed();
        self.took_over
    }
}

/// Plays `call` for a step: a step that did not end within the guard, and a player's error, fail the case; when a
/// phone failed as it ended, the places settle. Whether the engine took the call.
fn play(player: &mut Player<'_>, recorder: &mut Recorder<'_>, call: Call<'_>) -> Result<bool, String> {
    match player.play(call, recorder).map_err(|error| error.to_string())? {
        Played::Running => Err("the step did not end within the guard".to_owned()),
        Played::Refused(_) => Ok(false),
        Played::Done => {
            if std::mem::take(&mut recorder.took_over) {
                recorder.places_settle(player)?;
            }
            Ok(true)
        }
    }
}

/// Plays one step of a case through the player, its entries and its zones found by their names.
fn play_step(
    player: &mut Player<'_>,
    recorder: &mut Recorder<'_>,
    step: &Step,
    question: Option<&QuestionView>,
) -> Result<(), String> {
    let words = |error: PlayError| error.to_string();
    match step {
        Step::Open { panel, name } => {
            let panel = panel_of(*panel);
            let entry = player.entry(panel, name, None).map_err(words)?;
            play(player, recorder, Call::Open { panel, entry }).map(drop)
        }
        Step::Parent { panel } => play(player, recorder, Call::Parent { panel: panel_of(*panel) }).map(drop),
        Step::Cursor { panel, name } => {
            let panel = panel_of(*panel);
            let entry = player.entry(panel, name, None).map_err(words)?;
            play(player, recorder, Call::Cursor { panel, entry }).map(drop)
        }
        Step::View { panel, name } => {
            let panel = panel_of(*panel);
            let entry = player.entry(panel, name, None).map_err(words)?;
            play(player, recorder, Call::Cursor { panel, entry })?;
            play_command(player, recorder, panel, &KeyCommand::View)
        }
        Step::Select { panel, names } => {
            let panel = panel_of(*panel);
            for name in names {
                let entry = player.entry(panel, name, None).map_err(words)?;
                play(player, recorder, Call::Toggle { panel, entry })?;
            }
            Ok(())
        }
        Step::Activate { panel } => play(player, recorder, Call::Activate { panel: panel_of(*panel) }).map(drop),
        Step::Run { panel, action } => {
            let action = ActionId::parse(action).map_err(|error| format!("`{action}` is not an action: {error}"))?;
            play_command(player, recorder, panel_of(*panel), &KeyCommand::RunAction { action })
        }
        Step::Key { panel, key, modifiers } => press(player, recorder, *panel, key, modifiers),
        Step::Setting { key, value } => {
            let update = SettingUpdate { key: key.clone(), value: value.clone() };
            let accepted = play(player, recorder, Call::Setting(update))?;
            if key != FOLDERS_FIRST_SETTING {
                return Ok(());
            }
            recorder.order_lines_if(player.engine(), accepted, &[PanelId::Left, PanelId::Right])
        }
        Step::Bind { chord, command } => {
            let command = command_named(command)?;
            let edit = KeymapEdit::Bind { context: KeyContext::Panels, chord: chord.clone(), command };
            if play(player, recorder, Call::Keymap(edit))? {
                recorder.warn_about(player.engine(), chord)?;
            }
            Ok(())
        }
        Step::Unbind { chord } => {
            let edit = KeymapEdit::Unbind { context: KeyContext::Panels, chord: chord.clone() };
            play(player, recorder, Call::Keymap(edit)).map(drop)
        }
        Step::ResetKeys {} => play(player, recorder, Call::Keymap(KeymapEdit::Reset)).map(drop),
        Step::Filter { panel, text } => {
            play(player, recorder, Call::Filter { panel: panel_of(*panel), text }).map(drop)
        }
        Step::QuickSearch { panel, text } => quick_search(player, recorder, *panel, text),
        Step::Pick { label, other } => {
            let call = player.pick_call(label, *other).map_err(words)?;
            play(player, recorder, call).map(drop)
        }
        Step::SelectByMask { panel } => {
            play_command(player, recorder, panel_of(*panel), &KeyCommand::SelectByMask { mode: MaskMode::Add })
        }
        Step::UnselectByMask { panel } => {
            play_command(player, recorder, panel_of(*panel), &KeyCommand::SelectByMask { mode: MaskMode::Remove })
        }
        Step::SaveCommand { name, program, args, folder, output, group } => {
            let words = CommandWords { name, program, args, folder, output, group: group.as_deref() };
            let command = recorder.draft(player.engine(), &words)?;
            play(player, recorder, Call::UserCommands(UserCommandsEdit::SaveCommand { command })).map(drop)
        }
        Step::RunCommand { panel, name } => {
            let known = player.engine().user_commands().map_err(|error| error.to_string())?.commands;
            let id = known.iter().find(|command| command.name == *name).map(|command| command.id);
            let command = id.ok_or_else(|| format!("no command is named `{name}`"))?;
            play(player, recorder, Call::RunUserCommand { panel: panel_of(*panel), command }).map(drop)
        }
        Step::Command { panel, command } => menu_command(player, recorder, *panel, command),
        Step::Answer { answer, for_all, values } => {
            let question = question.ok_or("no question is shown")?;
            let answer = key(answer)?;
            let values = typed(&given(values), question).map_err(words)?;
            let call = Call::Answer { by: Answerer::User, question: question.id, answer, for_all: *for_all, values };
            play(player, recorder, call).map(drop)
        }
        Step::OpenZone { panel, zone } => {
            let zone = player.zone(zone).map_err(words)?;
            play(player, recorder, Call::OpenZone { panel: panel_of(*panel), zone }).map(drop)
        }
        Step::Unplug { .. }
        | Step::Plug { .. }
        | Step::Unlock { .. }
        | Step::AllowAccess { .. }
        | Step::UnplugDisk { .. }
        | Step::PlugDisk { .. } => recorder.cable(player, step),
        Step::ZoneAct { zone, act, .. } => recorder.zone_act(player, zone, *act),
    }
}

/// Makes `side`'s panel the active one.
fn make_active(player: &mut Player<'_>, recorder: &mut Recorder<'_>, side: Side) -> Result<(), String> {
    let panel = panel_of(side);
    let snapshot = player.engine().snapshot().map_err(|error| error.to_string())?;
    if snapshot.active != panel {
        play(player, recorder, Call::Activate { panel })?;
    }
    Ok(())
}

/// Types `text` in the quick search of `side`'s panel, made active first: the engine moves the cursor, the barrier
/// brings the panel's event, then the line `quick-search found=<true|false>`.
fn quick_search(player: &mut Player<'_>, recorder: &mut Recorder<'_>, side: Side, text: &str) -> Result<(), String> {
    make_active(player, recorder, side)?;
    let found = player.engine().quick_search(panel_of(side), text.to_owned()).map_err(|error| error.to_string())?;
    player.barrier(recorder).map_err(|error| error.to_string())?;
    recorder.lines.push(format!("    quick-search found={found}"));
    Ok(())
}

/// Presses a chord on `side`'s panel, made active first: finds its binding in the snapshot's keymap and calls what
/// the UI would; a chord nothing binds, and a command that is the UI's own, call nothing.
fn press(
    player: &mut Player<'_>,
    recorder: &mut Recorder<'_>,
    side: Side,
    key: &str,
    modifiers: &[Modifier],
) -> Result<(), String> {
    let chord = KeyChord::new(key, modifiers).map_err(|error| format!("`{key}` is not a key: {error}"))?;
    make_active(player, recorder, side)?;
    let snapshot = player.engine().snapshot().map_err(|error| error.to_string())?;
    let Some(binding) = snapshot.keymap.iter().find(|binding| binding.chord == chord) else { return Ok(()) };
    if !plays(&binding.command) {
        return Ok(());
    }
    play_command(player, recorder, panel_of(side), &binding.command)
}

/// Plays a core command as the menu would on `side`'s panel, made active first: `command_named` gives its
/// `KeyCommand`; a command with no core call calls nothing.
fn menu_command(player: &mut Player<'_>, recorder: &mut Recorder<'_>, side: Side, command: &str) -> Result<(), String> {
    if command.contains('.') {
        return Err(format!("`{command}` is an action: use a `run` step"));
    }
    let command = command_named(command)?;
    make_active(player, recorder, side)?;
    if !plays(&command) {
        return Ok(());
    }
    play_command(player, recorder, panel_of(side), &command)
}

/// Plays `command` on `panel`; then a sort's order lines, and a sizing's or a count's when the panel is sorted.
fn play_command(
    player: &mut Player<'_>,
    recorder: &mut Recorder<'_>,
    panel: PanelId,
    command: &KeyCommand,
) -> Result<(), String> {
    let accepted = play(player, recorder, Call::Command { panel, command })?;
    recorder.look_ends(player, command)?;
    recorder.after_command(player.engine(), panel, command, accepted)
}

/// The panel of a step: its own, or the active one for a step about no panel.
fn panel_for(engine: &Engine, side: Option<Side>) -> Result<PanelId, String> {
    match side {
        Some(side) => Ok(panel_of(side)),
        None => Ok(engine.snapshot().map_err(|error| error.to_string())?.active),
    }
}

/// The folder `panel` shows now, by its segments below the zone's root.
fn folder_of(engine: &Engine, panel: PanelId) -> Result<Vec<String>, String> {
    let snapshot = engine.snapshot().map_err(|error| error.to_string())?;
    Ok(view_of(&snapshot, panel).folder.segments.clone())
}

impl Recorder<'_> {
    /// Waits for the look of a history or recent list `command` showed: a worker marks the folders that are gone, so
    /// their mark would else come in this step or in a later one. A folder off the startup disk is not looked at here.
    fn look_ends(&mut self, player: &mut Player<'_>, command: &KeyCommand) -> Result<(), String> {
        if !matches!(command, KeyCommand::ShowPicker { list: PickerKind::History | PickerKind::Recent, .. }) {
            return Ok(());
        }
        while self.shows_a_gone_folder_as_here() {
            player.next(self).map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// Whether the list the step's last `PickerChanged` shows has a folder of the home that is gone and not marked.
    fn shows_a_gone_folder_as_here(&self) -> bool {
        let shown = self.step_events.iter().rev().find_map(|event| match event {
            Event::PickerChanged { picker } => Some(picker.as_ref()),
            _ => None,
        });
        shown.flatten().is_some_and(|picker| {
            picker.items.iter().filter(|item| item.state == PlaceState::Here).any(|item| {
                let below_home = item.detail.as_deref().and_then(|detail| detail.strip_prefix("~/"));
                below_home.is_some_and(|below| {
                    fs::symlink_metadata(self.root.join("home").join(below))
                        .is_err_and(|error| error.kind() == ErrorKind::NotFound)
                })
            })
        })
    }

    /// What follows a played `command` on `panel`: a sort's order lines, and a sizing's or a count's when the panel is
    /// sorted.
    fn after_command(
        &mut self,
        engine: &Engine,
        panel: PanelId,
        command: &KeyCommand,
        accepted: bool,
    ) -> Result<(), String> {
        match command {
            KeyCommand::SortBy { .. } => self.order_lines_if(engine, accepted, &[panel]),
            KeyCommand::ToggleFoldersFirst => self.order_lines_if(engine, accepted, &[PanelId::Left, PanelId::Right]),
            KeyCommand::SizeFolders { .. } | KeyCommand::CountEntries => self.order_line_if_sorted(engine, panel),
            _ => Ok(()),
        }
    }

    /// `order_lines`, when the command that was played was accepted.
    fn order_lines_if(&mut self, engine: &Engine, accepted: bool, panels: &[PanelId]) -> Result<(), String> {
        if accepted { self.order_lines(engine, panels) } else { Ok(()) }
    }

    /// A line `order <panel> <name>, <name> ..` for each of `panels`: the names of its rows, in the order shown.
    fn order_lines(&mut self, engine: &Engine, panels: &[PanelId]) -> Result<(), String> {
        let snapshot = engine.snapshot().map_err(|error| error.to_string())?;
        for panel in panels {
            let view = view_of(&snapshot, *panel);
            let names: Vec<&str> = view.rows.entries.iter().map(|entry| entry.name.as_str()).collect();
            self.lines.push(format!("    order {} {}", panel_word(*panel), names.join(", ")));
        }
        Ok(())
    }

    /// The order line of `panel` when its sort is not the default, so no other feature's golden holds one.
    fn order_line_if_sorted(&mut self, engine: &Engine, panel: PanelId) -> Result<(), String> {
        let snapshot = engine.snapshot().map_err(|error| error.to_string())?;
        if view_of(&snapshot, panel).sort == Sort::default() {
            return Ok(());
        }
        self.order_lines(engine, &[panel])
    }

    /// A line `warning <the English of the warning>` when the key editor shows one on `chord`.
    fn warn_about(&mut self, engine: &Engine, chord: &KeyChord) -> Result<(), String> {
        let editor = engine.key_editor().map_err(|error| error.to_string())?;
        let english = engine.dictionary("en").map_err(|error| error.to_string())?;
        let warnings = editor.rows.iter().flat_map(|row| &row.chords).filter(|view| view.chord == *chord);
        for warning in warnings.filter_map(|view| view.warning.as_ref()) {
            self.lines.push(format!("    warning {}", english_of(warning, &english)));
        }
        Ok(())
    }

    /// Keeps the rows of a `Ready` view of a folder not seen before, the parent row included.
    fn keep_folder(&mut self, view: &PanelView) {
        if view.listing == ListingState::Ready {
            let folder = view.folder.segments.join("/");
            self.folders
                .entry(self.seen.name(view.zone).map_or(folder.clone(), |zone| format!("{zone}:{folder}")))
                .or_insert_with(|| view.rows.entries.iter().map(UiEntry::from).collect());
        }
    }

    /// The command a `save-command` step writes; a second save of a name changes that command.
    fn draft(&self, engine: &Engine, words: &CommandWords<'_>) -> Result<UserCommandDraft, String> {
        let known = engine.user_commands().map_err(|error| error.to_string())?.commands;
        let folder = match words.folder {
            "active-folder" => FolderArg::ActiveFolder,
            "other-folder" => FolderArg::OtherFolder,
            path => FolderArg::Fixed { path: self.in_sandbox(path) },
        };
        Ok(UserCommandDraft {
            id: known.iter().find(|command| command.name == words.name).map(|command| command.id),
            name: words.name.to_owned(),
            program: self.in_sandbox(words.program),
            args: words.args.iter().map(|arg| arg_of(arg)).collect(),
            folder,
            output: if words.output == "shown" { Output::Shown } else { Output::Hidden },
            group: words.group.map(str::to_owned),
        })
    }

    /// The path of a case file's text: `{sandbox}/` at its start stands for the sandbox's root.
    fn in_sandbox(&self, text: &str) -> PathBuf {
        text.strip_prefix("{sandbox}/").map_or_else(|| PathBuf::from(text), |rest| self.root.join(rest))
    }
}

/// The words of a `save-command` step.
struct CommandWords<'a> {
    name: &'a str,
    program: &'a str,
    args: &'a [String],
    folder: &'a str,
    output: &'a str,
    group: Option<&'a str>,
}

/// An argument of a `save-command` step: a placeholder written in braces, else a literal.
fn arg_of(text: &str) -> Arg {
    let placeholder = match text {
        "{cursor-path}" => Placeholder::CursorPath,
        "{cursor-name}" => Placeholder::CursorName,
        "{selected-paths}" => Placeholder::SelectedPaths,
        "{selected-list-file}" => Placeholder::SelectedListFile,
        "{active-folder}" => Placeholder::ActiveFolder,
        "{other-folder}" => Placeholder::OtherFolder,
        "{other-cursor-path}" => Placeholder::OtherCursorPath,
        other => match other.strip_prefix("{asked:").and_then(|rest| rest.strip_suffix('}')) {
            Some(prompt) => Placeholder::Asked { prompt: prompt.to_owned() },
            None => return Arg::Literal { text: text.to_owned() },
        },
    };
    Arg::Placeholder { placeholder }
}

/// The command a `bind` step names: a core command's id, or an action's id (one with a dot).
fn command_named(name: &str) -> Result<KeyCommand, String> {
    if name.contains('.') {
        let action = ActionId::parse(name).map_err(|error| format!("`{name}` is not an action: {error}"))?;
        return Ok(KeyCommand::RunAction { action });
    }
    core_commands()
        .into_iter()
        .find(|core| core.id == name)
        .map(|core| core.command)
        .ok_or_else(|| format!("`{name}` is not a core command"))
}

/// A text in English: its template with each `{name}` replaced by its text argument.
fn english_of(text: &Text, english: &Dictionary) -> String {
    let mut words = english.get(text.key().as_str()).unwrap_or(text.key().as_str()).to_owned();
    for (name, arg) in text.args() {
        if let TextArg::Text(value) = arg {
            words = words.replace(&format!("{{{name}}}"), value);
        }
    }
    words
}

/// A refused command: `refused <code>`, then ` <field>=<text>` for each problem under a field.
pub(crate) fn refusal_line(refusal: &Refusal, root: &Path) -> String {
    let mut words = vec![format!("refused {}", refusal.code)];
    words.extend(
        refusal.fields.iter().map(|problem| format!("{}={}", problem.field.as_str(), text_line(&problem.text, root))),
    );
    words.join(" ")
}

fn panel_word(panel: PanelId) -> &'static str {
    match panel {
        PanelId::Left => "left",
        PanelId::Right => "right",
    }
}
