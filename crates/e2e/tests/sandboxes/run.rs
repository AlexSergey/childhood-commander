//! The runner of the case files: each case in a fresh temporary folder, the app composed in sandbox mode, the steps
//! played through the engine's commands, the tree and the expectations checked, one report per feature.

use std::collections::BTreeMap;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use commander_app::{Host, Mode, Paths, compose};
use commander_core::{
    ActionId, ActionView, AnswerKey, ByteSize, CommandError, CursorMove, EntryId, EntryKind, EntryView, Event,
    KeyBinding, ListingState, PanelId, PanelView, QuestionView, Refusal, Timestamp,
};
use commander_engine::Engine;
use commander_operations::SandboxRoot;
use commander_sandbox::{Case, CaseFile, CaseKind, Expected, Side, Step, generate};
use commander_store::DataFolder;
use commander_testing::{FakeClock, FixtureTree, Node, TreeSnapshot};
use serde::Serialize;

use crate::answer::{answer_words, key, masked, secrets, typed};
use crate::lines::{Names, event_line, remember, text_line};
use crate::probe::Probe;
use crate::support::{GUARD, settle};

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
    let _restore = Restore(vec![locked.clone()]);
    fs::read_dir(&locked).is_ok()
}

/// What a feature's run gives: the text report and the JSON of what the core answered, for the UI's tests.
pub(crate) struct FeatureRun {
    pub(crate) report: String,
    pub(crate) answers: String,
}

/// The JSON of a feature: `fixtures/sandboxes/golden/<feature>.json`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiCases {
    feature: String,
    now: u64,
    cases: Vec<UiCase>,
}

/// What the core answered to one case.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiCase {
    name: String,
    kind: CaseKind,
    actions: Vec<ActionView>,
    keymap: Vec<KeyBinding>,
    folders: BTreeMap<String, Vec<UiEntry>>,
    steps: Vec<UiStep>,
}

/// A row as the core lists it, without its id (listing-scoped) and its selection.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiEntry {
    name: String,
    kind: EntryKind,
    size: Option<ByteSize>,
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
            modified: entry.modified,
            hidden: entry.hidden,
            extension: entry.extension.clone(),
        }
    }
}

/// A step, the folder its panel showed after it, the events it brought but `panel-changed`, and its refusal.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UiStep {
    #[serde(flatten)]
    step: Step,
    folder: String,
    events: Vec<Event>,
    refusal: Option<Refusal>,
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
    let ui = UiCases { feature: feature.to_owned(), now: NOW, cases };
    let answers = serde_json::to_string_pretty(&ui).map_err(|error| format!("{feature}: {error}"))? + "\n";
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

/// Gives each folder the mode `RESTORED_MODE` back when dropped (a mode change, never a removal), so the temporary
/// folder can always be removed.
struct Restore(Vec<PathBuf>);

impl Drop for Restore {
    fn drop(&mut self) {
        for folder in &self.0 {
            let _ = fs::set_permissions(folder, Permissions::from_mode(RESTORED_MODE));
        }
    }
}

