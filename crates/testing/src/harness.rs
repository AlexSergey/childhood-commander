//! The module harness: runs a module's action on a fake folder and asserts the contract every module keeps.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use commander_core::{
    ActionDescriptor, ActionId, CancelToken, Dictionary, Entry, EntryId, EntryRef, FolderSource, Locale, Location,
    Module, ModuleContext, ModuleError, ModuleSettings, ModuleView, Operation, Outcome, PanelId, Question,
    SettingValue, SourceError, Target, Text, TextArg, TextProblem, ViewBody, ZoneId, check_listed, foreign_texts,
    is_inside, is_own_text, module_may_ask, shipped_locales, sort_for_panel,
};

use crate::{FakeClock, FakeFolderSource, ScriptedQuestions, ScriptedReply};

/// Why a run could not start; the harness is library code, so none of these panics.
#[derive(Debug, thiserror::Error)]
pub enum HarnessError {
    /// The cursor or a selected name is not an entry of the folder.
    #[error("`{name}` is not an entry of the folder")]
    NoSuchEntry {
        /// The name that was asked for.
        name: String,
    },
    /// The module has no action of that name.
    #[error("the module has no action `{action}`")]
    UnknownAction {
        /// The name that was asked for.
        action: String,
    },
    /// The action does not apply to the cursor and the selection given; the engine would refuse to start it.
    #[error("the action `{action}` does not apply here")]
    NotApplicable {
        /// The name that was asked for.
        action: String,
    },
    /// The source could not list the folder.
    #[error("the folder could not be listed: {0}")]
    Source(#[from] SourceError),
    /// The action's outcomes break the contract the engine enforces; use `run_unchecked` to look at them anyway.
    #[error("the module broke the contract: {0:?}")]
    Contract(Vec<ContractProblem>),
}

/// What a run produced.
#[derive(Debug)]
pub struct HarnessRun {
    /// The outcomes the action reported, in order.
    pub outcomes: Vec<Outcome>,
    /// How the action ended.
    pub result: Result<(), ModuleError>,
    /// Every question the action asked, in order.
    pub questions: Vec<Question>,
}

impl HarnessRun {
    /// A stable plain-text report of the outcomes (views with their texts' keys and arguments) and of how the
    /// action ended, for golden tests.
    pub fn report(&self) -> String {
        let mut report = String::new();
        for outcome in &self.outcomes {
            match outcome {
                Outcome::Show(view) => report_view(&mut report, view),
                Outcome::Request(operation) => push_line(&mut report, 0, &format!("request {operation:?}")),
                Outcome::Navigate { panel, to } => {
                    push_line(&mut report, 0, &format!("navigate {panel:?} {} {}", to.zone.get(), to.path.display()));
                }
            }
        }
        let end = match &self.result {
            Ok(()) => "result ok".to_owned(),
            Err(ModuleError::Cancelled) => "result cancelled".to_owned(),
            Err(ModuleError::Failed { reason }) => format!("result failed {}", show_text(reason)),
            Err(ModuleError::Source(error)) => format!("result source {}", error.code()),
        };
        push_line(&mut report, 0, &end);
        report
    }
}

/// A module on a fake folder source: the panel shows `folder`, the cursor and the selection are given by name.
pub struct ModuleHarness<'m> {
    module: &'m dyn Module,
    source: FakeFolderSource,
    folder: PathBuf,
    other_folder: Option<PathBuf>,
    cursor: Option<String>,
    selected: Vec<String>,
    settings: BTreeMap<String, SettingValue>,
    clock: FakeClock,
    cancelled: bool,
    listing_error: Option<SourceError>,
    replies: Vec<ScriptedReply>,
}

impl fmt::Debug for ModuleHarness<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModuleHarness").field("folder", &self.folder).finish_non_exhaustive()
    }
}

impl<'m> ModuleHarness<'m> {
    /// A harness whose panel shows `folder` of `source`; the settings start at the module's defaults, the clock at 0.
    pub fn new(module: &'m dyn Module, source: FakeFolderSource, folder: &Path) -> Self {
        let settings = module
            .descriptor()
            .settings()
            .iter()
            .map(|setting| (setting.key().as_str().to_owned(), setting.default().clone()))
            .collect();
        Self {
            module,
            source,
            folder: folder.to_path_buf(),
            other_folder: None,
            cursor: None,
            selected: Vec::new(),
            settings,
            clock: FakeClock::at(0),
            cancelled: false,
            listing_error: None,
            replies: Vec::new(),
        }
    }

    /// The other panel shows `path` (zone 1); the harness's own folder until set.
    #[must_use]
    pub fn other_folder(mut self, path: &Path) -> Self {
        self.other_folder = Some(path.to_path_buf());
        self
    }

    /// Puts the cursor on the entry named `name`.
    #[must_use]
    pub fn cursor(mut self, name: &str) -> Self {
        self.cursor = Some(name.to_owned());
        self
    }

