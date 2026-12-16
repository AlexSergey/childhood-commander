//! The runner of the case files: each case in a fresh temporary folder, the app composed in sandbox mode, the steps
//! played through the engine's commands, the tree and the expectations checked, one report per feature.

mod zones;

use std::collections::BTreeMap;
use std::fs::{self, File, Permissions};
use std::os::fd::AsFd;
use std::os::macos::fs::MetadataExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use commander_app::{Host, HostDisks, Mode, Paths, compose};
use commander_core::{
    ActionId, ActionView, AnswerKey, Arg, CaseRule, CommandError, CursorMove, DestinationLimits, Dictionary, EntryId,
    EntryKind, EntryView, Event, FOLDERS_FIRST_SETTING, FolderArg, FunctionKeys, KeyBinding, KeyChord, KeyCommand,
    KeyContext, KeymapEdit, ListingState, MaskMode, Modifier, OperationKind, OperationOutcome, Output, PANEL_COUNTING,
    PANEL_LIST_READING, PANEL_SAVE_UNLISTABLE, PanelId, PanelView, Phase, Placeholder, QuestionView, Refusal,
    SelectHow, SelectRequest, SettingUpdate, SizeScope, SizeView, Snapshot, Sort, SortKey, Text, TextArg, Timestamp,
    UserCommandDraft, UserCommandsEdit, VolumeFacts, Volumes, ZoneId, ZoneView, core_commands,
};
use commander_engine::Engine;
use commander_macos::{is_locked, set_flags};
use commander_operations::SandboxRoot;
use commander_sandbox::{Case, CaseFile, CaseKind, DiskAct, Expected, Side, Step, generate, setting_words};
use commander_store::DataFolder;
use commander_system::{LocalVolumes, SystemPrograms};
use commander_testing::{FakeClock, FakeVolumes, FixedKeyboard, FixtureTree, Node, TreeSnapshot};
use serde::Serialize;

use crate::lines::{Names, SANDBOX_PATH, remember, text_line};
use crate::phones::support::phone_rules;
use crate::sandboxes::answer::{answer_words, key, masked, secrets, typed};
use crate::sandboxes::disks::{self, CaseDisks};
use crate::sandboxes::phones::{CasePhones, holds_a_key};
use crate::support::{GUARD, NO_LIMIT, settle_with_space, view_of};
use zones::Seen;

/// The sandbox's "now", the generator's and the clock's.
pub(crate) const NOW: u64 = 1_700_000_000;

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

/// What a feature's run gives: the text report and the JSON of what the core answered, for the UI's tests.
pub(crate) struct FeatureRun {
    pub(crate) report: String,
    pub(crate) answers: String,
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
    /// The case's sandbox, written `SANDBOX_PATH` in the JSON.
    #[serde(skip)]
    sandbox: String,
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
    let case_file = CaseFile::read(&case_files_folder(), feature).map_err(|error| format!("{feature}: {error}"))?;
    let mut lines = vec![format!("feature {feature}")];
    let mut cases = Vec::new();
    for (index, case) in case_file.cases.iter().enumerate() {
        let number = index + 1;
        lines.push(format!("case {number} {}: {}", kind_word(case.kind), case.name));
        let (case_lines, ui_case) = run_case(&case_file, case)
            .map_err(|failure| format!("feature {feature}, case {number} `{}`: {failure}", case.name))?;
        lines.extend(case_lines);
        cases.push(ui_case);
    }
    let ui = UiCases::of(feature, cases)?;
    let pretty = serde_json::to_string_pretty(&ui).map_err(|error| format!("{feature}: {error}"))? + "\n";
    let answers = ui.cases.iter().fold(pretty, |json, case| json.replace(&case.sandbox, SANDBOX_PATH));
    Ok(FeatureRun { report: lines.join("\n") + "\n", answers })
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
struct Restore {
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
        usb: phones.usb(),
        phone_rules: phone_rules(),
    })
}

/// One case in a fresh temporary folder: its lines after the case's own and what the core answered, or why it failed.
/// Its tree and its phones are asked last, once the app and its threads are gone.
pub(crate) fn run_case(case_file: &CaseFile, case: &Case) -> Result<(Vec<String>, UiCase), String> {
    let mut phones = CasePhones::of(case);
    let run = run_with(case_file, case, &mut phones);
    if run.is_ok() {
        phones.assert_kept();
    } else {
        phones.forget_cues();
    }
    run
}