/// One case in a fresh temporary folder: its lines after the case's own and what the core answered, or why it failed.
pub(crate) fn run_case(case_file: &CaseFile, case: &Case) -> Result<(Vec<String>, UiCase), String> {
    let tree = FixtureTree::build(&[Node::Folder("sandbox"), Node::File("outside/canary.txt", 6)])
        .map_err(|error| error.to_string())?;
    let folder = tree.root().join("sandbox");
    let _restore = Restore(
        case_file
            .cases
            .iter()
            .flat_map(|case| &case.dirs)
            .filter(|dir| dir.mode.is_some())
            .map(|dir| folder.join(&dir.path))
            .collect(),
    );
    generate(case_file, &folder, Timestamp::from_secs(NOW)).map_err(|error| error.to_string())?;

    let root = SandboxRoot::open(&folder).map_err(|error| error.to_string())?;
    let sandbox = root.path().to_path_buf();
    let no_volumes = tree.root().join("no-volumes");
    let paths = Paths {
        data_folder: DataFolder::open(root.data_folder()).map_err(|error| error.to_string())?,
        home: root.home(),
        volumes: no_volumes.clone(),
        startup_root: sandbox.clone(),
    };
    let host = Host { probe: Arc::new(Probe::new(no_volumes)), clock: Arc::new(FakeClock::at(NOW)) };
    let composition = compose(paths, host, Mode::Sandbox { root }).map_err(|error| error.to_string())?;
    let engine = &composition.engine;
    let events = engine.subscribe();
    let snapshot = settle(engine, &events);
    let mut player = Player {
        engine,
        events: &events,
        names: Names::new(),
        root: &sandbox,
        lines: Vec::new(),
        folders: BTreeMap::new(),
        step_events: Vec::new(),
        refusal: None,
    };
    remember(&mut player.names, &snapshot.left);
    remember(&mut player.names, &snapshot.right);
    player.keep_folder(&snapshot.left);
    player.keep_folder(&snapshot.right);

    let outside = tree.root().join("outside");
    let before = TreeSnapshot::take(&sandbox).map_err(|error| error.to_string())?;
    let canary = TreeSnapshot::take(&outside).map_err(|error| error.to_string())?;

    let mut ui_steps = Vec::new();
    let mut kept_secret = Vec::new();
    for (index, step) in case.steps.iter().enumerate() {
        let number = index + 1;
        let question = player.shown_question()?;
        player.lines.push(format!("  step {number} {}", step_words(step, question.as_ref())));
        player.step_events.clear();
        player.refusal = None;
        player.play(step, question.as_ref()).map_err(|failure| format!("step {number}: {failure}"))?;
        kept_secret.extend(secrets(step, question.as_ref()));
        let folder = player.folder(player.panel_for(step_side(step))?)?.join("/");
        let (events, refusal) = (std::mem::take(&mut player.step_events), player.refusal.take());
        ui_steps.push(UiStep { step: masked(step, question.as_ref()), folder, events, refusal });
    }
    let serialized = serde_json::to_string(&ui_steps).map_err(|error| error.to_string())?;
    if [tree.root(), sandbox.as_path()].iter().any(|path| serialized.contains(&*path.to_string_lossy())) {
        return Err("a golden would hold a path of this machine".to_owned());
    }
    let report = player.lines.join("\n");
    if kept_secret.iter().any(|secret| serialized.contains(secret) || report.contains(secret)) {
        return Err("a golden would hold a secret".to_owned());
    }
    let ui_case = UiCase {
        name: case.name.clone(),
        kind: case.kind,
        actions: snapshot.actions,
        keymap: snapshot.keymap,
        folders: std::mem::take(&mut player.folders),
        steps: ui_steps,
    };

    let mut lines = player.lines;
    let after = TreeSnapshot::take(&sandbox).map_err(|error| error.to_string())?;
    let judged = judge(case.kind, &before.diff(&after))?;
    lines.push(format!("  {judged}"));
    for expected in &case.expect.after {
        lines.push(format!("  after {}: ok", check_expected(&sandbox, expected)?));
    }
    let changed = canary.diff(&TreeSnapshot::take(&outside).map_err(|error| error.to_string())?);
    if !changed.is_empty() {
        return Err(format!("nothing outside the sandbox may change:\n{}", indented(&changed)));
    }
    Ok((lines, ui_case))
}

/// A step as its report line writes it: `open left photos`, `select left a, b`, `run left demo.peek`.
fn step_words(step: &Step, question: Option<&QuestionView>) -> String {
    match step {
        Step::Open { panel, name } => format!("open {} {name}", side_word(*panel)),
        Step::Parent { panel } => format!("parent {}", side_word(*panel)),
        Step::Cursor { panel, name } => format!("cursor {} {name}", side_word(*panel)),
        Step::Select { panel, names } => format!("select {} {}", side_word(*panel), names.join(", ")),
        Step::Activate { panel } => format!("activate {}", side_word(*panel)),
        Step::Run { panel, action } => format!("run {} {action}", side_word(*panel)),
        Step::Answer { answer, for_all, values } => answer_words(answer, *for_all, values, question),
    }
}