    /// Selects the entries with these names.
    #[must_use]
    pub fn select(mut self, names: &[&str]) -> Self {
        self.selected = names.iter().map(|name| (*name).to_owned()).collect();
        self
    }

    /// Sets a setting over the descriptors' defaults.
    #[must_use]
    pub fn setting(mut self, key: &str, value: SettingValue) -> Self {
        self.settings.insert(key.to_owned(), value);
        self
    }

    /// Cancels the action's token before the action runs.
    #[must_use]
    pub fn cancelled(mut self) -> Self {
        self.cancelled = true;
        self
    }

    /// Makes every listing the action asks of the source fail with `error`; the panel's own listing still works.
    #[must_use]
    pub fn listing_fails(mut self, error: SourceError) -> Self {
        self.listing_error = Some(error);
        self
    }

    /// The replies the action's questions get, in order (`ScriptedQuestions`); without it every question is
    /// `Cancelled`.
    #[must_use]
    pub fn answering(mut self, replies: Vec<ScriptedReply>) -> Self {
        self.replies = replies;
        self
    }

    /// Sets the clock to `secs` seconds since the Unix epoch.
    #[must_use]
    pub fn clock(self, secs: u64) -> Self {
        self.clock.set(secs);
        self
    }

    /// Builds the `Target` the engine would (ids in listing order, the folder's entries listed through the source
    /// and sorted as a panel sorts them), runs the action named `action` (its name within the module, such as
    /// `peek`), and returns what it produced. A cursor or selected name not in the folder, an unknown action, an
    /// action that does not apply to the cursor and selection given or a folder the source cannot list is an error.
    pub fn run(&self, action: &str) -> Result<HarnessRun, HarnessError> {
        let declared = self.action(action)?;
        if !self.target()?.applies(declared.applies) {
            return Err(HarnessError::NotApplicable { action: action.to_owned() });
        }
        let run = self.run_unchecked(action)?;
        let problems = self.check_outcomes(&run);
        if problems.is_empty() { Ok(run) } else { Err(HarnessError::Contract(problems)) }
    }

    /// `run` without the contract check of the outcomes, to look at a module that breaks it.
    pub fn run_unchecked(&self, action: &str) -> Result<HarnessRun, HarnessError> {
        let id = self.action(action)?.id;
        let target = self.target()?;
        let settings = ModuleSettings::new(self.settings.clone());
        let cancel = CancelToken::new();
        if self.cancelled {
            cancel.cancel();
        }
        let failing = self.listing_error.map(FailingSource);
        let folders: &dyn FolderSource = match &failing {
            Some(source) => source,
            None => &self.source,
        };
        let questions = ScriptedQuestions::new(self.replies.clone());
        let locale = Locale::english();
        let cx = ModuleContext::new(&self.clock, folders, &settings, &cancel, &questions, &locale);
        let mut outcomes: Vec<Outcome> = Vec::new();
        let result = self.module.run(&id, &target, &cx, &mut outcomes);
        Ok(HarnessRun { outcomes, result, questions: questions.questions() })
    }

    /// What the engine would refuse in `run`'s outcomes: a text outside the module's namespace, a panel sent outside
    /// the source's root or to another zone, an operation on anything but what the core's `check_listed` allows (the
    /// other panel's folder is the one set with `other_folder`), a question the core's `module_may_ask`
    /// refuses. `run` calls this itself.
    pub fn check_outcomes(&self, run: &HarnessRun) -> Vec<ContractProblem> {
        let mut problems = check_outcome_texts(self.module, run);
        let id = self.module.descriptor().id();
        for question in run.questions.iter().filter(|question| !module_may_ask(id, question)) {
            // The first of a question's own texts is its title.
            let title = question.own_texts().first().map(|text| text.key().as_str().to_owned()).unwrap_or_default();
            problems.push(ContractProblem::AsksForbidden { title });
        }
        let target = self.target().ok();
        for outcome in &run.outcomes {
            match outcome {
                Outcome::Navigate { to, .. }
                    if to.zone != ZoneId::new(1) || !is_inside(&to.path, self.source.root()) =>
                {
                    problems.push(ContractProblem::NavigatesOutside { path: to.path.clone() });
                }
                Outcome::Request(operation)
                    if target
                        .as_ref()
                        .is_none_or(|target| check_listed(operation, target, &target.other_folder).is_err()) =>
                {
                    problems.push(ContractProblem::RequestsUnlisted { operation: operation.clone() });
                }
                _ => {}
            }
        }
        problems
    }

    /// The module's action named `action`.
    fn action(&self, action: &str) -> Result<ActionDescriptor, HarnessError> {
        let descriptor = self.module.descriptor();
        ActionId::new(descriptor.id(), action)
            .ok()
            .and_then(|id| descriptor.actions().iter().find(|declared| declared.id == id).cloned())
            .ok_or_else(|| HarnessError::UnknownAction { action: action.to_owned() })
    }

