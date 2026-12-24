//! `CommandError`: the one error shape the UI sees when a command is refused.

use serde::Serialize;
use ts_rs::TS;

use crate::disks::ZoneAct;
use crate::favourites::FavouriteId;
use crate::form::{AnswerError, FieldProblem};
use crate::ids::{ActionId, EntryId, OperationId, PickerItemId, QuestionId, ViewId, ZoneId};
use crate::keymap::KeyChord;
use crate::settings::SettingProblem;
use crate::source::SourceError;
use crate::text::{Text, TextArg};
use crate::texts;
use crate::viewer::ViewerMode;

/// Every refusal a command can give. `code()` is kebab-case, `CODES` lists every code, `text()` is
/// `core.error.<code>` with the variant's fields as arguments, except the two that delegate: `Source(e)` gives
/// `core.source.<code>` and `Setting(p)` gives `core.setting.problem.<code>`, so `core.error.source` and
/// `core.error.setting` are never emitted.
#[derive(Debug, thiserror::Error, Clone, PartialEq)]
pub enum CommandError {
    /// No entry with this id in the panel.
    #[error("unknown entry {entry:?}")]
    UnknownEntry {
        /// The entry.
        entry: EntryId,
    },
    /// No zone with this id.
    #[error("unknown zone {zone:?}")]
    UnknownZone {
        /// The zone.
        zone: ZoneId,
    },
    /// No action with this id.
    #[error("unknown action `{action}`")]
    UnknownAction {
        /// The action as sent.
        action: String,
    },
    /// No open view with this id.
    #[error("unknown view {view:?}")]
    UnknownView {
        /// The view.
        view: ViewId,
    },
    /// The locale is not one the app ships.
    #[error("unknown locale `{locale}`")]
    UnknownLocale {
        /// The locale as sent.
        locale: String,
    },
    /// The action does not apply to what is under the cursor or selected.
    #[error("the action {action:?} does not apply here")]
    NotApplicable {
        /// The action.
        action: ActionId,
    },
    /// A user command's run needs an item that is not there (the cursor, a selection, the other panel's cursor).
    #[error("the command `{name}` does not apply here")]
    CommandNotApplicable {
        /// The command's name.
        name: String,
    },
    /// The breakdown shows no such line.
    #[error("unknown line {line}")]
    UnknownLine {
        /// The line.
        line: u32,
    },
    /// The entry is not a folder.
    #[error("the entry is not a folder")]
    NotAFolder,
    /// A source could not list.
    #[error("the source failed: {0}")]
    Source(SourceError),
    /// An action is already running.
    #[error("an action is already running")]
    ActionRunning,
    /// An operation is running and the command needs the engine free.
    #[error("operation {running:?} is running")]
    Busy {
        /// The running operation.
        running: OperationId,
    },
    /// No such operation is running.
    #[error("operation {operation:?} is not running")]
    NotRunning {
        /// The operation.
        operation: OperationId,
    },
    /// The panel does not list that entry.
    #[error("the entry is not listed")]
    NotListed,
    /// A setting was refused.
    #[error("the setting was refused: {0:?}")]
    Setting(SettingProblem),
    /// The settings file is read-only.
    #[error("the settings file is read-only")]
    SettingsReadOnly,
    /// Anything the core did not expect.
    #[error("internal error")]
    Internal,
    /// Not the shown question, or already answered.
    #[error("unknown question {question:?}")]
    UnknownQuestion {
        /// The question.
        question: QuestionId,
    },
    /// An answer not offered, "for all" not offered, or values that do not fit the fields.
    #[error("the answer does not fit the question")]
    BadAnswer,
    /// The values were checked and some refused.
    #[error("some fields were refused")]
    InvalidFields {
        /// The problem under each refused field.
        problems: Vec<FieldProblem>,
    },
    /// The chord already runs another command.
    #[error("{chord:?} already runs another command")]
    KeyTaken {
        /// The chord.
        chord: KeyChord,
        /// The title of the command that has it.
        command: Text,
    },
    /// No user command with this id.
    #[error("unknown command {command}")]
    UnknownCommand {
        /// The user command's id.
        command: u32,
    },
    /// No module keeps the keys or the commands.
    #[error("no module keeps the keys")]
    NotAProvider,
    /// A program cannot open files on a zone that is not on the disk.
    #[error("a program cannot open files on `{zone}`")]
    NotOnDisk {
        /// The zone's name.
        zone: String,
    },
    /// The act is not one the zone offers.
    #[error("`{zone}` does not offer {act:?}")]
    ZoneActNotOffered {
        /// The zone's name.
        zone: String,
        /// The act asked for.
        act: ZoneAct,
    },
    /// An operation uses the disk; its title.
    #[error("`{zone}` is in use by an operation")]
    ZoneInUse {
        /// The zone's name.
        zone: String,
        /// The running operation's title.
        operation: Text,
    },
    /// Something is being done to a zone of the act's disk already, and the act would not be done by it.
    #[error("`{zone}` is being ejected, unmounted or mounted")]
    DiskBusy {
        /// The name of the zone something is being done to.
        zone: String,
    },
    /// The answer is the user's alone: an agent may not give it, and the question stays for the user.
    #[error("only the user can answer question {question:?}")]
    NeedsTheUser {
        /// The question that stays.
        question: QuestionId,
    },
    /// An agent is connected to the window already.
    #[error("an agent is connected already")]
    AgentConnected,
    /// No agent is connected to the window.
    #[error("no agent is connected")]
    NoAgent,
    /// Letting an agent in is off.
    #[error("letting an agent in is off")]
    ControlOff,
    /// An agent cannot be let in.
    #[error("an agent cannot be let in: {detail}")]
    ControlUnavailable {
        /// What failed.
        detail: String,
    },
    /// The debug journal cannot be used.
    #[error("the debug journal cannot be used: {detail}")]
    JournalUnreadable {
        /// What failed.
        detail: String,
    },
    /// No picker is open.
    #[error("no picker is open")]
    NoPicker,
    /// The open picker has no such item.
    #[error("unknown picker item {item:?}")]
    UnknownPickerItem {
        /// The item.
        item: PickerItemId,
    },
    /// The item's folder was found gone, or its zone is not here.
    #[error("the place is missing")]
    PlaceMissing,
    /// No favourite or group of that id, or a group where a folder is needed.
    #[error("no favourite {favourite:?}")]
    UnknownFavourite {
        /// The id asked for.
        favourite: FavouriteId,
    },
    /// The favourites file is of a newer version, or could not be read: the list cannot change.
    #[error("the favourites are read-only")]
    FavouritesReadOnly,
    /// The favourites could not be saved; nothing changed.
    #[error("the favourites could not be saved: {detail}")]
    FavouritesUnwritable {
        /// What the store said.
        detail: String,
    },
    /// Another favourite of the same level has the letter.
    #[error("the letter {letter} is taken")]
    FavouriteLetterTaken {
        /// The letter.
        letter: char,
    },
    /// A letter that is whitespace or a control was given to a favourite.
    #[error("a space or a control is no letter")]
    FavouriteLetterInvalid,
    /// A group was put into a group.
    #[error("a group cannot hold a group")]
    GroupInGroup,
    /// The cursor is on no entry, or on the parent row.
    #[error("there is no file under the cursor")]
    NothingToView,
    /// The viewer named is not the one shown, or its file has no such mode.
    #[error("the file is no longer shown")]
    UnknownViewer,
    /// Too many files opened before wait for a disk that does not answer. Said by a viewer's body, `Failed`: no command
    /// is refused with it.
    #[error("the disk of the files opened before does not answer")]
    ViewerBusy,
    /// What was typed to go to is no place, or no rows are shown.
    #[error("that is no place in the file")]
    GoToRefused {
        /// The mode shown, which says what a place is: bytes have no lines.
        mode: ViewerMode,
    },
}