/// The panel a step is about; an answer is about the question, not a panel.
fn step_side(step: &Step) -> Option<Side> {
    match step {
        Step::Open { panel, .. }
        | Step::Parent { panel }
        | Step::Cursor { panel, .. }
        | Step::Select { panel, .. }
        | Step::Activate { panel }
        | Step::Run { panel, .. } => Some(*panel),
        Step::Answer { .. } => None,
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
    /// A module's view, an action's failure, an operation's end or a question.
    ActionDone,
    /// A question's end: its `QuestionClosed` when cancelled; else what follows it, a next question, a module's
    /// view, an action's failure or an operation's end.
    Answered { cancel: bool },
    /// The panel's own `active-panel-changed`.
    Activated { panel: PanelId },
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
        }
    }
}

/// Plays the steps of one case on the engine and writes the events they bring, one line each.
struct Player<'a> {
    engine: &'a Engine,
    events: &'a Receiver<Event>,
    names: Names,
    root: &'a Path,
    lines: Vec<String>,
    /// The rows of each folder a panel showed, by its segments joined with `/`.
    folders: BTreeMap<String, Vec<UiEntry>>,
    /// The events of the step being played, but `panel-changed`.
    step_events: Vec<Event>,
    /// The refusal of the step's last refused command.
    refusal: Option<Refusal>,
}

impl Player<'_> {
    fn play(&mut self, step: &Step, question: Option<&QuestionView>) -> Result<(), String> {
        match step {
            Step::Open { panel, name } => {
                let panel = panel_of(*panel);
                let (entry, from) = (self.entry(panel, name)?, self.folder(panel)?);
                let result = self.engine.open_entry(panel, entry);
                self.finish(result, &End::Listed { panel, from })
            }
            Step::Parent { panel } => {
                let panel = panel_of(*panel);
                let from = self.folder(panel)?;
                let end = if from.is_empty() { End::Nothing } else { End::Listed { panel, from } };
                let result = self.engine.open_parent(panel);
                self.finish(result, &end)
            }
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
                    let result = self.engine.toggle_select(panel, entry);
                    self.finish(result, &End::Nothing)?;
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
                let result = self.engine.run_action(&id, panel_of(*panel));
                self.finish(result, &End::ActionDone)
            }
            Step::Answer { answer, for_all, values } => {
                let question = question.ok_or("no question is shown")?;
                let answer = key(answer)?;
                let values = typed(values, question)?;
                let result = self.engine.answer_question(question.id, answer, *for_all, values);
                self.finish(result, &End::Answered { cancel: answer == AnswerKey::Cancel })
            }
        }
    }

    /// Keeps the rows of a `Ready` view of a folder not seen before, the parent row included.
    fn keep_folder(&mut self, view: &PanelView) {
        if view.listing == ListingState::Ready {
            self.folders
                .entry(view.folder.segments.join("/"))
                .or_insert_with(|| view.rows.entries.iter().map(UiEntry::from).collect());
        }
    }

    /// The id of `name` in `panel`'s current rows.
    fn entry(&self, panel: PanelId, name: &str) -> Result<EntryId, String> {
        let snapshot = self.engine.snapshot().map_err(|error| error.to_string())?;
        let view = match panel {
            PanelId::Left => snapshot.left,
            PanelId::Right => snapshot.right,
        };
        view.rows
            .entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.id)
            .ok_or_else(|| format!("`{name}` is not in the {} panel's rows", panel_word(panel)))
    }

    /// The question shown now, if any.
    fn shown_question(&self) -> Result<Option<QuestionView>, String> {
        Ok(self.engine.snapshot().map_err(|error| error.to_string())?.question)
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
        let view = match panel {
            PanelId::Left => snapshot.left,
            PanelId::Right => snapshot.right,
        };
        Ok(view.folder.segments)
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
            Ok(()) if !matches!(end, End::Nothing) => while !end.reached(&self.record()?) {},
            Ok(()) => {}
        }
        self.barrier()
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

    /// Receives one event within the guard and writes it.
    fn record(&mut self) -> Result<Event, String> {
        let event = self.events.recv_timeout(GUARD).map_err(|_| "the step did not end within the guard".to_owned())?;
        self.write(&event);
        Ok(event)
    }

    fn write(&mut self, event: &Event) {
        if let Event::PanelChanged { view, .. } = event {
            remember(&mut self.names, view);
            self.keep_folder(view);
        } else {
            self.step_events.push(event.clone());
        }
        self.lines.push(format!("    {}", event_line(event, &self.names, self.root)));
    }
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