    fn target(&self) -> Result<Target, HarnessError> {
        let mut entries: Vec<Entry> = Vec::new();
        self.source.list(&self.folder, &CancelToken::new(), &mut entries)?;
        sort_for_panel(&mut entries);
        let zone = ZoneId::new(1);
        let folder = Location { zone, path: self.folder.clone() };
        let other_folder = Location { zone, path: self.other_folder.clone().unwrap_or_else(|| self.folder.clone()) };
        let refs: Vec<EntryRef> = entries
            .into_iter()
            .zip(1_u32..)
            .map(|(entry, id)| EntryRef {
                id: EntryId::new(id),
                location: Location { zone, path: self.folder.join(&entry.name) },
                name: entry.name,
                kind: entry.kind,
                size: Some(commander_core::ByteSize::new(entry.size)),
            })
            .collect();
        let find = |name: &String| {
            refs.iter()
                .find(|entry| entry.name == *name)
                .cloned()
                .ok_or_else(|| HarnessError::NoSuchEntry { name: name.clone() })
        };
        let cursor = self.cursor.as_ref().map(find).transpose()?;
        let wanted = self.selected.iter().map(find).collect::<Result<Vec<_>, _>>()?;
        let selected = refs.iter().filter(|entry| wanted.contains(entry)).cloned().collect();
        Ok(Target { panel: PanelId::Left, folder, other_folder, cursor, selected })
    }
}

/// A source whose every listing fails: what the action sees when the harness is told `listing_fails`.
struct FailingSource(SourceError);

impl FolderSource for FailingSource {
    fn capabilities(&self) -> commander_core::Capabilities {
        commander_core::Capabilities::none()
    }

    fn list(&self, _: &Path, _: &CancelToken, _: &mut dyn commander_core::ListingSink) -> Result<(), SourceError> {
        Err(self.0)
    }
}

/// What is wrong with a module, beyond what its descriptor refuses.
#[derive(Debug, PartialEq, Eq)]
pub enum ContractProblem {
    /// The module's texts, as the core's `ModuleDescriptor::check_texts` finds them.
    Texts(TextProblem),
    /// A key of the English dictionary that the descriptor does not require.
    UnusedText {
        /// The key.
        key: String,
    },
    /// The module declares no actions and owns no keymap.
    NoActions,
    /// A text shown or failed with lies outside the module's own namespace (the core's keys included).
    TextOfOtherModule {
        /// The key.
        key: String,
    },
    /// A panel is sent to another zone, or to a path that is relative, climbs with `..` or is outside the root.
    NavigatesOutside {
        /// The path.
        path: PathBuf,
    },
    /// An operation names an item that is not the selection (else the cursor's entry), a folder that is not shown or
    /// a name that is not one plain name: the engine refuses it with `NotListed`.
    RequestsUnlisted {
        /// The operation.
        operation: Operation,
    },
    /// A question that is not a form in the module's own texts: the engine refuses it with `Unanswered::Refused`.
    AsksForbidden {
        /// The key of the question's title.
        title: String,
    },
}

/// Checks the contract a module must keep; empty when it does. The text rules are the core's, the ones the registry
/// applies on registration.
pub fn check_module(module: &dyn Module) -> Vec<ContractProblem> {
    let descriptor = module.descriptor();
    let mut problems: Vec<ContractProblem> =
        descriptor.check_texts(&shipped_locales()).into_iter().map(ContractProblem::Texts).collect();
    if descriptor.actions().is_empty() && descriptor.keymaps().is_none() && descriptor.user_commands().is_none() {
        problems.push(ContractProblem::NoActions);
    }
    if let Ok(english) = Dictionary::parse(descriptor.id().as_str(), descriptor.locales().english()) {
        let required: Vec<String> = descriptor.required_keys().iter().map(|key| key.as_str().to_owned()).collect();
        let unused = english.text_keys().into_iter().filter(|key| !required.contains(key));
        problems.extend(unused.map(|key| ContractProblem::UnusedText { key }));
    }
    problems
}

/// The outcomes' texts all lie in the module's own namespace: the core's `foreign_texts` and `is_own_text`, the
/// rule the engine applies.
pub fn check_outcome_texts(module: &dyn Module, run: &HarnessRun) -> Vec<ContractProblem> {
    let id = module.descriptor().id();
    let mut foreign: Vec<&Text> = run.outcomes.iter().flat_map(|outcome| foreign_texts(id, outcome)).collect();
    if let Err(ModuleError::Failed { reason }) = &run.result
        && !is_own_text(id, reason)
    {
        foreign.push(reason);
    }
    let mut problems: Vec<ContractProblem> = Vec::new();
    for text in foreign {
        let problem = ContractProblem::TextOfOtherModule { key: text.key().as_str().to_owned() };
        if !problems.contains(&problem) {
            problems.push(problem);
        }
    }
    problems
}