/// What the UI gets when a command is refused: the code for tests and logic, the core's text to show.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    /// The kebab-case code.
    pub code: String,
    /// The core's text to show.
    pub text: Text,
    /// The problem under each refused field; empty but for `invalid-fields`.
    pub fields: Vec<FieldProblem>,
}

impl CommandError {
    /// Every code a refusal can carry, `Source` and `Setting` among them.
    pub const CODES: &'static [&'static str] = &[
        "unknown-entry",
        "unknown-zone",
        "unknown-action",
        "unknown-view",
        "unknown-locale",
        "not-applicable",
        "not-a-folder",
        "source",
        "action-running",
        "busy",
        "not-running",
        "not-listed",
        "setting",
        "settings-read-only",
        "internal",
        "unknown-question",
        "bad-answer",
        "invalid-fields",
        "key-taken",
        "unknown-command",
        "no-provider",
        "command-not-applicable",
        "unknown-line",
        "not-on-disk",
        "zone-act-not-offered",
        "zone-in-use",
        "disk-busy",
        "needs-the-user",
        "agent-connected",
        "no-agent",
        "control-off",
        "control-unavailable",
        "journal-unreadable",
        "no-picker",
        "unknown-picker-item",
        "place-missing",
        "unknown-favourite",
        "favourites-read-only",
        "favourites-unwritable",
        "favourite-letter-taken",
        "favourite-letter-invalid",
        "group-in-group",
        "nothing-to-view",
        "unknown-viewer",
        "viewer-busy",
        "go-to-refused",
    ];

    /// The kebab-case code of the refusal.
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownEntry { .. } => "unknown-entry",
            Self::UnknownZone { .. } => "unknown-zone",
            Self::UnknownAction { .. } => "unknown-action",
            Self::UnknownView { .. } => "unknown-view",
            Self::UnknownLocale { .. } => "unknown-locale",
            Self::NotApplicable { .. } => "not-applicable",
            Self::NotAFolder => "not-a-folder",
            Self::Source(_) => "source",
            Self::ActionRunning => "action-running",
            Self::Busy { .. } => "busy",
            Self::NotRunning { .. } => "not-running",
            Self::NotListed => "not-listed",
            Self::Setting(_) => "setting",
            Self::SettingsReadOnly => "settings-read-only",
            Self::Internal => "internal",
            Self::UnknownQuestion { .. } => "unknown-question",
            Self::BadAnswer => "bad-answer",
            Self::InvalidFields { .. } => "invalid-fields",
            Self::KeyTaken { .. } => "key-taken",
            Self::UnknownCommand { .. } => "unknown-command",
            Self::NotAProvider => "no-provider",
            Self::CommandNotApplicable { .. } => "command-not-applicable",
            Self::UnknownLine { .. } => "unknown-line",
            Self::NotOnDisk { .. } => "not-on-disk",
            Self::ZoneActNotOffered { .. } => "zone-act-not-offered",
            Self::ZoneInUse { .. } => "zone-in-use",
            Self::DiskBusy { .. } => "disk-busy",
            Self::NeedsTheUser { .. } => "needs-the-user",
            Self::AgentConnected => "agent-connected",
            Self::NoAgent => "no-agent",
            Self::ControlOff => "control-off",
            Self::ControlUnavailable { .. } => "control-unavailable",
            Self::JournalUnreadable { .. } => "journal-unreadable",
            Self::NoPicker => "no-picker",
            Self::UnknownPickerItem { .. } => "unknown-picker-item",
            Self::PlaceMissing => "place-missing",
            Self::UnknownFavourite { .. } => "unknown-favourite",
            Self::FavouritesReadOnly => "favourites-read-only",
            Self::FavouritesUnwritable { .. } => "favourites-unwritable",
            Self::FavouriteLetterTaken { .. } => "favourite-letter-taken",
            Self::FavouriteLetterInvalid => "favourite-letter-invalid",
            Self::GroupInGroup => "group-in-group",
            Self::NothingToView => "nothing-to-view",
            Self::UnknownViewer => "unknown-viewer",
            Self::ViewerBusy => "viewer-busy",
            Self::GoToRefused { .. } => "go-to-refused",
        }
    }

    /// The text the UI translates.
    pub fn text(&self) -> Text {
        let count = |id: u32| TextArg::Count(u64::from(id));
        match self {
            Self::UnknownEntry { entry } => {
                texts::core_text(texts::ERROR_UNKNOWN_ENTRY).with("entry", count(entry.get()))
            }
            Self::UnknownZone { zone } => texts::core_text(texts::ERROR_UNKNOWN_ZONE).with("zone", count(zone.get())),
            Self::UnknownAction { action } => {
                texts::core_text(texts::ERROR_UNKNOWN_ACTION).with("action", TextArg::Text(action.clone()))
            }
            Self::UnknownView { view } => texts::core_text(texts::ERROR_UNKNOWN_VIEW).with("view", count(view.get())),
            Self::UnknownLocale { locale } => {
                texts::core_text(texts::ERROR_UNKNOWN_LOCALE).with("locale", TextArg::Text(locale.clone()))
            }
            Self::NotApplicable { action } => texts::core_text(texts::ERROR_NOT_APPLICABLE)
                .with("action", TextArg::Text(String::from(action.clone()))),
            Self::NotAFolder => texts::core_text(texts::ERROR_NOT_A_FOLDER),
            Self::Source(error) => Text::new(error.text()),
            Self::ActionRunning => texts::core_text(texts::ERROR_ACTION_RUNNING),
            Self::Busy { running } => texts::core_text(texts::ERROR_BUSY).with("operation", count(running.get())),
            Self::NotRunning { operation } => {
                texts::core_text(texts::ERROR_NOT_RUNNING).with("operation", count(operation.get()))
            }
            Self::NotListed => texts::core_text(texts::ERROR_NOT_LISTED),
            Self::Setting(problem) => Text::new(problem.text()),
            Self::SettingsReadOnly => texts::core_text(texts::ERROR_SETTINGS_READ_ONLY),
            Self::Internal => texts::core_text(texts::ERROR_INTERNAL),
            Self::UnknownQuestion { question } => {
                texts::core_text(texts::ERROR_UNKNOWN_QUESTION).with("question", count(question.get()))
            }
            Self::BadAnswer => texts::core_text(texts::ERROR_BAD_ANSWER),
            Self::InvalidFields { .. } => texts::core_text(texts::ERROR_INVALID_FIELDS),
            Self::KeyTaken { chord, command } => texts::core_text(texts::ERROR_KEY_TAKEN)
                .with("chord", TextArg::Text(chord.label()))
                .with("command", TextArg::List(vec![command.clone()])),
            Self::UnknownCommand { .. } => texts::core_text(texts::ERROR_UNKNOWN_COMMAND),
            Self::NotAProvider => texts::core_text(texts::ERROR_NO_PROVIDER),
            Self::CommandNotApplicable { name } => {
                texts::core_text(texts::ERROR_COMMAND_NOT_APPLICABLE).with("name", TextArg::Text(name.clone()))
            }
            Self::UnknownLine { line } => texts::core_text(texts::ERROR_UNKNOWN_LINE).with("line", count(*line)),
            Self::NotOnDisk { zone } => {
                texts::core_text(texts::ERROR_NOT_ON_DISK).with("zone", TextArg::Text(zone.clone()))
            }
            Self::ZoneActNotOffered { zone, .. } => {
                texts::core_text(texts::ERROR_ZONE_ACT_NOT_OFFERED).with("zone", TextArg::Text(zone.clone()))
            }
            // As `key-taken` words a command: the title is a list of one, so the UI translates it.
            Self::ZoneInUse { zone, operation } => texts::core_text(texts::ERROR_ZONE_IN_USE)
                .with("zone", TextArg::Text(zone.clone()))
                .with("operation", TextArg::List(vec![operation.clone()])),
            Self::DiskBusy { zone } => {
                texts::core_text(texts::ERROR_DISK_BUSY).with("zone", TextArg::Text(zone.clone()))
            }
            Self::NeedsTheUser { question } => {
                texts::core_text(texts::ERROR_NEEDS_THE_USER).with("question", count(question.get()))
            }
            Self::AgentConnected => texts::core_text(texts::ERROR_AGENT_CONNECTED),
            Self::NoAgent => texts::core_text(texts::ERROR_NO_AGENT),
            Self::ControlOff => texts::core_text(texts::ERROR_CONTROL_OFF),
            Self::ControlUnavailable { detail } => {
                texts::core_text(texts::ERROR_CONTROL_UNAVAILABLE).with("detail", TextArg::Text(detail.clone()))
            }
            Self::JournalUnreadable { detail } => {
                texts::core_text(texts::ERROR_JOURNAL_UNREADABLE).with("detail", TextArg::Text(detail.clone()))
            }
            Self::NoPicker => texts::core_text(texts::ERROR_NO_PICKER),
            Self::UnknownPickerItem { .. } => texts::core_text(texts::ERROR_UNKNOWN_PICKER_ITEM),
            Self::PlaceMissing => texts::core_text(texts::ERROR_PLACE_MISSING),
            Self::UnknownFavourite { .. } => texts::core_text(texts::ERROR_UNKNOWN_FAVOURITE),
            Self::FavouritesReadOnly => texts::core_text(texts::ERROR_FAVOURITES_READ_ONLY),
            Self::FavouritesUnwritable { detail } => {
                texts::core_text(texts::ERROR_FAVOURITES_UNWRITABLE).with("detail", TextArg::Text(detail.clone()))
            }
            Self::FavouriteLetterTaken { letter } => {
                texts::core_text(texts::ERROR_FAVOURITE_LETTER_TAKEN).with("letter", TextArg::Text(letter.to_string()))
            }
            Self::FavouriteLetterInvalid => texts::core_text(texts::ERROR_FAVOURITE_LETTER_INVALID),
            Self::GroupInGroup => texts::core_text(texts::ERROR_GROUP_IN_GROUP),
            Self::NothingToView => texts::core_text(texts::ERROR_NOTHING_TO_VIEW),
            Self::UnknownViewer => texts::core_text(texts::ERROR_UNKNOWN_VIEWER),
            Self::ViewerBusy => texts::core_text(texts::ERROR_VIEWER_BUSY),
            Self::GoToRefused { mode: ViewerMode::Hex } => texts::core_text(texts::VIEWER_GO_TO_REFUSED_BYTES),
            Self::GoToRefused { .. } => texts::core_text(texts::VIEWER_GO_TO_REFUSED),
        }
    }

    /// The refusal the UI receives: the code, the text and, for `invalid-fields`, the problem under each field.
    pub fn refusal(&self) -> Refusal {
        let fields = match self {
            Self::InvalidFields { problems } => problems.clone(),
            _ => Vec::new(),
        };
        Refusal { code: self.code().to_owned(), text: self.text(), fields }
    }
}