fn run_with(case_file: &CaseFile, case: &Case, phones: &mut CasePhones) -> Result<(Vec<String>, UiCase), String> {
    let tree = FixtureTree::build(&[Node::Folder("sandbox"), Node::File("outside/canary.txt", 6)])
        .map_err(|error| error.to_string())?;
    let folder = tree.root().join("sandbox");
    let _restore = Restore::of(case_file, &folder);
    generate(case_file, &folder, Timestamp::from_secs(NOW)).map_err(|error| error.to_string())?;

    let root = SandboxRoot::open(&folder).map_err(|error| error.to_string())?;
    let sandbox = root.path().to_path_buf();
    // A setting a case writes lands in the data folder: it is not a change of the tree.
    let data = root.data_folder().strip_prefix(&sandbox).map_err(|error| error.to_string())?.to_path_buf();
    let paths = Paths {
        data_folder: DataFolder::open(root.data_folder()).map_err(|error| error.to_string())?,
        home: root.home(),
    };
    let mut disks = CaseDisks::of(case, &sandbox);
    let host = host_of(case, &sandbox, &disks, phones)?;
    let composition = compose(paths, host, Mode::Sandbox { root }).map_err(|error| error.to_string())?;
    let engine = &composition.engine;
    let events = engine.subscribe();
    let snapshot = listed_with(engine, &events, phones, &disks)?;
    let mut player = Player::new(engine, &events, &sandbox, &snapshot, phones, &mut disks);
    remember(&mut player.names, &snapshot.left);
    remember(&mut player.names, &snapshot.right);
    player.keep_folder(&snapshot.left);
    player.keep_folder(&snapshot.right);

    let outside = tree.root().join("outside");
    let before = TreeSnapshot::take(&sandbox).map_err(|error| error.to_string())?.without(&data);
    let canary = TreeSnapshot::take(&outside).map_err(|error| error.to_string())?;

    let mut ui_steps = Vec::new();
    let mut kept_secret = Vec::new();
    for (index, step) in case.steps.iter().enumerate() {
        let number = index + 1;
        let shown = engine.snapshot().map_err(|error| error.to_string())?;
        let question = shown.question;
        player.lines.push(format!("  step {number} {}", step_words(step, question.as_ref(), &shown.keymap)));
        player.begin_step();
        player.play(step, question.as_ref()).map_err(|failure| format!("step {number}: {failure}"))?;
        kept_secret.extend(secrets(step, question.as_ref()));
        let events = player.end_step();
        player.lines.extend(player.phones.opened_line(step).map(|line| format!("    {line}")));
        let panel = player.panel_for(step_side(step))?;
        let (folder, folder_zone) = (player.folder(panel)?.join("/"), player.seen.zone_of(panel));
        let refusal = player.refusal.take();
        let listed = std::mem::take(&mut player.listed);
        let step = masked(step, question.as_ref());
        ui_steps.push(UiStep { step, folder_zone, folder, events, refusal, listed });
    }
    let serialized = serde_json::to_string(&ui_steps)
        .map_err(|error| error.to_string())?
        .replace(&*sandbox.to_string_lossy(), SANDBOX_PATH);
    let report = player.lines.join("\n");
    let holds =
        |path: &Path| serialized.contains(&*path.to_string_lossy()) || report.contains(&*path.to_string_lossy());
    if [tree.root(), sandbox.as_path()].iter().any(|path| holds(path)) {
        return Err("a golden would hold a path of this machine".to_owned());
    }
    if kept_secret.iter().any(|secret| serialized.contains(secret) || report.contains(secret)) {
        return Err("a golden would hold a secret".to_owned());
    }
    let ui_case = UiCase {
        name: case.name.clone(),
        kind: case.kind,
        actions: snapshot.actions,
        keymap: snapshot.keymap,
        zones: std::mem::take(&mut player.seen.at_start),
        folders: std::mem::take(&mut player.folders),
        steps: ui_steps,
        sandbox: sandbox.to_string_lossy().into_owned(),
    };

    let mut lines = player.lines;
    // What is left on the disk and on the phones is looked at once the app and its threads are gone.
    drop((events, composition));
    let answers = serde_json::to_string(&ui_case).map_err(|error| error.to_string())?;
    if let Some(leak) = leaked(&answers).or_else(|| leaked(&lines.join("\n"))) {
        return Err(leak.to_owned());
    }
    let after = TreeSnapshot::take(&sandbox).map_err(|error| error.to_string())?.without(&data);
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

/// Why `text` may not be a golden: it holds a serial number or a key of a phone, or the id or the key of a disk.
fn leaked(text: &str) -> Option<&'static str> {
    if holds_a_key(text) {
        Some("a golden would hold a serial number or a key of a phone")
    } else if disks::holds_a_key(text) {
        Some("a golden would hold the id or the key of a disk")
    } else {
        None
    }
}