fn report_view(report: &mut String, view: &ModuleView) {
    push_line(report, 0, &format!("show {}", show_text(&view.title)));
    match &view.body {
        ViewBody::Text { text } => push_line(report, 1, &format!("text {}", show_text(text))),
        ViewBody::List { items } => {
            push_line(report, 1, "list");
            for item in items {
                push_line(report, 2, &show_text(&item.text));
            }
        }
        ViewBody::Progress(progress) => {
            let total = progress.total.map_or_else(|| "?".to_owned(), |total| total.to_string());
            push_line(report, 1, &format!("progress {} {}/{total}", show_text(&progress.label), progress.done));
        }
    }
}

fn push_line(report: &mut String, depth: usize, line: &str) {
    for _ in 0..depth {
        report.push_str("  ");
    }
    report.push_str(line);
    report.push('\n');
}

/// `key` or `key(name=kind:value, ...)`, the arguments in name order.
fn show_text(text: &Text) -> String {
    let mut shown = text.key().as_str().to_owned();
    if text.args().is_empty() {
        return shown;
    }
    let args: Vec<String> = text.args().iter().map(|(name, arg)| format!("{name}={}", show_arg(arg))).collect();
    shown.push('(');
    shown.push_str(&args.join(", "));
    shown.push(')');
    shown
}