impl From<AnswerError> for CommandError {
    fn from(error: AnswerError) -> Self {
        match error {
            AnswerError::NotOffered { .. } | AnswerError::ForAllNotOffered | AnswerError::BadValues { .. } => {
                Self::BadAnswer
            }
            AnswerError::Fields { problems } => Self::InvalidFields { problems },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ModuleId;
    use crate::text::TextKey;

    fn every_error() -> Vec<CommandError> {
        let module = ModuleId::new("demo").unwrap();
        vec![
            CommandError::UnknownEntry { entry: EntryId::new(1) },
            CommandError::UnknownZone { zone: ZoneId::new(2) },
            CommandError::UnknownAction { action: "x".to_owned() },
            CommandError::UnknownView { view: ViewId::new(3) },
            CommandError::UnknownLocale { locale: "xx".to_owned() },
            CommandError::NotApplicable { action: ActionId::new(&module, "peek").unwrap() },
            CommandError::NotAFolder,
            CommandError::Source(SourceError::Gone),
            CommandError::ActionRunning,
            CommandError::Busy { running: OperationId::new(4) },
            CommandError::NotRunning { operation: OperationId::new(5) },
            CommandError::NotListed,
            CommandError::Setting(SettingProblem::WrongType { key: "a.b".to_owned() }),
            CommandError::SettingsReadOnly,
            CommandError::Internal,
            CommandError::UnknownQuestion { question: QuestionId::new(6) },
            CommandError::BadAnswer,
            CommandError::InvalidFields { problems: vec![name_problem()] },
            CommandError::KeyTaken { chord: KeyChord::new("F5", &[]).unwrap(), command: name_problem().text },
            CommandError::UnknownCommand { command: 7 },
            CommandError::NotAProvider,
            CommandError::CommandNotApplicable { name: "Write args".to_owned() },
            CommandError::UnknownLine { line: 8 },
            CommandError::NotOnDisk { zone: "My phone".to_owned() },
            CommandError::ZoneActNotOffered { zone: "CARD".to_owned(), act: ZoneAct::Mount },
            CommandError::ZoneInUse { zone: "CARD".to_owned(), operation: name_problem().text },
            CommandError::DiskBusy { zone: "CARD".to_owned() },
            CommandError::NeedsTheUser { question: QuestionId::new(9) },
            CommandError::AgentConnected,
            CommandError::NoAgent,
            CommandError::ControlOff,
            CommandError::ControlUnavailable { detail: "the folder is not ours".to_owned() },
            CommandError::JournalUnreadable { detail: "it is not ours".to_owned() },
            CommandError::NoPicker,
            CommandError::UnknownPickerItem { item: PickerItemId::new(10) },
            CommandError::PlaceMissing,
            CommandError::UnknownFavourite { favourite: FavouriteId::new(3) },
            CommandError::FavouritesReadOnly,
            CommandError::FavouritesUnwritable { detail: "disk full".to_owned() },
            CommandError::FavouriteLetterTaken { letter: 'p' },
            CommandError::FavouriteLetterInvalid,
            CommandError::GroupInGroup,
            CommandError::NothingToView,
            CommandError::UnknownViewer,
            CommandError::ViewerBusy,
            CommandError::GoToRefused { mode: ViewerMode::Text },
        ]
    }

    fn name_problem() -> FieldProblem {
        let text = Text::new(TextKey::new("core.field.problem.empty").unwrap());
        FieldProblem { field: crate::form::FieldId::new("name").unwrap(), text }
    }

    mod negative {
        use super::*;

        #[test]
        fn every_error_has_a_code_listed_in_codes() {
            let errors = every_error();
            assert_eq!(errors.len(), CommandError::CODES.len());
            for error in errors {
                assert!(CommandError::CODES.contains(&error.code()), "{} is not listed", error.code());
            }
        }

        #[test]
        fn no_two_errors_share_a_code() {
            let mut codes: Vec<&str> = every_error().iter().map(CommandError::code).collect();
            codes.sort_unstable();
            codes.dedup();
            assert_eq!(codes.len(), CommandError::CODES.len());
        }

        #[test]
        fn every_text_key_is_well_formed_and_never_a_delegating_key() {
            for error in every_error() {
                let key = error.text().key().as_str().to_owned();
                assert_eq!(TextKey::new(&key).unwrap().as_str(), key);
                assert!(key != "core.error.source" && key != "core.error.setting");
            }
        }

        #[test]
        fn every_other_refusal_has_no_fields() {
            for error in every_error().into_iter().filter(|error| error.code() != "invalid-fields") {
                assert!(error.refusal().fields.is_empty(), "{} carries fields", error.code());
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_refused_place_is_told_in_the_words_of_the_mode() {
            let key = |mode| CommandError::GoToRefused { mode }.text().key().as_str().to_owned();

            assert_eq!(key(ViewerMode::Text), "core.viewer.go-to.refused");
            assert_eq!(key(ViewerMode::Hex), "core.viewer.go-to.refused-bytes");
        }

        #[test]
        fn a_source_error_speaks_with_the_source_text() {
            let text = CommandError::Source(SourceError::Gone).text();
            assert_eq!(text.key().as_str(), "core.source.gone");
        }

        #[test]
        fn every_source_error_text_matches_the_source_key() {
            for source in [
                SourceError::NotFound,
                SourceError::NotAFolder,
                SourceError::PermissionDenied,
                SourceError::Gone,
                SourceError::Cancelled,
                SourceError::Failed,
                SourceError::Locked,
                SourceError::Charging,
                SourceError::Busy,
                SourceError::Silent,
                SourceError::Answered,
                SourceError::NotAnswering,
                SourceError::Leaving,
                SourceError::NotMounted,
            ] {
                assert_eq!(CommandError::Source(source).text().key().as_str(), source.text().as_str());
            }
        }

        #[test]
        fn a_setting_error_speaks_with_the_problem_text() {
            let problem = SettingProblem::WrongType { key: "a.b".to_owned() };
            let text = CommandError::Setting(problem).text();
            assert_eq!(text.key().as_str(), "core.setting.problem.wrong-type");
        }

        #[test]
        fn a_zone_in_use_names_the_zone_and_the_operations_title() {
            let title = Text::new(TextKey::new("core.operation.title.copy").unwrap());
            let error = CommandError::ZoneInUse { zone: "CARD".to_owned(), operation: title.clone() };
            let text = error.text();

            assert_eq!((error.code(), text.key().as_str()), ("zone-in-use", "core.error.zone-in-use"));
            assert_eq!(text.args().get("zone"), Some(&TextArg::Text("CARD".to_owned())));
            assert_eq!(text.args().get("operation"), Some(&TextArg::List(vec![title])));
        }

        #[test]
        fn a_busy_disk_names_the_zone_something_is_done_to() {
            let error = CommandError::DiskBusy { zone: "SCANS".to_owned() };
            let text = error.text();

            assert_eq!((error.code(), text.key().as_str()), ("disk-busy", "core.error.disk-busy"));
            assert_eq!(text.args().get("zone"), Some(&TextArg::Text("SCANS".to_owned())));
        }

        #[test]
        fn an_act_not_offered_names_the_zone() {
            let error = CommandError::ZoneActNotOffered { zone: "CARD".to_owned(), act: ZoneAct::Eject };
            let text = error.text();

            assert_eq!(
                (error.code(), text.key().as_str()),
                ("zone-act-not-offered", "core.error.zone-act-not-offered")
            );
            assert_eq!(text.args().get("zone"), Some(&TextArg::Text("CARD".to_owned())));
            assert_eq!(text.args().len(), 1);
        }

        #[test]
        fn busy_names_the_running_operation() {
            let text = CommandError::Busy { running: OperationId::new(7) }.text();
            assert_eq!(text.key().as_str(), "core.error.busy");
            assert_eq!(text.args().get("operation"), Some(&TextArg::Count(7)));
        }

        #[test]
        fn refusal_carries_code_and_text() {
            let refusal = CommandError::NotListed.refusal();
            assert_eq!(refusal.code, "not-listed");
            assert_eq!(refusal.text.key().as_str(), "core.error.not-listed");
        }

        #[test]
        fn an_invalid_fields_refusal_carries_its_fields() {
            let refusal = CommandError::InvalidFields { problems: vec![name_problem()] }.refusal();
            assert_eq!(refusal.code, "invalid-fields");
            assert_eq!(refusal.text.key().as_str(), "core.error.invalid-fields");
            assert_eq!(refusal.fields, [name_problem()]);
        }

        #[test]
        fn an_answer_error_becomes_its_refusal() {
            let not_offered = CommandError::from(AnswerError::NotOffered { answer: crate::AnswerKey::Replace });
            assert_eq!(not_offered.refusal().code, "bad-answer");
            let fields = CommandError::from(AnswerError::Fields { problems: vec![name_problem()] });
            assert_eq!(fields.refusal().code, "invalid-fields");
            assert_eq!(fields.refusal().fields, [name_problem()]);
        }

        #[test]
        fn key_taken_names_the_chord_and_the_command() {
            let chord = KeyChord::new("n", &[crate::Modifier::Shift, crate::Modifier::Command]).unwrap();
            let command = Text::new(TextKey::new("core.command.open.name").unwrap());
            let text = CommandError::KeyTaken { chord, command: command.clone() }.text();
            assert_eq!(text.key().as_str(), "core.error.key-taken");
            assert_eq!(text.args().get("chord"), Some(&TextArg::Text("⇧⌘N".to_owned())));
            assert_eq!(text.args().get("command"), Some(&TextArg::List(vec![command])));
            assert_eq!(CommandError::UnknownCommand { command: 7 }.code(), "unknown-command");
            assert_eq!(CommandError::NotAProvider.code(), "no-provider");
        }

        #[test]
        fn not_on_disk_names_the_zone() {
            let text = CommandError::NotOnDisk { zone: "My phone — Internal".to_owned() }.text();
            assert_eq!(text.key().as_str(), "core.error.not-on-disk");
            assert_eq!(text.args().get("zone"), Some(&TextArg::Text("My phone — Internal".to_owned())));
        }

        #[test]
        fn needs_the_user_names_the_question() {
            let error = CommandError::NeedsTheUser { question: QuestionId::new(4) };
            let text = error.text();

            assert_eq!((error.code(), text.key().as_str()), ("needs-the-user", "core.error.needs-the-user"));
            assert_eq!(text.args().get("question"), Some(&TextArg::Count(4)));
        }

        #[test]
        fn control_unavailable_and_journal_unreadable_carry_their_detail() {
            let detail = "the folder is another user's".to_owned();
            let control = CommandError::ControlUnavailable { detail: detail.clone() };
            let journal = CommandError::JournalUnreadable { detail: detail.clone() };

            assert_eq!(
                (control.code(), control.text().key().as_str()),
                ("control-unavailable", "core.error.control-unavailable")
            );
            assert_eq!(
                (journal.code(), journal.text().key().as_str()),
                ("journal-unreadable", "core.error.journal-unreadable")
            );
            for error in [control, journal] {
                assert_eq!(error.text().args().get("detail"), Some(&TextArg::Text(detail.clone())));
            }
        }

        #[test]
        fn unknown_question_names_the_question() {
            let text = CommandError::UnknownQuestion { question: QuestionId::new(3) }.text();
            assert_eq!(text.key().as_str(), "core.error.unknown-question");
            assert_eq!(text.args().get("question"), Some(&TextArg::Count(3)));
        }
    }
}