/// Both panels listed and the zones of the case's phones and disks there, with their space, every event so far
/// received: no phone or disk comes in a step unless the step says so.
fn listed_with(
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
/// `command left compare-panels`, `open-zone right My phone — Internal`, `unplug My phone`, `zone-act left CARD eject`,
/// `unplug-disk CARD`.
fn step_words(step: &Step, question: Option<&QuestionView>, keymap: &[KeyBinding]) -> String {
    match step {
        Step::Open { panel, name } => format!("open {} {name}", side_word(*panel)),
        Step::Parent { panel } => format!("parent {}", side_word(*panel)),
        Step::Cursor { panel, name } => format!("cursor {} {name}", side_word(*panel)),
        Step::Select { panel, names } => format!("select {} {}", side_word(*panel), names.join(", ")),
        Step::Activate { panel } => format!("activate {}", side_word(*panel)),
        Step::Run { panel, action } => format!("run {} {action}", side_word(*panel)),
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
        Some(binding) if core_call(&binding.command).is_none() => words.push_str(" ui-only"),
        Some(_) => {}
    }
    words
}

/// What the runner calls on the core for a key's command, as the UI would.
#[derive(Clone, Copy)]
enum CoreCall<'a> {
    MoveCursor(&'a CursorMove),
    Open,
    OpenParent,
    SwitchPanel,
    ToggleSelect,
    Select(&'a SelectHow),
    SelectByMask(MaskMode),
    RunAction(&'a ActionId),
    SizeFolders(SizeScope),
    CancelSizing,
    CountEntries,
    ComparePanels,
    LoadSelection,
    SaveSelection,
    SortBy(SortKey),
    ToggleFoldersFirst,
}

/// The core call of a key's command; `None` for a command that is the UI's own, for which the runner calls nothing.
fn core_call(command: &KeyCommand) -> Option<CoreCall<'_>> {
    Some(match command {
        KeyCommand::MoveCursor { to } => CoreCall::MoveCursor(to),
        KeyCommand::Open => CoreCall::Open,
        KeyCommand::OpenParent => CoreCall::OpenParent,
        KeyCommand::SwitchPanel => CoreCall::SwitchPanel,
        KeyCommand::ToggleSelect => CoreCall::ToggleSelect,
        KeyCommand::Select { how } => CoreCall::Select(how),
        KeyCommand::SelectByMask { mode } => CoreCall::SelectByMask(*mode),
        KeyCommand::RunAction { action } => CoreCall::RunAction(action),
        KeyCommand::SizeFolders { which } => CoreCall::SizeFolders(*which),
        KeyCommand::CancelSizing => CoreCall::CancelSizing,
        KeyCommand::CountEntries => CoreCall::CountEntries,
        KeyCommand::ComparePanels => CoreCall::ComparePanels,
        KeyCommand::LoadSelection => CoreCall::LoadSelection,
        KeyCommand::SaveSelection => CoreCall::SaveSelection,
        KeyCommand::SortBy { key } => CoreCall::SortBy(*key),
        KeyCommand::ToggleFoldersFirst => CoreCall::ToggleFoldersFirst,
        _ => return None,
    })
}

/// The panel a step is about; an answer is about the question, not a panel, and a cable about a phone or a disk.
fn step_side(step: &Step) -> Option<Side> {
    match step {
        Step::Open { panel, .. }
        | Step::Parent { panel }
        | Step::Cursor { panel, .. }
        | Step::Select { panel, .. }
        | Step::Activate { panel }
        | Step::Run { panel, .. }
        | Step::Key { panel, .. }
        | Step::SelectByMask { panel }
        | Step::UnselectByMask { panel }
        | Step::RunCommand { panel, .. }
        | Step::Command { panel, .. }
        | Step::OpenZone { panel, .. }
        | Step::ZoneAct { panel, .. } => Some(*panel),
        Step::Setting { .. }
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

/// What a step waits for after its command was taken, before the barrier.
enum End {
    /// Nothing: the command published what it changes before it returned.
    Nothing,
    /// The panel's listing `Ready` on a folder other than `from`, or its `open-failed`.
    Listed { panel: PanelId, from: Vec<String> },
    /// The panel `Ready` in `zone`, or its `open-failed`. Two roots have the same segments, so `Listed` cannot tell them
    /// apart.
    Entered { panel: PanelId, zone: ZoneId },
    /// A module's view, an action's failure, an operation's end or a question.
    ActionDone,
    /// A question's end: its `QuestionClosed` when cancelled; else what follows it, a next question, a module's
    /// view, an action's failure or an operation's end.
    Answered { cancel: bool },
    /// The panel's own `active-panel-changed`.
    Activated { panel: PanelId },
    /// A user command's run: a question (the next step answers it) or, with none, both panels listed again.
    Program,
    /// An operation's end: its `operation-finished`, then a `Ready` `panel-changed` of each panel whose folder the
    /// operation touched (read from the snapshot taken when the operation started), when it changed anything.
    Operation,
    /// A sizing's or a count's end: a `Ready` `panel-changed` of `panel` whose rows hold no `counting` size and whose
    /// status is neither `core.panel.counting` nor `core.panel.list.reading`.
    Settled { panel: PanelId },
    /// A saved list's end: the operation's question (the list file exists), its `operation-finished`, or the
    /// `panel-changed` of `panel` that says the list cannot be written. The answer's own events are all sent before
    /// it returns: when none of them is an end and no operation was started, nothing more comes (the panel left the
    /// folder, nothing was left to save, or the operation ids ran out) and the step ends there.
    Saved { panel: PanelId },
    /// A sort's end: the next `panel-changed` of `panel`. The folders' setting sorts the left panel, then the right
    /// one, so it waits for the right.
    Sorted { panel: PanelId },
}

impl End {
    fn reached(&self, event: &Event) -> bool {
        match self {
            End::Nothing => true,
            End::Listed { panel, from } => match event {
                Event::PanelChanged { panel: changed, view } => {
                    changed == panel && view.listing == ListingState::Ready && &view.folder.segments != from
                }
                Event::OpenFailed { panel: failed, .. } => failed == panel,
                _ => false,
            },
            End::Entered { panel, zone } => match event {
                Event::PanelChanged { panel: changed, view } => {
                    changed == panel && view.listing == ListingState::Ready && view.zone == *zone
                }
                Event::OpenFailed { panel: failed, .. } => failed == panel,
                _ => false,
            },
            End::ActionDone => matches!(
                event,
                Event::ModuleShows { .. }
                    | Event::ActionFailed { .. }
                    | Event::OperationFinished { .. }
                    | Event::QuestionAsked { .. }
            ),
            End::Answered { cancel: true } => matches!(event, Event::QuestionClosed { .. }),
            End::Answered { cancel: false } => matches!(
                event,
                Event::QuestionAsked { .. }
                    | Event::ModuleShows { .. }
                    | Event::ActionFailed { .. }
                    | Event::OperationFinished { .. }
            ),
            End::Activated { panel } => {
                matches!(event, Event::ActivePanelChanged { panel: activated } if activated == panel)
            }
            End::Operation => matches!(event, Event::OperationFinished { .. }),
            End::Program => matches!(event, Event::QuestionAsked { .. }),
            End::Settled { panel } => match event {
                Event::PanelChanged { panel: changed, view } => changed == panel && settled(view),
                _ => false,
            },
            End::Saved { panel } => match event {
                Event::QuestionAsked { .. } | Event::OperationFinished { .. } => true,
                Event::PanelChanged { panel: changed, view } => {
                    changed == panel && view.status.key().as_str() == PANEL_SAVE_UNLISTABLE.as_str()
                }
                _ => false,
            },
            End::Sorted { panel } => matches!(event, Event::PanelChanged { panel: changed, .. } if changed == panel),
        }
    }
}

/// Whether a panel's view shows no sizing or counting under way and no list being read.
fn settled(view: &PanelView) -> bool {
    view.listing == ListingState::Ready
        && [PANEL_COUNTING, PANEL_LIST_READING].iter().all(|key| view.status.key().as_str() != key.as_str())
        && view.rows.entries.iter().all(|entry| entry.size != SizeView::Counting)
}

/// Plays the steps of one case on the engine and writes the events they bring, one line each.
struct Player<'a> {
    engine: &'a Engine,
    events: &'a Receiver<Event>,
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
    /// The panel of the last `run` step.
    acting: Option<PanelId>,
    /// The panels the running operation touches, from its `operation-started` on.
    running: Option<Vec<PanelId>>,
    /// The panels the operation that just finished touched, until they are listed again; none when it changed nothing
    /// (refused, or cancelled before it acted), as the engine lists nothing again then.
    ended: Option<Vec<PanelId>>,
    /// The running operation told its acting phase.
    acted: bool,
    /// The mask dialog or the compare form is shown: its answer ends when its command returns, and a refused answer
    /// keeps the dialog.
    own_question: bool,
    /// The panel whose save form is shown: its answer ends in the operation's question or end, or in the status
    /// line's refusal.
    saving: Option<PanelId>,
    /// A user command's run is asking or running: an answer to its question ends in the next question or the run's end.
    programming: bool,
    /// The panel whose sizing or count the step waits for, and whether its first unsettled `panel-changed` was
    /// written: the later unsettled ones are not (their number follows the machine's speed).
    settling: Option<(PanelId, bool)>,
}

impl<'a> Player<'a> {
    fn new(
        engine: &'a Engine,
        events: &'a Receiver<Event>,
        root: &'a Path,
        start: &Snapshot,
        phones: &'a mut CasePhones,
        disks: &'a mut CaseDisks,
    ) -> Self {
        let seen = Seen::of(start, !phones.is_empty() || !disks.is_empty());
        Self {
            engine,
            events,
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
            acting: None,
            running: None,
            ended: None,
            acted: false,
            own_question: false,
            saving: None,
            programming: false,
            settling: None,
        }
    }
}

impl Player<'_> {
    fn play(&mut self, step: &Step, question: Option<&QuestionView>) -> Result<(), String> {
        match step {
            Step::Open { panel, name } => {
                let panel = panel_of(*panel);
                let entry = self.entry(panel, name)?;
                self.open(panel, entry)
            }
            Step::Parent { panel } => self.open_parent(panel_of(*panel)),
            Step::Cursor { panel, name } => {
                let panel = panel_of(*panel);
                let entry = self.entry(panel, name)?;
                let result = self.engine.move_cursor(panel, CursorMove::To { entry });
                self.finish(result, &End::Nothing)
            }
            Step::Select { panel, names } => {
                let panel = panel_of(*panel);
                for name in names {
                    let entry = self.entry(panel, name)?;
                    self.toggle(panel, entry)?;
                }
                Ok(())
            }
            Step::Activate { panel } => {
                let panel = panel_of(*panel);
                let result = self.engine.activate_panel(panel);
                self.finish(result, &End::Activated { panel })
            }
            Step::Run { panel, action } => {
                let id = ActionId::parse(action).map_err(|error| format!("`{action}` is not an action: {error}"))?;
                self.run_action(panel_of(*panel), &id)
            }
            Step::Key { panel, key, modifiers } => self.press(*panel, key, modifiers),
            Step::Setting { key, value } => {
                let result = self.engine.update_setting(SettingUpdate { key: key.clone(), value: value.clone() });
                if key != FOLDERS_FIRST_SETTING {
                    return self.finish(result, &End::Nothing);
                }
                let accepted = result.is_ok();
                self.finish(result, &End::Sorted { panel: PanelId::Right })?;
                self.order_lines_if(accepted, &[PanelId::Left, PanelId::Right])
            }
            Step::Bind { chord, command } => {
                let command = command_named(command)?;
                let edit = KeymapEdit::Bind { context: KeyContext::Panels, chord: chord.clone(), command };
                let result = self.engine.edit_keymap(edit);
                let bound = result.is_ok();
                self.finish(result, &End::Nothing)?;
                if bound {
                    self.warn_about(chord)?;
                }
                Ok(())
            }
            Step::Unbind { chord } => {
                let edit = KeymapEdit::Unbind { context: KeyContext::Panels, chord: chord.clone() };
                let result = self.engine.edit_keymap(edit);
                self.finish(result, &End::Nothing)
            }
            Step::ResetKeys {} => {
                let result = self.engine.edit_keymap(KeymapEdit::Reset);
                self.finish(result, &End::Nothing)
            }
            Step::SelectByMask { panel } => self.ask_mask(*panel, MaskMode::Add),
            Step::UnselectByMask { panel } => self.ask_mask(*panel, MaskMode::Remove),
            Step::SaveCommand { name, program, args, folder, output, group } => {
                let draft = CommandWords { name, program, args, folder, output, group: group.as_deref() };
                self.save_command(&draft)
            }
            Step::RunCommand { panel, name } => self.run_command(panel_of(*panel), name),
            Step::Command { panel, command } => self.command(*panel, command),
            Step::Answer { answer, for_all, values } => {
                let question = question.ok_or("no question is shown")?;
                let answer = key(answer)?;
                let values = typed(values, question)?;
                let result = self.engine.answer_question(question.id, answer, *for_all, values);
                // A Cancel on an operation's question ends the operation too.
                let end = match &self.running {
                    _ if self.own_question => End::Nothing,
                    _ if self.saving.is_some() => match self.saving {
                        Some(panel) if answer != AnswerKey::Cancel => End::Saved { panel },
                        _ => End::Answered { cancel: answer == AnswerKey::Cancel },
                    },
                    Some(_) if answer == AnswerKey::Cancel => End::Operation,
                    _ if self.programming && answer != AnswerKey::Cancel => End::Program,
                    _ => End::Answered { cancel: answer == AnswerKey::Cancel },
                };
                // A refused answer keeps the dialog; an accepted one or a Cancel closes it.
                if result.is_ok() {
                    self.own_question = false;
                    self.saving = None;
                    self.programming &= answer != AnswerKey::Cancel;
                }
                self.finish(result, &end)
            }
            Step::OpenZone { panel, zone } => self.open_zone(panel_of(*panel), zone),
            Step::Unplug { .. }
            | Step::Plug { .. }
            | Step::Unlock { .. }
            | Step::AllowAccess { .. }
            | Step::UnplugDisk { .. }
            | Step::PlugDisk { .. } => self.cable(step),
            Step::ZoneAct { zone, act, .. } => self.zone_act(zone, *act),
        }
    }

    /// Lists the folder `entry` of `panel`.
    fn open(&mut self, panel: PanelId, entry: EntryId) -> Result<(), String> {
        let from = self.folder(panel)?;
        let result = self.engine.open_entry(panel, entry);
        self.finish(result, &End::Listed { panel, from })
    }

    fn open_parent(&mut self, panel: PanelId) -> Result<(), String> {
        let from = self.folder(panel)?;
        let end = if from.is_empty() { End::Nothing } else { End::Listed { panel, from } };
        let result = self.engine.open_parent(panel);
        self.finish(result, &end)
    }

    /// A click's toggle: the cursor does not move.
    fn toggle(&mut self, panel: PanelId, entry: EntryId) -> Result<(), String> {
        self.select(panel, SelectRequest::Toggle { entry })
    }

    fn select(&mut self, panel: PanelId, request: SelectRequest) -> Result<(), String> {
        let result = self.engine.select(panel, request);
        self.finish(result, &End::Nothing)
    }

    fn run_action(&mut self, panel: PanelId, action: &ActionId) -> Result<(), String> {
        self.acting = Some(panel);
        let result = self.engine.run_action(action, panel);
        self.finish(result, &End::ActionDone)
    }

    /// Makes `side`'s panel the active one.
    fn make_active(&mut self, side: Side) -> Result<(), String> {
        let panel = panel_of(side);
        let snapshot = self.engine.snapshot().map_err(|error| error.to_string())?;
        if snapshot.active != panel {
            let result = self.engine.activate_panel(panel);
            self.finish(result, &End::Activated { panel })?;
        }
        Ok(())
    }

    /// Presses a chord on `side`'s panel, made active first: finds its binding in the snapshot's keymap and calls
    /// what the UI would; a chord nothing binds, and a command that is the UI's own, call nothing.
    fn press(&mut self, side: Side, key: &str, modifiers: &[Modifier]) -> Result<(), String> {
        let chord = KeyChord::new(key, modifiers).map_err(|error| format!("`{key}` is not a key: {error}"))?;
        self.make_active(side)?;
        let snapshot = self.engine.snapshot().map_err(|error| error.to_string())?;
        let Some(binding) = snapshot.keymap.iter().find(|binding| binding.chord == chord) else { return Ok(()) };
        let Some(call) = core_call(&binding.command) else { return Ok(()) };
        self.call(side, call)
    }

    /// Plays a core command as the menu would on `side`'s panel, made active first: `command_named` gives its
    /// `KeyCommand`, `core_call` what to call; a command with no core call calls nothing.
    fn command(&mut self, side: Side, command: &str) -> Result<(), String> {
        if command.contains('.') {
            return Err(format!("`{command}` is an action: use a `run` step"));
        }
        let command = command_named(command)?;
        self.make_active(side)?;
        match core_call(&command) {
            Some(call) => self.call(side, call),
            None => Ok(()),
        }
    }

    /// Calls the core as the UI would for `call` on `side`'s panel.
    fn call(&mut self, side: Side, call: CoreCall<'_>) -> Result<(), String> {
        let panel = panel_of(side);
        match call {
            CoreCall::MoveCursor(to) => {
                let result = self.engine.move_cursor(panel, to.clone());
                self.finish(result, &End::Nothing)
            }
            CoreCall::Open => match self.cursor_entry(panel)? {
                Some(entry) => self.open(panel, entry),
                None => Ok(()),
            },
            CoreCall::OpenParent => self.open_parent(panel),
            CoreCall::SwitchPanel => {
                let other = panel.other();
                let result = self.engine.activate_panel(other);
                self.finish(result, &End::Activated { panel: other })
            }
            CoreCall::ToggleSelect => match self.cursor_entry(panel)? {
                Some(entry) => {
                    self.settled_by(panel, |engine| engine.select(panel, SelectRequest::ToggleByKey { entry }))
                }
                None => Ok(()),
            },
            CoreCall::Select(how) => self.select(panel, how.clone().into()),
            CoreCall::SelectByMask(mode) => self.ask_mask(side, mode),
            CoreCall::RunAction(action) => self.run_action(panel, action),
            CoreCall::SizeFolders(which) => {
                self.settled_by(panel, |engine| engine.size_folders(panel, which))?;
                self.order_line_if_sorted(panel)
            }
            CoreCall::CountEntries => {
                self.settled_by(panel, |engine| engine.count_entries(panel))?;
                self.order_line_if_sorted(panel)
            }
            CoreCall::SortBy(key) => {
                let result = self.engine.sort_by(panel, key);
                let accepted = result.is_ok();
                self.finish(result, &End::Sorted { panel })?;
                self.order_lines_if(accepted, &[panel])
            }
            CoreCall::ToggleFoldersFirst => {
                let result = self.engine.toggle_folders_first();
                let accepted = result.is_ok();
                self.finish(result, &End::Sorted { panel: PanelId::Right })?;
                self.order_lines_if(accepted, &[PanelId::Left, PanelId::Right])
            }
            CoreCall::CancelSizing => {
                let result = self.engine.cancel_sizing(panel);
                self.finish(result, &End::Nothing)
            }
            CoreCall::LoadSelection => match self.cursor_entry(panel)? {
                Some(entry) => self.settled_by(panel, |engine| engine.load_selection(panel, entry)),
                None => Ok(()),
            },
            CoreCall::SaveSelection => {
                self.acting = Some(panel);
                let result = self.engine.save_selection(panel);
                // With nothing to save no form is asked, and no answer is waited for.
                let asked = result.is_ok() && self.engine.snapshot().is_ok_and(|shown| shown.question.is_some());
                self.saving = asked.then_some(panel);
                self.finish(result, &End::Nothing)
            }
            CoreCall::ComparePanels => {
                let result = self.engine.compare_panels();
                self.own_question = result.is_ok();
                self.finish(result, &End::Nothing)
            }
        }
    }

    /// Calls the core and waits for `panel`'s sizing or count to settle; its unsettled `panel-changed` lines, but
    /// the first, are left out.
    fn settled_by(
        &mut self,
        panel: PanelId,
        call: impl FnOnce(&Engine) -> Result<(), CommandError>,
    ) -> Result<(), String> {
        self.settling = Some((panel, false));
        let result = call(self.engine);
        let finished = self.finish(result, &End::Settled { panel });
        self.settling = None;
        finished
    }

    /// `order_lines`, when the command that was played was accepted.
    fn order_lines_if(&mut self, accepted: bool, panels: &[PanelId]) -> Result<(), String> {
        if accepted { self.order_lines(panels) } else { Ok(()) }
    }

    /// A line `order <panel> <name>, <name> ..` for each of `panels`: the names of its rows, in the order shown.
    fn order_lines(&mut self, panels: &[PanelId]) -> Result<(), String> {
        let snapshot = self.engine.snapshot().map_err(|error| error.to_string())?;
        for panel in panels {
            let view = view_of(&snapshot, *panel);
            let names: Vec<&str> = view.rows.entries.iter().map(|entry| entry.name.as_str()).collect();
            self.lines.push(format!("    order {} {}", panel_word(*panel), names.join(", ")));
        }
        Ok(())
    }

    /// The order line of `panel` when its sort is not the default, so no other feature's golden holds one.
    fn order_line_if_sorted(&mut self, panel: PanelId) -> Result<(), String> {
        let snapshot = self.engine.snapshot().map_err(|error| error.to_string())?;
        let view = view_of(&snapshot, panel);
        if view.sort == Sort::default() {
            return Ok(());
        }
        self.order_lines(&[panel])
    }

    /// The entry under `panel`'s cursor, if any.
    fn cursor_entry(&self, panel: PanelId) -> Result<Option<EntryId>, String> {
        let snapshot = self.engine.snapshot().map_err(|error| error.to_string())?;
        let view = view_of(&snapshot, panel);
        Ok(view.cursor.map(|at| at.entry))
    }

    /// A line `warning <the English of the warning>` when the key editor shows one on `chord`.
    fn warn_about(&mut self, chord: &KeyChord) -> Result<(), String> {
        let editor = self.engine.key_editor().map_err(|error| error.to_string())?;
        let english = self.engine.dictionary("en").map_err(|error| error.to_string())?;
        let warnings = editor.rows.iter().flat_map(|row| &row.chords).filter(|view| view.chord == *chord);
        for warning in warnings.filter_map(|view| view.warning.as_ref()) {
            self.lines.push(format!("    warning {}", english_of(warning, &english)));
        }
        Ok(())
    }

    /// Asks for a mask; the command returns once the dialog is asked.
    fn ask_mask(&mut self, panel: Side, mode: MaskMode) -> Result<(), String> {
        let result = self.engine.select_by_mask(panel_of(panel), mode);
        self.own_question = result.is_ok();
        self.finish(result, &End::Nothing)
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

    /// The id of `name` in `panel`'s current rows.
    fn entry(&self, panel: PanelId, name: &str) -> Result<EntryId, String> {
        let snapshot = self.engine.snapshot().map_err(|error| error.to_string())?;
        let view = view_of(&snapshot, panel);
        view.rows
            .entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.id)
            .ok_or_else(|| format!("`{name}` is not in the {} panel's rows", panel_word(panel)))
    }

    /// The panel of a step: its own, or the active one for a step about no panel.
    fn panel_for(&self, side: Option<Side>) -> Result<PanelId, String> {
        match side {
            Some(side) => Ok(panel_of(side)),
            None => Ok(self.engine.snapshot().map_err(|error| error.to_string())?.active),
        }
    }

    /// The folder `panel` shows now, by its segments below the zone's root.
    fn folder(&self, panel: PanelId) -> Result<Vec<String>, String> {
        let snapshot = self.engine.snapshot().map_err(|error| error.to_string())?;
        let view = view_of(&snapshot, panel);
        Ok(view.folder.segments.clone())
    }

    /// A refused command is its line; otherwise the step's end is awaited. Then the barrier: every event before it
    /// is a line.
    fn finish(&mut self, result: Result<(), CommandError>, end: &End) -> Result<(), String> {
        match result {
            Err(error) => {
                let refusal = error.refusal();
                self.lines.push(format!("    {}", refusal_line(&refusal, self.root)));
                self.refusal = Some(refusal);
            }
            Ok(()) if matches!(end, End::Program) => self.program_ends()?,
            Ok(()) if matches!(end, End::Saved { .. }) => {
                self.saved_ends(end)?;
                if let Some(panels) = self.ended.take() {
                    self.listed_again(panels)?;
                }
            }
            Ok(()) if !matches!(end, End::Nothing) => {
                while !end.reached(&self.record()?) {}
                if self.phones.have_failed() {
                    return self.places_settle();
                }
                // A step whose operation ended waits for its panels to be listed again.
                if let Some(panels) = self.ended.take() {
                    self.listed_again(panels)?;
                }
            }
            Ok(()) => {}
        }
        self.barrier()
    }

    /// A saved list's end: the events the answer sent before it returned are written; the step is over when one of
    /// them is `end`, or when they started no operation (nothing more comes); else the end is awaited.
    fn saved_ends(&mut self, end: &End) -> Result<(), String> {
        let mut reached = false;
        // What comes after the end is waited for in its own turn: a panel listed again already would else be missed.
        while !reached && let Ok(event) = self.events.try_recv() {
            reached = self.write(&event) && end.reached(&event);
        }
        while !reached && self.running.is_some() {
            reached = end.reached(&self.record()?);
        }
        Ok(())
    }

    /// Saves the command a `save-command` step writes; a second save of a name changes that command.
    fn save_command(&mut self, words: &CommandWords<'_>) -> Result<(), String> {
        let known = self.engine.user_commands().map_err(|error| error.to_string())?.commands;
        let folder = match words.folder {
            "active-folder" => FolderArg::ActiveFolder,
            "other-folder" => FolderArg::OtherFolder,
            path => FolderArg::Fixed { path: self.in_sandbox(path) },
        };
        let draft = UserCommandDraft {
            id: known.iter().find(|command| command.name == words.name).map(|command| command.id),
            name: words.name.to_owned(),
            program: self.in_sandbox(words.program),
            args: words.args.iter().map(|arg| arg_of(arg)).collect(),
            folder,
            output: if words.output == "shown" { Output::Shown } else { Output::Hidden },
            group: words.group.map(str::to_owned),
        };
        let result = self.engine.edit_user_commands(UserCommandsEdit::SaveCommand { command: draft });
        self.finish(result, &End::Nothing)
    }

    /// Runs the saved command named `name`; its end is a question or both panels listed again.
    fn run_command(&mut self, panel: PanelId, name: &str) -> Result<(), String> {
        let known = self.engine.user_commands().map_err(|error| error.to_string())?.commands;
        let id = known.iter().find(|command| command.name == name).map(|command| command.id);
        let id = id.ok_or_else(|| format!("no command is named `{name}`"))?;
        let result = self.engine.run_user_command(id, panel);
        self.programming = result.is_ok();
        self.finish(result, &End::Program)
    }

    /// A user command's run ends in a question, or in both panels listed again; its `program-failed` and
    /// `module-shows` come before the listings and are written as they come.
    fn program_ends(&mut self) -> Result<(), String> {
        loop {
            let event = self.events.recv_timeout(GUARD).map_err(|_| "the run did not end within the guard")?;
            match event {
                Event::QuestionAsked { .. } => {
                    self.write(&event);
                    return Ok(());
                }
                Event::PanelChanged { .. } => {
                    self.programming = false;
                    return self.listed_again_from(vec![PanelId::Left, PanelId::Right], Some(event));
                }
                other => {
                    self.write(&other);
                }
            }
        }
    }

    /// The path of a case file's text: `{sandbox}/` at its start stands for the sandbox's root.
    fn in_sandbox(&self, text: &str) -> PathBuf {
        text.strip_prefix("{sandbox}/").map_or_else(|| PathBuf::from(text), |rest| self.root.join(rest))
    }

    fn listed_again(&mut self, panels: Vec<PanelId>) -> Result<(), String> {
        self.listed_again_from(panels, None)
    }

    /// Receives events (`first`, when one was received already, then the rest) until a `Ready` `panel-changed` of
    /// each of `panels` came, keeping its rows; they are written the left panel's first, since the two listings race.
    fn listed_again_from(&mut self, mut panels: Vec<PanelId>, mut first: Option<Event>) -> Result<(), String> {
        let mut received = Vec::new();
        while !panels.is_empty() {
            let event = match first.take() {
                Some(event) => event,
                None => self.events.recv_timeout(GUARD).map_err(|_| "the panels were not listed within the guard")?,
            };
            if let Event::PanelChanged { panel, view } = &event
                && view.listing == ListingState::Ready
                && panels.contains(panel)
            {
                panels.retain(|waiting| waiting != panel);
                self.listed.insert(*panel, self.listing_of(view));
            }
            received.push(event);
        }
        received.sort_by_key(|event| match event {
            Event::PanelChanged { panel: PanelId::Right, .. } => 1,
            _ => 0,
        });
        for event in &received {
            self.write(event);
        }
        Ok(())
    }

    /// The panels showing a folder an operation of `kind`, started by the last `run` step, touches: both for a copy
    /// or a move into the other panel's folder; else the acting panel and the other one when it shows the same
    /// folder. Both when unsure.
    fn touched_panels(&self, kind: OperationKind) -> Vec<PanelId> {
        let both = vec![PanelId::Left, PanelId::Right];
        let (Some(acting), Ok(snapshot)) = (self.acting, self.engine.snapshot()) else { return both };
        if matches!(kind, OperationKind::Copy | OperationKind::Move) {
            return both;
        }
        let folder = |panel: PanelId| {
            let view = view_of(&snapshot, panel);
            (view.zone, &view.folder)
        };
        both.into_iter().filter(|panel| *panel == acting || folder(*panel) == folder(acting)).collect()
    }

    /// Activates the active panel again and records every event up to that `active-panel-changed`, not recorded.
    fn barrier(&mut self) -> Result<(), String> {
        let active = self.engine.snapshot().map_err(|error| error.to_string())?.active;
        self.engine.activate_panel(active).map_err(|error| error.to_string())?;
        loop {
            let event = self.events.recv_timeout(GUARD).map_err(|_| "no barrier within the guard".to_owned())?;
            if matches!(event, Event::ActivePanelChanged { .. }) {
                return Ok(());
            }
            self.write(&event);
        }
    }

    /// Receives events within the guard until one says something, and writes it.
    fn record(&mut self) -> Result<Event, String> {
        loop {
            let event =
                self.events.recv_timeout(GUARD).map_err(|_| "the step did not end within the guard".to_owned())?;
            if self.write(&event) {
                return Ok(event);
            }
        }
    }

    /// Receives the next event within the guard and writes its line, if it has one: the caller looks at the snapshot
    /// again, as an event that says only how much is free changes what the zones tell.
    fn next(&mut self) -> Result<(), String> {
        let event = self.events.recv_timeout(GUARD).map_err(|_| "no event within the guard".to_owned())?;
        self.write(&event);
        Ok(())
    }

    /// Writes the line of `event`, if it has one; `false` for one that no step waits for.
    fn write(&mut self, event: &Event) -> bool {
        // The bar's availability follows the cursor and the selection, which the panels' events already show.
        if matches!(event, Event::MenuChanged { .. } | Event::ButtonsChanged { .. }) || self.seen.is_only_space(event) {
            return false;
        }
        match event {
            Event::OperationStarted { kind, .. } => {
                self.running = Some(self.touched_panels(*kind));
                self.acted = false;
            }
            Event::OperationProgress { progress, .. } if progress.phase == Phase::Acting => self.acted = true,
            Event::OperationFinished { outcome, .. } => {
                let unchanged = match outcome {
                    OperationOutcome::Refused { .. } => true,
                    OperationOutcome::Cancelled { .. } => !self.acted,
                    OperationOutcome::Done { .. } | OperationOutcome::Failed { .. } => false,
                };
                self.ended = self.running.take().filter(|_| !unchanged);
            }
            _ => {}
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