fn show_arg(arg: &TextArg) -> String {
    match arg {
        TextArg::Count(count) => format!("count:{count}"),
        TextArg::Size(size) => format!("size:{}", size.get()),
        TextArg::Date(date) => format!("date:{}", date.secs()),
        TextArg::Path(path) => format!("path:{path:?}"),
        TextArg::Text(text) => format!("text:{text:?}"),
        TextArg::List(texts) => format!("list:[{}]", texts.iter().map(show_text).collect::<Vec<_>>().join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use commander_core::{
        AnswerKey, Applies, DeleteMode, Destination, Field, FieldAnswer, FieldId, FieldKind, FieldValue, KeyContext,
        Keymap, Keymaps, Locales, ModuleDescriptor, ModuleId, Outcomes, Preset, Selection, SettingDescriptor,
        SettingKey, SettingKind, SettingValue, Shape, Structured, TextKey, TextProblem, TextRule, UserCommands,
        core_keys, delete_question, form_question,
    };

    use super::*;
    use crate::Node;

    struct Demo {
        descriptor: ModuleDescriptor,
    }

    impl Module for Demo {
        fn descriptor(&self) -> &ModuleDescriptor {
            &self.descriptor
        }

        fn run(
            &self,
            action: &ActionId,
            target: &Target,
            cx: &ModuleContext<'_>,
            out: &mut dyn Outcomes,
        ) -> Result<(), ModuleError> {
            let text = |key: &str| Text::new(TextKey::new(key).unwrap());
            if action.name() == "list" {
                let mut entries: Vec<Entry> = Vec::new();
                return cx.folders.list(&target.folder.path, cx.cancel, &mut entries).map_err(|error| match error {
                    SourceError::Cancelled => ModuleError::Cancelled,
                    other => ModuleError::Source(other),
                });
            }
            if action.name() == "ask" {
                let reply = cx.ask(name_form())?;
                let name = reply.values.text("name").unwrap_or_default().to_owned();
                let body = text("demo.view.body").with("name", TextArg::Text(name));
                out.show(ModuleView { title: text("demo.view.title"), body: ViewBody::Text { text: body } });
                return Ok(());
            }
            if let Some(question) = match action.name() {
                "ask-trash" => Some(delete_question(DeleteMode::Trash, 1, None, vec!["a.txt".to_owned()])),
                "ask-stray" => Some(stray_form()),
                _ => None,
            } {
                cx.ask(question)?;
                return Ok(());
            }
            if action.name() == "erase" {
                let a = Location { zone: ZoneId::new(1), path: "/fixture/a.txt".into() };
                out.request(Operation::Delete { items: vec![a], mode: DeleteMode::Trash });
                return Ok(());
            }
            if let Some(to) = match action.name() {
                "copy-elsewhere" => Some(Location { zone: ZoneId::new(1), path: "/elsewhere".into() }),
                "copy-other" => Some(target.other_folder.clone()),
                _ => None,
            } {
                let items = target.cursor.iter().map(|entry| entry.location.clone()).collect();
                out.request(Operation::Copy {
                    items,
                    to: Destination::Into(to),
                    options: commander_core::CopyOptions::default(),
                });
                return Ok(());
            }
            if action.name() == "stray" {
                out.show(ModuleView {
                    title: text("other.view.title"),
                    body: ViewBody::Text { text: Text::new(core_keys().remove(0)) },
                });
                return Ok(());
            }
            if let Some(to) = match action.name() {
                "wander" => Some("/fixture/../etc"),
                "go" => Some("/fixture/docs"),
                _ => None,
            } {
                out.navigate(PanelId::Right, Location { zone: ZoneId::new(1), path: to.into() });
                return Ok(());
            }
            let cursor = target.cursor.as_ref().map(|entry| entry.name.clone()).unwrap_or_default();
            let chosen: Vec<String> = target.selected.iter().map(|entry| entry.name.clone()).collect();
            let loud = cx.settings.toggle("demo.loud").unwrap_or(false);
            let body = text("demo.view.body")
                .with("name", TextArg::Text(cursor))
                .with("chosen", TextArg::Text(chosen.join(",")))
                .with("loud", TextArg::Text(loud.to_string()))
                .with("now", TextArg::Date(cx.clock.now()));
            out.show(ModuleView { title: text("demo.view.title"), body: ViewBody::Text { text: body } });
            Ok(())
        }
    }

    /// The form the action `ask` asks: one required name.
    fn name_form() -> Question {
        let text = |key: &str| Text::new(TextKey::new(key).unwrap());
        let kind = FieldKind::Text {
            value: String::new(),
            placeholder: None,
            select: Selection::End,
            rule: TextRule::Required,
            suggestions: Vec::new(),
        };
        let name = Field { id: FieldId::new("name").unwrap(), label: text("demo.view.body"), hint: None, kind };
        form_question(text("demo.view.title"), None, vec![name], text("demo.view.title")).unwrap()
    }

    /// A form whose field speaks in the core's namespace.
    fn stray_form() -> Question {
        let text = |key: &str| Text::new(TextKey::new(key).unwrap());
        let kind = FieldKind::Check { on: false };
        let check =
            Field { id: FieldId::new("check").unwrap(), label: Text::new(core_keys().remove(0)), hint: None, kind };
        form_question(text("demo.view.title"), None, vec![check], text("demo.view.title")).unwrap()
    }

    fn named(name: &str) -> ScriptedReply {
        let values =
            vec![FieldAnswer { field: FieldId::new("name").unwrap(), value: FieldValue::Text(name.to_owned()) }];
        ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values }
    }

    const KEYS: [&str; 30] = [
        "demo.action.copy-elsewhere.name",
        "demo.action.copy-elsewhere.description",
        "demo.action.copy-other.name",
        "demo.action.copy-other.description",
        "demo.action.ask.name",
        "demo.action.ask.description",
        "demo.action.ask-trash.name",
        "demo.action.ask-trash.description",
        "demo.action.ask-stray.name",
        "demo.action.ask-stray.description",
        "demo.action.erase.name",
        "demo.action.erase.description",
        "demo.action.touch.name",
        "demo.action.touch.description",
        "demo.action.list.name",
        "demo.action.list.description",
        "demo.action.wander.name",
        "demo.action.wander.description",
        "demo.action.go.name",
        "demo.action.go.description",
        "demo.action.peek.name",
        "demo.action.peek.description",
        "demo.action.stray.name",
        "demo.action.stray.description",
        "demo.loud.label",
        "demo.loud.description",
        "demo.module.name",
        "demo.module.description",
        "demo.view.title",
        "demo.view.body",
    ];

    fn english(keys: &[&str]) -> &'static str {
        let entries: Vec<String> = keys.iter().map(|key| format!("\"{key}\": \"text\"")).collect();
        // Leaked on purpose: `Locales` holds `&'static str` and the test process is short.
        Box::leak(format!("{{{}}}", entries.join(",")).into_boxed_str())
    }

    fn action(name: &str) -> ActionDescriptor {
        let id = ActionId::new(&ModuleId::new("demo").unwrap(), name).unwrap();
        let applies = if name == "touch" { Applies::Entry } else { Applies::Anywhere };
        ActionDescriptor { id, applies, default_keys: Vec::new(), menu: None, context: Vec::new() }
    }

    fn demo_with(english: &'static str, actions: Vec<ActionDescriptor>) -> Demo {
        let loud = SettingDescriptor::new(
            SettingKey::new("demo.loud").unwrap(),
            SettingKind::Toggle,
            SettingValue::Toggle(false),
        )
        .unwrap();
        let descriptor = ModuleDescriptor::new(
            ModuleId::new("demo").unwrap(),
            actions,
            vec![loud],
            &["demo.view.title", "demo.view.body"],
            Locales::new(english),
        )
        .unwrap();
        Demo { descriptor }
    }

    fn all_actions() -> Vec<ActionDescriptor> {
        [
            "peek",
            "list",
            "stray",
            "wander",
            "go",
            "erase",
            "touch",
            "ask",
            "ask-trash",
            "ask-stray",
            "copy-elsewhere",
            "copy-other",
        ]
        .map(action)
        .to_vec()
    }

    fn complete() -> Demo {
        demo_with(english(&KEYS), all_actions())
    }

    fn root() -> PathBuf {
        PathBuf::from("/fixture")
    }

    fn harness(module: &Demo) -> ModuleHarness<'_> {
        let nodes = [Node::File("b.txt", 5), Node::File("a.txt", 3), Node::Folder("docs"), Node::File("c.txt", 1)];
        ModuleHarness::new(module, FakeFolderSource::new(&root(), &nodes).unwrap(), &root())
    }

    fn shown_body(run: &HarnessRun) -> &Text {
        let [Outcome::Show(ModuleView { body: ViewBody::Text { text }, .. })] = run.outcomes.as_slice() else {
            unreachable!("the demo module shows one text");
        };
        text
    }

    mod negative {
        use super::*;

        #[test]
        fn a_question_without_a_reply_is_cancelled() {
            let module = complete();
            let run = harness(&module).run("ask").unwrap();
            assert!(matches!(run.result, Err(ModuleError::Cancelled)), "{:?}", run.result);
            assert_eq!(run.questions, [name_form()]);
            assert_eq!(run.outcomes, []);
        }

        #[test]
        fn a_listing_that_fails_reaches_the_action_while_the_panel_still_lists() {
            let module = complete();
            let run = harness(&module).listing_fails(SourceError::Gone).run("list").unwrap();
            assert!(matches!(run.result, Err(ModuleError::Source(SourceError::Gone))), "{:?}", run.result);
            assert_eq!(run.report(), "result source gone\n");
        }

        #[test]
        fn a_cancelled_run_hands_the_action_a_cancelled_token() {
            let module = complete();
            let run = harness(&module).cancelled().run("list").unwrap();
            assert!(matches!(run.result, Err(ModuleError::Cancelled)), "{:?}", run.result);
        }

        #[test]
        fn reports_a_missing_action_name() {
            let without_name: Vec<&str> = KEYS.iter().copied().filter(|key| *key != "demo.action.peek.name").collect();
            let module = demo_with(english(&without_name), all_actions());
            assert_eq!(
                check_module(&module),
                [ContractProblem::Texts(TextProblem::MissingText { key: "demo.action.peek.name".to_owned() })]
            );
        }

        #[test]
        fn reports_an_unused_english_key() {
            let mut keys = KEYS.to_vec();
            keys.push("demo.view.forgotten");
            let module = demo_with(english(&keys), all_actions());
            assert_eq!(check_module(&module), [ContractProblem::UnusedText { key: "demo.view.forgotten".to_owned() }]);
        }

        #[test]
        fn reports_a_dictionary_outside_the_namespace() {
            let mut keys = KEYS.to_vec();
            keys.push("other.view.title");
            let module = demo_with(english(&keys), all_actions());
            let problems = check_module(&module);
            assert!(matches!(problems.as_slice(), [ContractProblem::Texts(TextProblem::Dictionary { .. })]));
        }

        #[test]
        fn reports_a_module_without_actions() {
            let keys: Vec<&str> = KEYS.iter().copied().filter(|key| !key.contains(".action.")).collect();
            let module = demo_with(english(&keys), vec![]);
            assert_eq!(check_module(&module), [ContractProblem::NoActions]);
        }

        #[test]
        fn reports_a_shown_text_of_another_module_or_of_the_core() {
            let module = complete();
            let run = harness(&module).run_unchecked("stray").unwrap();
            let core = core_keys().remove(0).as_str().to_owned();
            assert_eq!(
                check_outcome_texts(&module, &run),
                [
                    ContractProblem::TextOfOtherModule { key: "other.view.title".to_owned() },
                    ContractProblem::TextOfOtherModule { key: core },
                ]
            );
        }

        #[test]
        fn run_refuses_outcomes_the_engine_would_refuse() {
            let module = complete();
            let error = harness(&module).run("stray").unwrap_err();
            assert!(matches!(error, HarnessError::Contract(problems) if problems.len() == 2));
            let error = harness(&module).run("wander").unwrap_err();
            let HarnessError::Contract(problems) = error else { unreachable!("a contract error") };
            assert_eq!(problems, [ContractProblem::NavigatesOutside { path: "/fixture/../etc".into() }]);
        }

        #[test]
        fn run_refuses_a_question_the_engine_would_refuse_from_a_module() {
            let module = complete();
            for (name, title) in [("ask-trash", "core.question.trash.title"), ("ask-stray", "demo.view.title")] {
                let error = harness(&module).run(name).unwrap_err();
                let HarnessError::Contract(problems) = error else { unreachable!("a contract error") };
                assert_eq!(problems, [ContractProblem::AsksForbidden { title: title.to_owned() }], "{name}");
            }
        }

        #[test]
        fn run_refuses_an_operation_on_an_entry_that_is_not_the_cursor_or_the_selection() {
            let module = complete();
            let a = Location { zone: ZoneId::new(1), path: "/fixture/a.txt".into() };
            let operation = Operation::Delete { items: vec![a], mode: DeleteMode::Trash };
            for harness in [harness(&module).cursor("b.txt"), harness(&module).cursor("a.txt").select(&["b.txt"])] {
                let error = harness.run("erase").unwrap_err();
                let HarnessError::Contract(problems) = error else { unreachable!("a contract error") };
                assert_eq!(problems, [ContractProblem::RequestsUnlisted { operation: operation.clone() }]);
            }
        }

        #[test]
        fn a_copy_to_a_folder_not_shown_is_unlisted() {
            let module = complete();
            let error = harness(&module).cursor("a.txt").run("copy-elsewhere").unwrap_err();
            let HarnessError::Contract(problems) = error else { unreachable!("a contract error") };
            assert!(matches!(problems.as_slice(), [ContractProblem::RequestsUnlisted { .. }]), "{problems:?}");
        }

        #[test]
        fn an_action_that_does_not_apply_is_an_error() {
            let module = complete();
            let error = harness(&module).run("touch").unwrap_err();
            assert!(matches!(error, HarnessError::NotApplicable { action } if action == "touch"));
        }

        #[test]
        fn a_cursor_name_not_in_the_folder_is_an_error() {
            let module = complete();
            let error = harness(&module).cursor("missing.txt").run("peek").unwrap_err();
            assert!(matches!(error, HarnessError::NoSuchEntry { name } if name == "missing.txt"));
            let error = harness(&module).select(&["a.txt", "missing.txt"]).run("peek").unwrap_err();
            assert!(matches!(error, HarnessError::NoSuchEntry { name } if name == "missing.txt"));
        }

        #[test]
        fn an_unknown_action_is_an_error() {
            let module = complete();
            for name in ["nothing", "Not Kebab"] {
                let error = harness(&module).run(name).unwrap_err();
                assert!(matches!(error, HarnessError::UnknownAction { action } if action == name));
            }
        }

        #[test]
        fn a_folder_the_source_cannot_list_is_an_error() {
            let module = complete();
            let source = FakeFolderSource::new(&root(), &[]).unwrap();
            let error = ModuleHarness::new(&module, source, &root().join("gone")).run("peek").unwrap_err();
            assert!(matches!(error, HarnessError::Source(SourceError::NotFound)));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_module_owning_the_keymap_needs_no_action() {
            let setting = |key: &str, kind: SettingKind, default: SettingValue| {
                SettingDescriptor::new(SettingKey::new(key).unwrap(), kind, default).unwrap()
            };
            let options = vec!["solo".to_owned()];
            let settings = vec![
                setting("demo.preset", SettingKind::Choice { options }, SettingValue::Text("solo".to_owned())),
                setting(
                    "demo.changes",
                    SettingKind::Structured { shape: Shape::KeyChanges },
                    SettingValue::Structured(Structured::empty()),
                )
                .hidden(),
                setting("demo.notice", SettingKind::Toggle, SettingValue::Toggle(false)).hidden(),
            ];
            let keymaps = Keymaps {
                presets: vec![Preset {
                    id: "solo",
                    keymaps: vec![Keymap { context: KeyContext::Panels, bindings: Vec::new() }],
                }],
                reserved: Vec::new(),
                preset_setting: SettingKey::new("demo.preset").unwrap(),
                changes_setting: SettingKey::new("demo.changes").unwrap(),
                notice_setting: SettingKey::new("demo.notice").unwrap(),
            };
            let english = english(&[
                "demo.module.name",
                "demo.module.description",
                "demo.preset.label",
                "demo.preset.description",
                "demo.preset.option.solo",
                "demo.changes.label",
                "demo.changes.description",
                "demo.notice.label",
                "demo.notice.description",
            ]);
            let descriptor = ModuleDescriptor::new(
                ModuleId::new("demo").unwrap(),
                Vec::new(),
                settings,
                &["demo.preset.option.solo"],
                Locales::new(english),
            )
            .unwrap()
            .with_keymaps(keymaps)
            .unwrap();
            assert_eq!(check_module(&Demo { descriptor }), []);
        }

        #[test]
        fn a_module_owning_the_user_commands_needs_no_action() {
            let setting = |key: &str, kind: SettingKind, default: SettingValue| {
                SettingDescriptor::new(SettingKey::new(key).unwrap(), kind, default).unwrap()
            };
            let list = |key: &str, shape: Shape| {
                setting(key, SettingKind::Structured { shape }, SettingValue::Structured(Structured::empty())).hidden()
            };
            let settings = vec![
                list("demo.list", Shape::UserCommands),
                list("demo.buttons", Shape::Buttons),
                list("demo.trusted", Shape::Trusted),
                setting("demo.bar", SettingKind::Toggle, SettingValue::Toggle(false)),
            ];
            let provision = UserCommands {
                list_setting: SettingKey::new("demo.list").unwrap(),
                buttons_setting: SettingKey::new("demo.buttons").unwrap(),
                trusted_setting: SettingKey::new("demo.trusted").unwrap(),
                button_bar_setting: SettingKey::new("demo.bar").unwrap(),
            };
            let keys: Vec<String> = ["list", "buttons", "trusted", "bar"]
                .iter()
                .flat_map(|name| ["label", "description"].map(|part| format!("demo.{name}.{part}")))
                .chain(["demo.module.name".to_owned(), "demo.module.description".to_owned()])
                .collect();
            let english = english(&keys.iter().map(String::as_str).collect::<Vec<_>>());
            let descriptor =
                ModuleDescriptor::new(ModuleId::new("demo").unwrap(), Vec::new(), settings, &[], Locales::new(english))
                    .unwrap()
                    .with_user_commands(provision)
                    .unwrap();
            assert_eq!(check_module(&Demo { descriptor }), []);
        }

        #[test]
        fn a_list_argument_is_shown_text_by_text() {
            let key = |key: &str| TextKey::new(key).unwrap();
            let inner = Text::new(key("core.metadata.tags")).with("n", TextArg::Count(1));
            let text = Text::new(key("core.report.kept-partly"))
                .with("lost", TextArg::List(vec![Text::new(key("core.metadata.acl")), inner]));

            assert_eq!(
                show_text(&text),
                "core.report.kept-partly(lost=list:[core.metadata.acl, core.metadata.tags(n=count:1)])"
            );
        }

        #[test]
        fn answering_replies_and_records_the_questions() {
            let module = complete();
            let run = harness(&module).answering(vec![named(""), named("Photos")]).run("ask").unwrap();
            assert!(run.result.is_ok(), "{:?}", run.result);
            assert_eq!(run.questions, [name_form()]);
            assert_eq!(shown_body(&run).args().get("name"), Some(&TextArg::Text("Photos".to_owned())));
        }

        #[test]
        fn a_complete_module_has_no_problems() {
            let module = complete();
            assert_eq!(check_module(&module), []);
            let run = harness(&module).cursor("a.txt").run("peek").unwrap();
            assert_eq!(check_outcome_texts(&module, &run), []);
        }

        #[test]
        fn an_operation_on_the_cursor_entry_or_the_selection_is_allowed() {
            let module = complete();
            for harness in [harness(&module).cursor("a.txt"), harness(&module).cursor("b.txt").select(&["a.txt"])] {
                let run = harness.run("erase").unwrap();
                assert!(matches!(run.outcomes.as_slice(), [Outcome::Request(Operation::Delete { .. })]));
            }
        }

        #[test]
        fn the_other_folder_is_shown() {
            let module = complete();
            let other = harness(&module).cursor("a.txt").other_folder(Path::new("/fixture/docs"));
            let run = other.run("copy-other").unwrap();
            assert!(matches!(run.outcomes.as_slice(), [Outcome::Request(Operation::Copy { .. })]));
        }

        #[test]
        fn an_action_on_the_entry_runs_with_a_cursor() {
            let module = complete();
            assert!(harness(&module).cursor("a.txt").run("touch").is_ok());
        }

        #[test]
        fn a_navigation_inside_the_root_is_allowed() {
            let module = complete();
            let run = harness(&module).run("go").unwrap();
            assert_eq!(run.outcomes.len(), 1);
        }

        #[test]
        fn runs_an_action_on_the_cursor_entry() {
            let module = complete();
            let run = harness(&module).cursor("b.txt").run("peek").unwrap();
            assert!(run.result.is_ok());
            assert_eq!(shown_body(&run).args()["name"], TextArg::Text("b.txt".to_owned()));
        }

        #[test]
        fn passes_the_selection_in_listing_order() {
            let module = complete();
            let run = harness(&module).select(&["c.txt", "docs", "a.txt"]).run("peek").unwrap();
            assert_eq!(shown_body(&run).args()["chosen"], TextArg::Text("docs,a.txt,c.txt".to_owned()));
        }

        #[test]
        fn a_setting_overrides_its_default() {
            let module = complete();
            let by_default = harness(&module).run("peek").unwrap();
            assert_eq!(shown_body(&by_default).args()["loud"], TextArg::Text("false".to_owned()));
            let loud = harness(&module).setting("demo.loud", SettingValue::Toggle(true)).run("peek").unwrap();
            assert_eq!(shown_body(&loud).args()["loud"], TextArg::Text("true".to_owned()));
        }

        #[test]
        fn the_clock_is_the_one_given() {
            let module = complete();
            let run = harness(&module).clock(42).run("peek").unwrap();
            assert_eq!(shown_body(&run).args()["now"], TextArg::Date(commander_core::Timestamp::from_secs(42)));
        }

        #[test]
        fn the_report_is_stable() {
            let module = complete();
            let run = harness(&module).cursor("a.txt").select(&["b.txt"]).clock(7).run("peek").unwrap();
            let expected = "show demo.view.title\n  text demo.view.body(chosen=text:\"b.txt\", loud=text:\"false\", \
                            name=text:\"a.txt\", now=date:7)\nresult ok\n";
            assert_eq!(run.report(), expected);
            assert_eq!(run.report(), expected);
        }
    }
}
