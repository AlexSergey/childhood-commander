//! The case file: the cases of one feature, read from `<feature>.toml` and checked before anything is written.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use commander_core::{KeyChord, Modifier, SettingValue, is_feature_name};
use serde::{Deserialize, Serialize};

use crate::case_checks;
use crate::disk_spec::{DiskAct, DiskSpec};
use crate::phone_spec::{PhoneExpected, PhoneSpec};

const EXTENSION: &str = "toml";

/// The cases of one feature; `feature` is the file's stem.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct CaseFile {
    /// The feature's name, the same as the file's stem.
    pub feature: String,
    /// The cases, negatives first.
    #[serde(rename = "case")]
    pub cases: Vec<Case>,
}

/// One case: a tree to lay out, steps to run and the tree expected after.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Case {
    /// The case's name, unique in its file.
    pub name: String,
    /// Whether the case shows something refused or kept (negative) or something done (positive).
    pub kind: CaseKind,
    /// The folders to make.
    #[serde(default, rename = "dir")]
    pub dirs: Vec<DirSpec>,
    /// The files to write.
    #[serde(default, rename = "file")]
    pub files: Vec<FileSpec>,
    /// The symbolic links to make.
    #[serde(default, rename = "link")]
    pub links: Vec<LinkSpec>,
    /// The volume the runner simulates for every path of the case; `None` is the real one.
    pub volume: Option<VolumeSpec>,
    /// The FIFOs to make.
    #[serde(default, rename = "fifo")]
    pub fifos: Vec<FifoSpec>,
    /// The phones the runner simulates, plugged in from the start.
    #[serde(default, rename = "phone")]
    pub phones: Vec<PhoneSpec>,
    /// The disks the runner simulates, mounted from the start unless one has no root.
    #[serde(default, rename = "disk")]
    pub disks: Vec<DiskSpec>,
    /// The steps a test runs.
    #[serde(default, rename = "step")]
    pub steps: Vec<Step>,
    /// The tree after the steps.
    pub expect: Expect,
}

/// Whether a case is a negative or a positive one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaseKind {
    /// Something is refused or kept.
    Negative,
    /// Something is done.
    Positive,
}

/// A folder to make.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct DirSpec {
    /// The path under `home/`.
    pub path: String,
    /// The permission bits, up to `0o777`.
    pub mode: Option<u32>,
    /// How long before the sandbox's "now" it was changed: `<n><s|m|h|d>`.
    pub age: Option<String>,
}

/// A file to write; with none of text, size and hex, an empty file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct FileSpec {
    /// The path under `home/`.
    pub path: String,
    /// The content.
    pub text: Option<String>,
    /// The logical size in bytes, written as a sparse file.
    pub size: Option<u64>,
    /// The content as hexadecimal byte pairs, spaces allowed between pairs (`ff fe 61 0a`): bytes that need not be
    /// UTF-8.
    pub hex: Option<String>,
    /// The permission bits, up to `0o777`.
    pub mode: Option<u32>,
    /// How long before the sandbox's "now" it was changed: `<n><s|m|h|d>`.
    pub age: Option<String>,
    /// Whether the `uchg` flag is set after the file is written.
    pub locked: Option<bool>,
}

/// A simulated volume; a key left out takes the value of the sandbox's own volume.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct VolumeSpec {
    /// `msdos`, `exfat`, `ntfs`, `apfs` or a driver's name.
    pub file_system: Option<String>,
    /// Whether names that differ in case are different names.
    pub case_sensitive: Option<bool>,
    /// The longest name, in bytes, 1 to 1024.
    pub name_max: Option<u32>,
    /// The bits of a file's size, 32 to 64: a file may hold up to `2^bits` bytes.
    pub file_size_bits: Option<u32>,
    /// Whether nothing can be written.
    pub read_only: Option<bool>,
    /// Whether the volume has a Trash.
    pub trash: Option<bool>,
}

/// A FIFO to make; it is never opened.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct FifoSpec {
    /// The path under `home/`.
    pub path: String,
}

/// A symbolic link to make, never followed.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct LinkSpec {
    /// The path under `home/`.
    pub path: String,
    /// A relative target that stays inside the sandbox; it may be dangling.
    pub target: String,
}

/// A setting's value in words: the text, the toggle or the number as it is, a structured value as JSON.
pub fn setting_words(value: &SettingValue) -> String {
    match value {
        SettingValue::Toggle(on) => on.to_string(),
        SettingValue::Text(text) => text.clone(),
        SettingValue::Number(number) => number.to_string(),
        SettingValue::Structured(structured) => structured.value().to_string(),
    }
}

/// One step of a case, run on the app.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "do", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Step {
    /// Open the entry `name` of the panel's listing.
    Open {
        /// The panel.
        panel: Side,
        /// The entry's name.
        name: String,
    },
    /// Go up.
    Parent {
        /// The panel.
        panel: Side,
    },
    /// Put the cursor on `name`.
    Cursor {
        /// The panel.
        panel: Side,
        /// The entry's name.
        name: String,
    },
    /// Put the cursor on `name` and show it in the viewer (F3).
    View {
        /// The panel.
        panel: Side,
        /// The entry's name.
        name: String,
    },
    /// Toggle each name's selection, in order.
    Select {
        /// The panel.
        panel: Side,
        /// The entries' names.
        names: Vec<String>,
    },
    /// Activate the entry under the cursor.
    Activate {
        /// The panel.
        panel: Side,
    },
    /// Run an action.
    Run {
        /// The panel.
        panel: Side,
        /// The action's id, `<module>.<name>`.
        action: String,
    },
    /// Type `text` in the quick filter of `panel` (an empty text clears it), as `filter` does.
    Filter {
        /// The panel.
        panel: Side,
        /// The text typed.
        text: String,
    },
    /// Pick the item `label` of the open picker, for the other panel when `other`.
    Pick {
        /// The item's label as the window words it.
        label: String,
        /// Whether the item opens in the other panel.
        #[serde(default)]
        other: bool,
    },
    /// Type `text` in `panel` as the quick search takes it, the whole text at once.
    QuickSearch {
        /// The panel.
        panel: Side,
        /// The text typed.
        text: String,
    },
    /// Ask for a mask to select what it matches (the key `+`).
    SelectByMask {
        /// The panel.
        panel: Side,
    },
    /// Ask for a mask to unselect what it matches (the key `-`).
    UnselectByMask {
        /// The panel.
        panel: Side,
    },
    /// Press a chord on `panel` (made active first): the runner looks it up in the snapshot's keymap and calls what
    /// the UI would.
    Key {
        /// The panel.
        panel: Side,
        /// The key as `KeyboardEvent.key` names it.
        key: String,
        /// The modifiers held.
        #[serde(default)]
        modifiers: Vec<Modifier>,
    },
    /// Set a setting, as the settings screen does (`update_setting`).
    Setting {
        /// The setting's key.
        key: String,
        /// The new value.
        value: SettingValue,
    },
    /// Bind a chord to a command in the key editor (`edit_keymap`, context `panels`).
    Bind {
        /// The chord.
        chord: KeyChord,
        /// A core command's id (`open`, `quit`, ...) or an action's id (`file-operations.make-folder`; one with a dot).
        command: String,
    },
    /// Free a chord in the key editor.
    Unbind {
        /// The chord.
        chord: KeyChord,
    },
    /// The key editor's "Reset to the layout": the user's changes are gone.
    ResetKeys {},
    /// Save a user command (`edit_user_commands`, a new one; a second save of a name changes that command).
    SaveCommand {
        /// The command's name.
        name: String,
        /// As given; `{sandbox}/` at its start stands for the sandbox's root.
        program: String,
        /// Each one argument: `{cursor-path}`, `{cursor-name}`, `{selected-paths}`, `{selected-list-file}`,
        /// `{active-folder}`, `{other-folder}`, `{other-cursor-path}` and `{asked:<prompt>}` are placeholders; any
        /// other text is a literal.
        #[serde(default)]
        args: Vec<String>,
        /// `active-folder` (the default), `other-folder`, or a path (`{sandbox}/` as for `program`).
        #[serde(default = "active_folder")]
        folder: String,
        /// `hidden` (the default) or `shown`; checked when the file is read.
        #[serde(default = "hidden")]
        output: String,
        /// The user menu's submenu, if any.
        #[serde(default)]
        group: Option<String>,
    },
    /// Run the user command named `name` (`run_user_command`).
    RunCommand {
        /// The panel.
        panel: Side,
        /// The command's name.
        name: String,
    },
    /// Choose a core command from the menu on `panel` (made active first): the runner calls what the menu would.
    Command {
        /// The panel.
        panel: Side,
        /// A core command's id, as `bind` names one (`compare-panels`); checked when the file is read.
        command: String,
    },
    /// Answer the shown question.
    Answer {
        /// An `AnswerKey`'s kebab name: `confirm`, `cancel`, `replace`, ...; checked when the file is read.
        answer: String,
        /// The "for all" check box.
        #[serde(default, rename = "for-all")]
        for_all: bool,
        /// The values by field id; a string for a text, a choice or a secret, a bool for a check box.
        #[serde(default)]
        values: BTreeMap<String, CaseValue>,
    },
    /// Open the zone named `zone` (`open_zone`), as a click on its tab.
    OpenZone {
        /// The panel.
        panel: Side,
        /// The zone's name: `<phone> — <storage>`, or `<phone>` for a phone that is not ready.
        zone: String,
    },
    /// Pull the phone's cable out.
    Unplug {
        /// The phone's name.
        phone: String,
    },
    /// Put the phone's cable back in.
    Plug {
        /// The phone's name.
        phone: String,
    },
    /// Allow the access to the files on the phone; its storages come in the same session.
    Unlock {
        /// The phone's name.
        phone: String,
    },
    /// Allow the access to the files on the phone; it leaves USB for it and comes back with its storages.
    AllowAccess {
        /// The phone's name.
        phone: String,
    },
    /// Eject, unmount or mount the zone named `zone`, as its tab's button or menu does.
    ZoneAct {
        /// The panel.
        panel: Side,
        /// The zone's name.
        zone: String,
        /// What to do.
        act: DiskAct,
    },
    /// Pull the disk out, every volume of its device with it.
    UnplugDisk {
        /// The disk's label.
        disk: String,
    },
    /// Put the disk back in.
    PlugDisk {
        /// The disk's label.
        disk: String,
    },
}

fn active_folder() -> String {
    "active-folder".to_owned()
}

fn hidden() -> String {
    "hidden".to_owned()
}

/// The value of one field in an `answer` step.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum CaseValue {
    /// A text, a choice's option or a secret.
    Text(String),
    /// A check box.
    Check(bool),
}

/// A panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    /// The left panel.
    Left,
    /// The right panel.
    Right,
}

/// What a case expects after its steps.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Expect {
    /// The paths to check.
    #[serde(default)]
    pub after: Vec<Expected>,
    /// The paths to check on the phones.
    #[serde(default)]
    pub phone: Vec<PhoneExpected>,
    /// What the full viewer shows at the end.
    pub viewer: Option<ViewerExpected>,
    /// What the quick view shows at the end.
    pub quick_view: Option<ViewerExpected>,
}

/// A viewer at the end of a case.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ViewerExpected {
    /// Not there; only `true` says something, and then nothing else is given.
    pub closed: Option<bool>,
    /// The name of the file shown.
    pub name: Option<String>,
    /// `image`, `markdown`, `html`, `table`, `tree`, `text`, `hex` or `info`.
    pub mode: Option<String>,
    /// The modes the file has, in order.
    pub modes: Option<Vec<String>>,
    /// The keys of the notes after `core.viewer.note.`, in order.
    pub notes: Option<Vec<String>>,
    /// The key of the reason why nothing is shown, whole.
    pub failed: Option<String>,
    /// The place among the folder's pictures, from 1.
    pub at: Option<u32>,
    /// The number of the folder's pictures.
    pub of: Option<u32>,
}

/// One expectation: a path and exactly one thing about it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Expected {
    /// The path under `home/`; it may name the Trash.
    pub path: String,
    /// A file with this content.
    pub text: Option<String>,
    /// A file of this size.
    pub size: Option<u64>,
    /// A folder; only `true` says something.
    pub folder: Option<bool>,
    /// A symbolic link with this target.
    pub link: Option<String>,
    /// Nothing there; only `true` says something.
    pub absent: Option<bool>,
    /// The permission bits, at most `0o777`, read without following a link.
    pub mode: Option<u32>,
    /// Whether the `uchg` flag is set.
    pub locked: Option<bool>,
}

/// Why a case file is refused.
#[derive(Debug, thiserror::Error)]
pub enum CaseFileError {
    /// The file or the folder cannot be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// What was read.
        path: PathBuf,
        /// The reason.
        source: std::io::Error,
    },
    /// The text is not a case file; an unknown key lands here.
    #[error("{feature}.toml is not a case file: {message}")]
    Parse {
        /// The feature asked for.
        feature: String,
        /// The parser's message.
        message: String,
    },
    /// The name is not kebab-case ASCII.
    #[error("`{feature}` is not a feature's name")]
    BadFeature {
        /// The name.
        feature: String,
    },
    /// The file names another feature than its own.
    #[error("{file}.toml names the feature `{feature}`")]
    FeatureMismatch {
        /// The file's stem.
        file: String,
        /// The feature the file names.
        feature: String,
    },
    /// No case at all.
    #[error("the case file holds no case")]
    NoCases,
    /// Two cases of one name.
    #[error("two cases are named `{name}`")]
    DuplicateName {
        /// The name.
        name: String,
    },
    /// A negative case after a positive one.
    #[error("the negative case `{name}` comes after a positive one")]
    NegativeAfterPositive {
        /// The case's name.
        name: String,
    },
    /// A path that is not a plain path under `home/`.
    #[error("`{case}`: `{path}` is not a plain path under home/")]
    BadPath {
        /// The case's name.
        case: String,
        /// The path.
        path: String,
    },
    /// A path in the sandbox's Trash.
    #[error("`{case}`: `{path}` is in the sandbox's Trash")]
    InTrash {
        /// The case's name.
        case: String,
        /// The path.
        path: String,
    },
    /// Two cases writing one path.
    #[error("`{path}` is written by `{first}` and by `{second}`")]
    PathTwice {
        /// The path.
        path: String,
        /// The case that named it first.
        first: String,
        /// The case that named it again.
        second: String,
    },
    /// A path below a file or a link.
    #[error("`{case}`: `{path}` is below the file `{file}`")]
    UnderAFile {
        /// The case's name.
        case: String,
        /// The path.
        path: String,
        /// The file or link above it.
        file: String,
    },
    /// A file with more than one of `text`, `size` and `hex`.
    #[error("`{case}`: `{path}` has more than one of text, size and hex")]
    TwoContents {
        /// The case's name.
        case: String,
        /// The path.
        path: String,
    },
    /// A `hex` that is not pairs of hexadecimal digits.
    #[error("`{case}`: the hex of `{path}` is not pairs of hexadecimal digits")]
    BadHex {
        /// The case's name.
        case: String,
        /// The path.
        path: String,
    },
    /// An age that is not `<n><s|m|h|d>`.
    #[error("`{case}`: `{age}` is not an age")]
    BadAge {
        /// The case's name.
        case: String,
        /// The age.
        age: String,
    },
    /// A mode above `0o777`.
    #[error("`{case}`: the mode {mode:o} of `{path}` is more than 0o777")]
    ModeOutOfRange {
        /// The case's name.
        case: String,
        /// The path of the folder, the file or the expectation.
        path: String,
        /// The mode.
        mode: u32,
    },
    /// A volume that cannot exist.
    #[error("`{case}`: the volume is not valid: {reason}")]
    BadVolume {
        /// The case's name.
        case: String,
        /// What is wrong with it.
        reason: String,
    },
    /// A phone that cannot be simulated as it is written.
    #[error("`{case}`: the phone `{phone}` is not valid: {reason}")]
    BadPhone {
        /// The case's name.
        case: String,
        /// The phone's name.
        phone: String,
        /// What is wrong with it.
        reason: String,
    },
    /// A step that names a phone the case does not have.
    #[error("`{case}`: no phone is named `{phone}`")]
    UnknownPhone {
        /// The case's name.
        case: String,
        /// The phone.
        phone: String,
    },
    /// A disk that cannot be simulated as it is written.
    #[error("`{case}`: the disk `{disk}` is not valid: {reason}")]
    BadDisk {
        /// The case's name.
        case: String,
        /// The disk's name.
        disk: String,
        /// What is wrong with it.
        reason: String,
    },
    /// A step that names a disk the case does not have.
    #[error("`{case}`: no disk is named `{disk}`")]
    UnknownDisk {
        /// The case's name.
        case: String,
        /// The disk.
        disk: String,
    },
    /// A step or an expectation that names a zone no phone or disk of the case has.
    #[error("`{case}`: nothing has the zone `{zone}`")]
    UnknownZone {
        /// The case's name.
        case: String,
        /// The zone.
        zone: String,
    },
    /// A link whose target leaves the sandbox.
    #[error("`{case}`: the link `{path}` points out of the sandbox")]
    LinkOutside {
        /// The case's name.
        case: String,
        /// The link's path.
        path: String,
    },
    /// An `answer` step whose key is not an answer.
    #[error("`{case}`: `{answer}` is not an answer")]
    BadAnswer {
        /// The case's name.
        case: String,
        /// The answer.
        answer: String,
    },
    /// A `save-command` step whose output is neither `hidden` nor `shown`.
    #[error("`{case}`: `{output}` is not an output")]
    BadOutput {
        /// The case's name.
        case: String,
        /// The output.
        output: String,
    },
    /// A `command` step that names no core command.
    #[error("case `{case}`: `{command}` is not a core command")]
    BadCommand {
        /// The case's name.
        case: String,
        /// The command.
        command: String,
    },
    /// An expectation that does not say exactly one thing.
    #[error("`{case}`: the expectation of `{path}` must say one thing")]
    ExpectationShape {
        /// The case's name.
        case: String,
        /// The expectation's path.
        path: String,
    },
    /// An expectation that checks nothing.
    #[error("`{case}`: the expectation of `{path}` checks nothing")]
    NothingToCheck {
        /// The case's name.
        case: String,
        /// The expectation's path.
        path: String,
    },
    /// An expectation of a viewer that says too much, nothing, or a word that is no mode.
    #[error("`{case}`: {reason}")]
    ViewerExpectation {
        /// The case's name.
        case: String,
        /// What is wrong.
        reason: String,
    },
}

/// The bytes of a `hex` content; `None` when it is not pairs of hexadecimal digits (spaces between pairs ignored).
pub(crate) fn hex_bytes(hex: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for group in hex.split(' ').filter(|group| !group.is_empty()) {
        if group.len() % 2 != 0 || !group.bytes().all(|digit| digit.is_ascii_hexdigit()) {
            return None;
        }
        for pair in group.as_bytes().chunks(2) {
            let pair = std::str::from_utf8(pair).ok()?;
            bytes.push(u8::from_str_radix(pair, 16).ok()?);
        }
    }
    Some(bytes)
}

impl CaseFile {
    /// Reads and checks `<folder>/<feature>.toml`.
    pub fn read(folder: &Path, feature: &str) -> Result<CaseFile, CaseFileError> {
        if !is_feature_name(feature) {
            return Err(CaseFileError::BadFeature { feature: feature.to_owned() });
        }
        let path = folder.join(format!("{feature}.{EXTENSION}"));
        let text = fs::read_to_string(&path).map_err(|source| CaseFileError::Read { path, source })?;
        Self::parse(feature, &text)
    }

    /// Parses and checks `text` as the case file of `feature`.
    pub fn parse(feature: &str, text: &str) -> Result<CaseFile, CaseFileError> {
        let file: CaseFile = toml::from_str(text)
            .map_err(|error| CaseFileError::Parse { feature: feature.to_owned(), message: error.to_string() })?;
        case_checks::check(feature, &file)?;
        Ok(file)
    }

    /// Every feature with a case file in `folder`, sorted; subfolders and other files are skipped.
    pub fn features(folder: &Path) -> Result<Vec<String>, CaseFileError> {
        let read = |source| CaseFileError::Read { path: folder.to_path_buf(), source };
        let mut features = Vec::new();
        for entry in fs::read_dir(folder).map_err(read)? {
            let entry = entry.map_err(read)?;
            let path = entry.path();
            if !entry.file_type().map_err(read)?.is_file() || path.extension().is_none_or(|ext| ext != EXTENSION) {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                features.push(stem.to_owned());
            }
        }
        features.sort();
        Ok(features)
    }
}

#[cfg(test)]
mod tests {
    mod negative {
        use super::super::*;
        use crate::case_path::age_seconds;

        const EMPTY_EXPECT: &str = "[case.expect]\n";

        fn one_case(body: &str) -> String {
            format!("feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}\n{EMPTY_EXPECT}")
        }

        fn refused(text: &str) -> CaseFileError {
            CaseFile::parse("demo", text).unwrap_err()
        }

        #[test]
        fn a_key_step_with_an_unknown_modifier_is_refused() {
            let step = "[[case.step]]\ndo = \"key\"\npanel = \"left\"\nkey = \"F6\"\nmodifiers = [\"hyper\"]\n";
            let error = refused(&one_case(step));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("hyper")), "{error}");
        }

        #[test]
        fn rejects_an_unknown_output() {
            let body = "[[case.step]]\ndo = \"save-command\"\nname = \"a\"\nprogram = \"/x\"\noutput = \"loud\"\n";
            let error = refused(&one_case(body));
            assert!(matches!(&error, CaseFileError::BadOutput { case, output } if case == "one" && output == "loud"));
        }

        #[test]
        fn a_filter_step_without_a_panel_is_refused() {
            let error = refused(&one_case("[[case.step]]\ndo = \"filter\"\ntext = \"rep\"\n"));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("panel")), "{error}");
        }

        #[test]
        fn a_pick_step_with_an_unknown_field_is_refused() {
            let error = refused(&one_case("[[case.step]]\ndo = \"pick\"\nlabel = \"Home\"\npanel = \"left\"\n"));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("panel")), "{error}");
        }

        #[test]
        fn a_pick_step_without_a_label_is_refused() {
            let error = refused(&one_case("[[case.step]]\ndo = \"pick\"\n"));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("label")), "{error}");
        }

        #[test]
        fn a_command_step_without_a_command_is_refused() {
            let error = refused(&one_case("[[case.step]]\ndo = \"command\"\npanel = \"left\"\n"));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("command")), "{error}");
        }

        #[test]
        fn a_command_step_naming_no_core_command_is_refused() {
            let body = "[[case.step]]\ndo = \"command\"\npanel = \"left\"\ncommand = \"compare\"\n";
            let error = refused(&one_case(body));
            assert!(
                matches!(&error, CaseFileError::BadCommand { case, command } if case == "one" && command == "compare")
            );
        }

        #[test]
        fn a_command_step_naming_an_action_is_refused() {
            let body = "[[case.step]]\ndo = \"command\"\npanel = \"left\"\ncommand = \"demo.hello\"\n";
            let error = refused(&one_case(body));
            assert!(matches!(&error, CaseFileError::BadCommand { command, .. } if command == "demo.hello"));
        }

        #[test]
        fn rejects_an_unknown_field_of_save_command() {
            let body = "[[case.step]]\ndo = \"save-command\"\nname = \"a\"\nprogram = \"/x\"\nshell = true\n";
            let error = refused(&one_case(body));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("shell")), "{error}");
        }

        #[test]
        fn rejects_an_unknown_key() {
            let error = refused(&one_case("colour = \"red\"\n"));
            assert!(
                matches!(&error, CaseFileError::Parse { feature, message } if feature == "demo" && message.contains("colour")),
                "{error}"
            );
        }

        #[test]
        fn rejects_a_feature_that_does_not_match_its_file() {
            let error = CaseFile::parse("demo", &one_case("").replace("\"demo\"", "\"panels\"")).unwrap_err();
            assert!(
                matches!(error, CaseFileError::FeatureMismatch { file, feature } if file == "demo" && feature == "panels")
            );
        }

        #[test]
        fn rejects_a_file_without_cases() {
            assert!(matches!(refused("feature = \"demo\"\ncase = []\n"), CaseFileError::NoCases));
        }

        #[test]
        fn rejects_two_cases_of_one_name() {
            let text = format!("{}{}", one_case(""), "[[case]]\nname = \"one\"\nkind = \"positive\"\n[case.expect]\n");
            assert!(matches!(refused(&text), CaseFileError::DuplicateName { name } if name == "one"));
        }

        #[test]
        fn rejects_a_negative_case_after_a_positive_one() {
            let text = format!("{}{}", one_case(""), "[[case]]\nname = \"two\"\nkind = \"negative\"\n[case.expect]\n");
            assert!(matches!(refused(&text), CaseFileError::NegativeAfterPositive { name } if name == "two"));
        }

        #[test]
        fn rejects_an_absolute_path() {
            assert!(matches!(
                refused(&one_case("[[case.file]]\npath = \"/etc/hosts\"\n")),
                CaseFileError::BadPath { .. }
            ));
        }

        #[test]
        fn rejects_a_path_that_climbs_out() {
            assert!(matches!(
                refused(&one_case("[[case.file]]\npath = \"home/../x\"\n")),
                CaseFileError::BadPath { .. }
            ));
        }

        #[test]
        fn rejects_a_path_outside_home() {
            assert!(matches!(
                refused(&one_case("[[case.file]]\npath = \"left/a.txt\"\n")),
                CaseFileError::BadPath { .. }
            ));
        }

        #[test]
        fn rejects_a_bad_path_in_an_expectation() {
            let text =
                one_case("").replace(EMPTY_EXPECT, "[case.expect]\nafter = [{ path = \"../x\", absent = true }]\n");
            assert!(matches!(refused(&text), CaseFileError::BadPath { .. }));
        }

        #[test]
        fn rejects_a_path_in_the_trash() {
            let error = refused(&one_case("[[case.file]]\npath = \"home/.Trash/a\"\n"));
            assert!(matches!(error, CaseFileError::InTrash { path, .. } if path == "home/.Trash/a"));
        }

        #[test]
        fn rejects_two_cases_writing_one_path() {
            let file = "[[case.file]]\npath = \"home/a.txt\"\n";
            let text =
                format!("{}[[case]]\nname = \"two\"\nkind = \"positive\"\n{file}[case.expect]\n", one_case(file));
            assert!(matches!(
                refused(&text),
                CaseFileError::PathTwice { path, first, second } if path == "home/a.txt" && first == "one" && second == "two"
            ));
        }

        #[test]
        fn rejects_one_case_naming_a_path_twice() {
            let file = "[[case.file]]\npath = \"home/a.txt\"\n[[case.file]]\npath = \"home/a.txt\"\n";
            assert!(matches!(
                refused(&one_case(file)),
                CaseFileError::PathTwice { first, second, .. } if first == "one" && second == "one"
            ));
        }

        #[test]
        fn rejects_a_folder_made_implicitly_by_two_cases() {
            let text = format!(
                "{}[[case]]\nname = \"two\"\nkind = \"positive\"\n[[case.file]]\npath = \"home/left/b.txt\"\n[case.expect]\n",
                one_case("[[case.file]]\npath = \"home/left/a.txt\"\n")
            );
            assert!(matches!(refused(&text), CaseFileError::PathTwice { path, .. } if path == "home/left"));
        }

        #[test]
        fn rejects_a_path_below_a_file() {
            let body = "[[case.file]]\npath = \"home/a\"\n[[case.file]]\npath = \"home/a/b\"\n";
            assert!(matches!(refused(&one_case(body)), CaseFileError::UnderAFile { file, .. } if file == "home/a"));
        }

        #[test]
        fn rejects_two_contents() {
            for contents in ["text = \"x\"\nsize = 1", "text = \"x\"\nhex = \"61\"", "size = 1\nhex = \"61\""] {
                let body = format!("[[case.file]]\npath = \"home/a\"\n{contents}\n");
                assert!(matches!(refused(&one_case(&body)), CaseFileError::TwoContents { .. }), "{contents}");
            }
        }

        #[test]
        fn rejects_a_hex_that_is_not_pairs() {
            for hex in ["f", "zz", "ff f"] {
                let body = format!("[[case.file]]\npath = \"home/a\"\nhex = \"{hex}\"\n");
                assert!(matches!(refused(&one_case(&body)), CaseFileError::BadHex { .. }), "{hex}");
            }
        }

        #[test]
        fn rejects_an_age_without_a_unit() {
            let body = "[[case.file]]\npath = \"home/a\"\nage = \"3\"\n";
            assert!(matches!(refused(&one_case(body)), CaseFileError::BadAge { age, .. } if age == "3"));
            assert_eq!(age_seconds("3"), None);
        }

        #[test]
        fn rejects_a_mode_above_0o777() {
            let body = "[[case.dir]]\npath = \"home/a\"\nmode = 0o1000\n";
            assert!(matches!(refused(&one_case(body)), CaseFileError::ModeOutOfRange { mode: 0o1000, .. }));
        }

        #[test]
        fn rejects_an_unknown_volume_key() {
            let error = refused(&one_case("[case.volume]\ncolour = \"red\"\n"));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("colour")), "{error}");
        }

        #[test]
        fn rejects_a_mode_over_0o777_in_expect() {
            let after = "[case.expect]\nafter = [{ path = \"home/a\", mode = 0o1777 }]\n";
            let text = one_case("").replace(EMPTY_EXPECT, after);
            assert!(matches!(
                refused(&text),
                CaseFileError::ModeOutOfRange { path, mode: 0o1777, .. } if path == "home/a"
            ));
        }

        #[test]
        fn rejects_a_bad_volume() {
            for volume in
                ["name-max = 0", "name-max = 1025", "file-size-bits = 31", "file-size-bits = 65", "file-system = \"\""]
            {
                let error = refused(&one_case(&format!("[case.volume]\n{volume}\n")));
                assert!(matches!(&error, CaseFileError::BadVolume { case, .. } if case == "one"), "{volume}: {error}");
            }
        }

        #[test]
        fn rejects_a_name_max_of_zero() {
            let error = refused(&one_case("[case.volume]\nname-max = 0\n"));
            assert!(matches!(error, CaseFileError::BadVolume { .. }));
        }

        #[test]
        fn rejects_a_fifo_in_the_trash() {
            let error = refused(&one_case("[[case.fifo]]\npath = \"home/.Trash/pipe\"\n"));
            assert!(matches!(error, CaseFileError::InTrash { path, .. } if path == "home/.Trash/pipe"));
        }

        #[test]
        fn rejects_a_fifo_path_written_twice() {
            let body = "[[case.file]]\npath = \"home/pipe\"\n[[case.fifo]]\npath = \"home/pipe\"\n";
            assert!(matches!(
                refused(&one_case(body)),
                CaseFileError::PathTwice { path, first, second } if path == "home/pipe" && first == "one" && second == "one"
            ));
        }

        fn viewer_refused(expectation: &str) -> String {
            let text = one_case("").replace(EMPTY_EXPECT, &format!("[case.expect]\n{expectation}\n"));
            let error = refused(&text);
            assert!(matches!(&error, CaseFileError::ViewerExpectation { case, .. } if case == "one"), "{error}");
            error.to_string()
        }

        #[test]
        fn rejects_a_closed_viewer_that_says_more() {
            for viewer in ["viewer", "quick-view"] {
                for more in ["name = \"a\"", "mode = \"text\"", "modes = []", "notes = []", "at = 1", "of = 1"] {
                    let error = viewer_refused(&format!("{viewer} = {{ closed = true, {more} }}"));
                    assert!(error.ends_with(&format!("{viewer}: `closed` is said alone")), "{error}");
                }
                let failed = viewer_refused(&format!("{viewer} = {{ closed = true, failed = \"core.x\" }}"));
                assert!(failed.contains("said alone"), "{failed}");
            }
        }

        #[test]
        fn rejects_a_viewer_expectation_that_says_nothing() {
            for said in ["{}", "{ closed = false }", "{ closed = false, name = \"a\" }"] {
                let error = viewer_refused(&format!("viewer = {said}"));
                assert!(error.contains("says nothing") || error.contains("only `closed = true`"), "{said}: {error}");
            }
        }

        #[test]
        fn rejects_a_word_that_is_no_mode_of_the_viewer() {
            for said in ["mode = \"pictures\"", "modes = [\"text\", \"Hex\"]"] {
                let error = viewer_refused(&format!("quick-view = {{ {said} }}"));
                assert!(error.contains("is no mode"), "{error}");
            }
        }

        #[test]
        fn a_view_step_without_a_name_is_refused() {
            let error = refused(&one_case("[[case.step]]\ndo = \"view\"\npanel = \"left\"\n"));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("name")), "{error}");
        }

        #[test]
        fn rejects_an_expectation_with_nothing_to_check() {
            let after = "[case.expect]\nafter = [{ path = \"home/a\" }]\n";
            let text = one_case("").replace(EMPTY_EXPECT, after);
            assert!(matches!(refused(&text), CaseFileError::NothingToCheck { path, .. } if path == "home/a"));
        }

        #[test]
        fn rejects_a_link_out_of_the_sandbox() {
            for target in ["../../x", "/etc"] {
                let body = format!("[[case.link]]\npath = \"home/l\"\ntarget = \"{target}\"\n");
                assert!(
                    matches!(refused(&one_case(&body)), CaseFileError::LinkOutside { path, .. } if path == "home/l")
                );
            }
        }

        #[test]
        fn rejects_a_link_that_climbs_out_through_another_link() {
            let body = "[[case.link]]\npath = \"home/up\"\ntarget = \"..\"\n\
                        [[case.link]]\npath = \"home/out\"\ntarget = \"up/../..\"\n";
            assert!(matches!(refused(&one_case(body)), CaseFileError::LinkOutside { path, .. } if path == "home/out"));
        }

        #[test]
        fn rejects_an_expected_link_out_of_the_sandbox() {
            let text = one_case("")
                .replace(EMPTY_EXPECT, "[case.expect]\nafter = [{ path = \"home/l\", link = \"../../x\" }]\n");
            assert!(matches!(refused(&text), CaseFileError::LinkOutside { .. }));
        }

        #[test]
        fn rejects_an_expectation_saying_two_things() {
            for said in [
                "text = \"a\", size = 1",
                "folder = false",
                "absent = false",
                "text = \"a\", folder = true",
                "mode = 0o644, locked = true",
            ] {
                let after = format!("[case.expect]\nafter = [{{ path = \"home/a\", {said} }}]\n");
                let text = one_case("").replace(EMPTY_EXPECT, &after);
                assert!(matches!(refused(&text), CaseFileError::ExpectationShape { .. }), "{said}");
            }
        }

        #[test]
        fn rejects_a_mask_step_without_its_panel() {
            for kind in ["select-by-mask", "unselect-by-mask"] {
                let body = format!("[[case.step]]\ndo = \"{kind}\"\n");
                let error = refused(&one_case(&body));
                assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("panel")), "{error}");
            }
        }

        #[test]
        fn rejects_a_reset_keys_step_with_a_panel() {
            let body = "[[case.step]]\ndo = \"reset-keys\"\npanel = \"left\"\n";
            assert!(matches!(refused(&one_case(body)), CaseFileError::Parse { .. }));
        }

        #[test]
        fn rejects_a_bind_step_without_its_command() {
            let body = "[[case.step]]\ndo = \"bind\"\nchord = { key = \"F5\", modifiers = [] }\n";
            let error = refused(&one_case(body));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("command")), "{error}");
        }

        #[test]
        fn rejects_an_unknown_answer() {
            let body = "[[case.step]]\ndo = \"answer\"\nanswer = \"maybe\"\n";
            assert!(
                matches!(refused(&one_case(body)), CaseFileError::BadAnswer { case, answer } if case == "one" && answer == "maybe")
            );
        }

        #[test]
        fn rejects_a_value_that_is_neither_a_string_nor_a_bool() {
            let body = "[[case.step]]\ndo = \"answer\"\nanswer = \"confirm\"\nvalues = { n = 3 }\n";
            assert!(matches!(refused(&one_case(body)), CaseFileError::Parse { .. }));
        }

        #[test]
        fn rejects_a_bad_feature_name_before_reading() {
            let error = CaseFile::read(Path::new("/nonexistent"), "../x").unwrap_err();
            assert!(matches!(error, CaseFileError::BadFeature { feature } if feature == "../x"));
        }

        #[test]
        fn rejects_a_missing_file() {
            let error = CaseFile::read(Path::new("/nonexistent"), "demo").unwrap_err();
            assert!(matches!(error, CaseFileError::Read { .. }));
            assert!(matches!(CaseFile::features(Path::new("/nonexistent")), Err(CaseFileError::Read { .. })));
        }

        /// The reason a case with this phone is refused for.
        fn phone_refused(phone: &str) -> String {
            match refused(&one_case(&format!("[[case.phone]]\nname = \"My phone\"\n{phone}"))) {
                CaseFileError::BadPhone { case, phone, reason } if case == "one" && phone == "My phone" => reason,
                other => unreachable!("{other}"),
            }
        }

        const INTERNAL: &str = "[[case.phone.storage]]\nname = \"Internal\"\n";
        const PHONE: &str = "[[case.phone]]\nname = \"My phone\"\n[[case.phone.storage]]\nname = \"Internal\"\n";

        #[test]
        fn rejects_two_phones_of_one_name() {
            assert_eq!(phone_refused(&format!("{INTERNAL}{PHONE}")), "two phones have this name");
        }

        #[test]
        fn rejects_two_storages_of_one_name() {
            assert_eq!(phone_refused(&format!("{INTERNAL}{INTERNAL}")), "two storages are named `Internal`");
        }

        #[test]
        fn rejects_a_name_that_is_not_plain() {
            assert_eq!(
                phone_refused("[[case.phone.storage]]\nname = \"In/ternal\"\n"),
                "`In/ternal` is not a plain name"
            );
            let error = refused(&one_case(&format!("[[case.phone]]\nname = \"\"\n{INTERNAL}")));
            assert!(matches!(error, CaseFileError::BadPhone { reason, .. } if reason == "`` is not a plain name"));
        }

        #[test]
        fn rejects_a_phones_path_that_climbs_out() {
            for path in ["../a.jpg", "/a.jpg", "DCIM/../../a.jpg", "DCIM//a.jpg", ""] {
                let expected = format!("`{path}` is not a relative path of plain names");
                let file = format!("{INTERNAL}files = [{{ path = \"{path}\", size = 1 }}]\n");
                assert_eq!(phone_refused(&file), expected);
                assert_eq!(phone_refused(&format!("{INTERNAL}folders = [\"{path}\"]\n")), expected);
            }
        }

        #[test]
        fn rejects_a_file_and_a_folder_of_one_path_on_a_phone() {
            let one = "files = [{ path = \"DCIM\", size = 1 }]\nfolders = [\"DCIM\"]\n";
            let below = "files = [{ path = \"DCIM\", size = 1 }, { path = \"DCIM/a.jpg\", size = 1 }]\n";
            for nodes in [one, below] {
                assert_eq!(phone_refused(&format!("{INTERNAL}{nodes}")), "`DCIM` is a file and a folder", "{nodes}");
            }
        }

        #[test]
        fn rejects_a_folder_named_twice_on_a_phone() {
            let twice = format!("{INTERNAL}folders = [\"DCIM\", \"DCIM\"]\n");
            assert_eq!(phone_refused(&twice), "the folder `DCIM` is named twice");
        }

        #[test]
        fn rejects_a_charging_phone_with_a_storage() {
            assert_eq!(
                phone_refused(&format!("state = \"charging\"\n{INTERNAL}")),
                "a phone that only charges has no storage"
            );
        }

        #[test]
        fn rejects_a_ready_phone_without_a_storage() {
            assert_eq!(phone_refused(""), "a phone that is ready has a storage");
        }

        #[test]
        fn a_second_entry_that_is_none_is_refused() {
            let files = "files = [{ path = \"DCIM/a.jpg\", size = 3 }, { path = \"DCIM/b.jpg\", size = 3 }]\n";
            let refusal = |habit: &str, files: &str, path: &str, name: &str| {
                phone_refused(&format!(
                    "{habit}{INTERNAL}{files}second-entries = [{{ path = \"{path}\", name = \"{name}\" }}]\n"
                ))
            };
            let ignoring = "ignores-case = true\n";
            let both = "files = [{ path = \"DCIM/a.jpg\", size = 3 }, { path = \"DCIM/A.JPG\", size = 3 }]\n";

            for (path, reason) in [
                ("DCIM/c.jpg", "the second entry of `DCIM/c.jpg` has no file there"),
                ("DCIM", "the second entry of `DCIM` has no file there"),
            ] {
                assert_eq!(refusal(ignoring, files, path, "A.JPG"), reason);
            }
            for name in ["DCIM/A.JPG", "..", "", "a.jpg", "B.JPG", "a.jpeg"] {
                assert_eq!(
                    refusal(ignoring, files, "DCIM/a.jpg", name),
                    format!("`{name}` is not another case of the name of `DCIM/a.jpg`")
                );
            }
            assert_eq!(refusal(ignoring, both, "DCIM/a.jpg", "A.JPG"), "`A.JPG` beside `DCIM/a.jpg` is taken");
            assert_eq!(refusal("", files, "DCIM/a.jpg", "A.JPG"), "a second entry needs `ignores-case`");
            let twice =
                "second-entries = [{ path = \"a.jpg\", name = \"A.JPG\" }, { path = \"a.jpg\", name = \"A.JPG\" }]\n";
            assert_eq!(
                phone_refused(&format!("{ignoring}{INTERNAL}files = [{{ path = \"a.jpg\", size = 3 }}]\n{twice}")),
                "`A.JPG` beside `a.jpg` is taken"
            );
        }

        #[test]
        fn rejects_a_step_that_names_no_phone() {
            for kind in ["unplug", "plug", "unlock", "allow-access"] {
                let step = format!("[[case.step]]\ndo = \"{kind}\"\nphone = \"Other phone\"\n");
                assert!(matches!(
                    refused(&one_case(&format!("{PHONE}{step}"))),
                    CaseFileError::UnknownPhone { case, phone } if case == "one" && phone == "Other phone"
                ));
            }
        }

        #[test]
        fn rejects_a_zone_no_phone_has() {
            let step = |zone: &str| format!("[[case.step]]\ndo = \"open-zone\"\npanel = \"left\"\nzone = \"{zone}\"\n");
            let state = |state: &str| format!("[[case.phone]]\nname = \"My phone\"\nstate = \"{state}\"\n");
            let busy = format!("{}{INTERNAL}", state("busy"));
            for (phone, zone) in [
                (PHONE, "My phone — Card"),
                (PHONE, "My phone"),
                (&busy, "My phone — Internal"),
                (&state("charging"), "Other phone"),
            ] {
                let error = refused(&one_case(&format!("{phone}{}", step(zone))));
                assert!(matches!(&error, CaseFileError::UnknownZone { zone: named, .. } if named == zone), "{error}");
            }
            for zone in ["My phone", "My phone — Card"] {
                let after = format!("[case.expect]\nphone = [{{ zone = \"{zone}\", path = \"a\", absent = true }}]\n");
                let error = refused(&one_case(PHONE).replace(EMPTY_EXPECT, &after));
                assert!(matches!(&error, CaseFileError::UnknownZone { zone: named, .. } if named == zone), "{error}");
            }
        }

        /// The reason a case with this body is refused for as a disk.
        fn disk_refused(body: &str) -> String {
            match refused(&one_case(body)) {
                CaseFileError::BadDisk { case, reason, .. } if case == "one" => reason,
                other => unreachable!("{other}"),
            }
        }

        const FOLDERS: &str = "[[case.dir]]\npath = \"home/c/CARD\"\n[[case.dir]]\npath = \"home/c/CARD 1\"\n";
        const CARD: &str = "[[case.disk]]\nname = \"CARD\"\nkind = \"removable\"\nroot = \"c/CARD\"\n";
        const SCANS: &str = "[[case.disk]]\nname = \"SCANS\"\nkind = \"removable\"\n";

        #[test]
        fn rejects_a_disk_whose_root_climbs_out() {
            for root in ["../x", "/c/CARD", "c/../CARD", "c//CARD", ""] {
                let body =
                    format!("{FOLDERS}[[case.disk]]\nname = \"CARD\"\nkind = \"removable\"\nroot = \"{root}\"\n");
                assert_eq!(disk_refused(&body), format!("`{root}` is not a relative path of plain names"), "{root}");
            }
        }

        #[test]
        fn rejects_a_disk_whose_root_is_no_folder_of_the_case() {
            let body = format!("{FOLDERS}{}", CARD.replace("c/CARD", "c/OTHER"));
            assert_eq!(disk_refused(&body), "the root `c/OTHER` is no folder of the case");
        }

        #[test]
        fn rejects_a_disk_inside_another() {
            let inside = "[[case.disk]]\nname = \"IN\"\nkind = \"removable\"\nroot = \"c/CARD/in\"\n";
            let body = format!("{FOLDERS}[[case.dir]]\npath = \"home/c/CARD/in\"\n{CARD}{inside}");
            assert_eq!(disk_refused(&body), "the root `c/CARD/in` is inside the root `c/CARD`");
            let same = CARD.replace("CARD\"\nkind", "COPY\"\nkind");
            assert_eq!(disk_refused(&format!("{FOLDERS}{CARD}{same}")), "two disks have the root `c/CARD`");
        }

        #[test]
        fn rejects_two_disks_of_one_name_and_one_last_part() {
            let folders = "[[case.dir]]\npath = \"home/a/CARD\"\n[[case.dir]]\npath = \"home/b/CARD\"\n";
            let one = CARD.replace("c/CARD", "a/CARD");
            let other = CARD.replace("c/CARD", "b/CARD");
            assert_eq!(
                disk_refused(&format!("{folders}{one}{other}")),
                "two disks named `CARD` have one last part of their roots, `CARD`"
            );
        }

        #[test]
        fn rejects_two_disks_of_one_name_when_one_is_not_mounted() {
            let body = format!("{FOLDERS}{CARD}[[case.disk]]\nname = \"CARD\"\nkind = \"removable\"\n");
            assert_eq!(disk_refused(&body), "two disks named `CARD` are not both mounted");
        }

        #[test]
        fn rejects_two_disks_that_refuse_one_act() {
            let folders = "[[case.dir]]\npath = \"home/a/ONE\"\n[[case.dir]]\npath = \"home/b/TWO\"\n";
            let refusing = |name: &str, root: &str| {
                format!(
                    "[[case.disk]]\nname = \"{name}\"\nkind = \"removable\"\nroot = \"{root}\"\nrefuses = {{ eject = \"in-use\" }}\n"
                )
            };
            let body = format!("{folders}{}{}", refusing("ONE", "a/ONE"), refusing("TWO", "b/TWO"));
            assert_eq!(disk_refused(&body), "two disks refuse the act `eject`");
        }

        #[test]
        fn rejects_space_of_a_disk_that_is_not_mounted() {
            let spaced = format!("{SCANS}space = {{ free = 1, total = 2 }}\n");
            assert_eq!(disk_refused(&spaced), "a disk that is not mounted has no space");
            let read_only = format!("{SCANS}read-only = true\n");
            assert_eq!(disk_refused(&read_only), "a disk that is not mounted is not read only");
        }

        #[test]
        fn rejects_more_free_than_there_is() {
            let body = format!("{FOLDERS}{CARD}space = {{ free = 3, total = 2 }}\n");
            assert_eq!(disk_refused(&body), "`free` is more than `total`");
        }

        #[test]
        fn rejects_a_disk_without_a_name_or_with_a_slash() {
            for name in ["", "a/b"] {
                let body =
                    format!("{FOLDERS}[[case.disk]]\nname = \"{name}\"\nkind = \"removable\"\nroot = \"c/CARD\"\n");
                assert_eq!(disk_refused(&body), format!("`{name}` is not a plain name"), "{name}");
            }
        }

        #[test]
        fn rejects_a_step_that_names_no_disk() {
            for kind in ["unplug-disk", "plug-disk"] {
                let step = format!("[[case.step]]\ndo = \"{kind}\"\ndisk = \"OTHER\"\n");
                assert!(matches!(
                    refused(&one_case(&format!("{FOLDERS}{CARD}{step}"))),
                    CaseFileError::UnknownDisk { case, disk } if case == "one" && disk == "OTHER"
                ));
            }
        }

        #[test]
        fn rejects_a_step_that_names_a_label_two_disks_have() {
            let twice = CARD.replace("c/CARD", "c/CARD 1");
            let step = "[[case.step]]\ndo = \"unplug-disk\"\ndisk = \"CARD\"\n";
            assert_eq!(disk_refused(&format!("{FOLDERS}{CARD}{twice}{step}")), "two disks are named `CARD`");
        }

        #[test]
        fn rejects_an_act_on_a_zone_no_disk_has() {
            let act = |zone: &str| {
                format!("[[case.step]]\ndo = \"zone-act\"\npanel = \"left\"\nzone = \"{zone}\"\nact = \"eject\"\n")
            };
            for step in [act("OTHER"), act("CARD 1")] {
                let error = refused(&one_case(&format!("{FOLDERS}{CARD}{step}")));
                assert!(matches!(&error, CaseFileError::UnknownZone { .. }), "{error}");
                assert!(error.to_string().contains("nothing has the zone"), "{error}");
            }
            let open = "[[case.step]]\ndo = \"open-zone\"\npanel = \"left\"\nzone = \"OTHER\"\n";
            assert!(matches!(refused(&one_case(&format!("{FOLDERS}{CARD}{open}"))), CaseFileError::UnknownZone { .. }));
        }

        #[test]
        fn rejects_a_mount_of_a_disk_without_a_root() {
            let steps = [
                "[[case.step]]\ndo = \"zone-act\"\npanel = \"left\"\nzone = \"SCANS\"\nact = \"mount\"\n",
                "[[case.step]]\ndo = \"plug-disk\"\ndisk = \"SCANS\"\n",
                "[[case.step]]\ndo = \"unplug-disk\"\ndisk = \"SCANS\"\n",
            ];
            for step in steps {
                assert_eq!(
                    disk_refused(&format!("{SCANS}{step}")),
                    "a disk without a root is never mounted or plugged by a step"
                );
            }
        }

        #[test]
        fn rejects_a_phones_expectation_that_says_two_things() {
            let expecting = |said: &str| {
                let after =
                    format!("[case.expect]\nphone = [{{ zone = \"My phone — Internal\", path = \"a.jpg\"{said} }}]\n");
                refused(&one_case(PHONE).replace(EMPTY_EXPECT, &after))
            };
            for said in
                [", size = 1, absent = true", ", text = \"a\", size = 1", ", folder = false", ", absent = false"]
            {
                assert!(
                    matches!(expecting(said), CaseFileError::ExpectationShape { path, .. } if path == "a.jpg"),
                    "{said}"
                );
            }
            assert!(matches!(expecting(""), CaseFileError::NothingToCheck { path, .. } if path == "a.jpg"));
        }

        #[test]
        fn rejects_a_phones_expectation_whose_path_climbs_out() {
            let after =
                "[case.expect]\nphone = [{ zone = \"My phone — Internal\", path = \"../a.jpg\", absent = true }]\n";
            let error = refused(&one_case(PHONE).replace(EMPTY_EXPECT, after));
            assert!(matches!(&error, CaseFileError::BadPhone { reason, .. } if reason.contains("../a.jpg")), "{error}");
        }

        #[test]
        fn rejects_an_unknown_ability() {
            let error = refused(&one_case(&format!("[[case.phone]]\nname = \"P\"\nwithout = [\"fly\"]\n{INTERNAL}")));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("fly")), "{error}");
        }

        #[test]
        fn rejects_bytes_before_an_answer_that_cannot_be_read() {
            let fail = "fail = { malformed = { on = \"list\", after = 3 } }\n";
            let error = refused(&one_case(&format!("[[case.phone]]\nname = \"P\"\n{fail}{INTERNAL}")));
            assert!(matches!(&error, CaseFileError::Parse { message, .. } if message.contains("after")), "{error}");
        }
    }

    mod positive {
        use super::super::*;
        use commander_testing::{FixtureTree, Node};

        const KEY_AND_SETTING: &str = r#"
feature = "demo"

[[case]]
name = "one"
kind = "positive"
[[case.step]]
do = "key"
panel = "left"
key = "F6"
modifiers = ["shift", "command"]
[[case.step]]
do = "key"
panel = "right"
key = "Tab"
[[case.step]]
do = "setting"
key = "hotkeys.preset"
value = "mac"
[[case.step]]
do = "setting"
key = "demo.flag"
value = true
[case.expect]
"#;

        #[test]
        fn a_key_step_reads_its_modifiers() {
            let case_file = CaseFile::parse("demo", KEY_AND_SETTING).unwrap();
            assert_eq!(
                case_file.cases[0].steps[..2],
                [
                    Step::Key {
                        panel: Side::Left,
                        key: "F6".to_owned(),
                        modifiers: vec![Modifier::Shift, Modifier::Command]
                    },
                    Step::Key { panel: Side::Right, key: "Tab".to_owned(), modifiers: Vec::new() },
                ]
            );
        }

        #[test]
        fn a_setting_step_reads_its_value() {
            let case_file = CaseFile::parse("demo", KEY_AND_SETTING).unwrap();
            assert_eq!(
                case_file.cases[0].steps[2..],
                [
                    Step::Setting { key: "hotkeys.preset".to_owned(), value: SettingValue::Text("mac".to_owned()) },
                    Step::Setting { key: "demo.flag".to_owned(), value: SettingValue::Toggle(true) },
                ]
            );
        }

        #[test]
        fn reads_a_hex_content() {
            assert_eq!(hex_bytes("ff fe 61 0a"), Some(vec![0xff, 0xfe, 0x61, 0x0a]));
            assert_eq!(hex_bytes("FF0a"), Some(vec![0xff, 0x0a]));
            assert_eq!(hex_bytes("f f"), None);
            assert_eq!(hex_bytes("+1"), None);
            assert_eq!(hex_bytes(""), Some(Vec::new()));
        }

        #[test]
        fn view_is_read() {
            let text = "feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n\
                        [[case.step]]\ndo = \"view\"\npanel = \"left\"\nname = \"a.txt\"\n\
                        [case.expect]\nviewer = { name = \"a.txt\", mode = \"text\", modes = [\"text\", \"hex\"], notes = [], \
                        at = 1, of = 2 }\nquick-view = { closed = true }\n";

            let case = CaseFile::parse("demo", text).unwrap().cases.remove(0);

            assert_eq!(case.steps, [Step::View { panel: Side::Left, name: "a.txt".to_owned() }]);
            let viewer = case.expect.viewer.unwrap();
            assert_eq!((viewer.name.as_deref(), viewer.mode.as_deref()), (Some("a.txt"), Some("text")));
            assert_eq!(viewer.modes, Some(vec!["text".to_owned(), "hex".to_owned()]));
            assert_eq!((viewer.notes, viewer.at, viewer.of), (Some(Vec::new()), Some(1), Some(2)));
            assert_eq!(case.expect.quick_view.unwrap().closed, Some(true));
        }

        #[test]
        fn every_case_file_of_the_repository_is_valid() {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sandboxes");
            let features = CaseFile::features(&folder).unwrap();
            assert_eq!(
                features,
                [
                    "android",
                    "commands",
                    "demo",
                    "file-operations",
                    "hotkeys",
                    "navigation",
                    "panels",
                    "select-by-mask",
                    "selection",
                    "sorting",
                    "viewer",
                    "volumes"
                ]
            );
            for feature in &features {
                CaseFile::read(&folder, feature).unwrap();
            }
        }

        // The design's example, its second case laid out in a folder of its own: two cases may not share `home/left`.
        const DESIGN_EXAMPLE: &str = r#"
feature = "demo"

[[case]]                                   # negative cases first
name = "a copy onto an existing file never replaces it without asking"
kind = "negative"
[[case.file]]
path = "home/left/report.txt"
text = "new"
[[case.file]]
path = "home/right/report.txt"
text = "old"
[case.expect]
after = [{ path = "home/right/report.txt", text = "old" }]

[[case]]
name = "a folder is copied with its contents"
kind = "positive"
[[case.dir]]
path = "home/pictures/photos"
[[case.file]]
path = "home/pictures/photos/a.jpg"
size = 2048
[case.expect]
after = [{ path = "home/right/photos/a.jpg", size = 2048 }]
"#;

        fn spec(path: &str) -> FileSpec {
            FileSpec { path: path.to_owned(), text: None, size: None, hex: None, mode: None, age: None, locked: None }
        }

        fn expected(path: &str) -> Expected {
            Expected {
                path: path.to_owned(),
                text: None,
                size: None,
                folder: None,
                link: None,
                absent: None,
                mode: None,
                locked: None,
            }
        }

        #[test]
        fn reads_the_design_example() {
            let file = CaseFile::parse("demo", DESIGN_EXAMPLE).unwrap();

            let first = Case {
                name: "a copy onto an existing file never replaces it without asking".to_owned(),
                kind: CaseKind::Negative,
                dirs: vec![],
                files: vec![
                    FileSpec { text: Some("new".to_owned()), ..spec("home/left/report.txt") },
                    FileSpec { text: Some("old".to_owned()), ..spec("home/right/report.txt") },
                ],
                links: vec![],
                volume: None,
                fifos: vec![],
                phones: vec![],
                disks: vec![],
                steps: vec![],
                expect: Expect {
                    viewer: None,
                    quick_view: None,
                    after: vec![Expected { text: Some("old".to_owned()), ..expected("home/right/report.txt") }],
                    phone: vec![],
                },
            };
            let second = Case {
                name: "a folder is copied with its contents".to_owned(),
                kind: CaseKind::Positive,
                dirs: vec![DirSpec { path: "home/pictures/photos".to_owned(), mode: None, age: None }],
                files: vec![FileSpec { size: Some(2048), ..spec("home/pictures/photos/a.jpg") }],
                links: vec![],
                volume: None,
                fifos: vec![],
                phones: vec![],
                disks: vec![],
                steps: vec![],
                expect: Expect {
                    viewer: None,
                    quick_view: None,
                    after: vec![Expected { size: Some(2048), ..expected("home/right/photos/a.jpg") }],
                    phone: vec![],
                },
            };
            assert_eq!(file, CaseFile { feature: "demo".to_owned(), cases: vec![first, second] });
        }

        #[test]
        fn reads_a_volume() {
            let body = "[case.volume]\nfile-system = \"msdos\"\ncase-sensitive = false\nname-max = 255\nfile-size-bits = 32\nread-only = true\ntrash = false\n";
            let text =
                format!("feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}[case.expect]\n");
            let file = CaseFile::parse("demo", &text).unwrap();
            let volume = VolumeSpec {
                file_system: Some("msdos".to_owned()),
                case_sensitive: Some(false),
                name_max: Some(255),
                file_size_bits: Some(32),
                read_only: Some(true),
                trash: Some(false),
            };
            assert_eq!(file.cases[0].volume, Some(volume));

            let empty = text.replace(body, "[case.volume]\n");
            assert_eq!(CaseFile::parse("demo", &empty).unwrap().cases[0].volume, Some(VolumeSpec::default()));
            let none = text.replace(body, "");
            assert_eq!(CaseFile::parse("demo", &none).unwrap().cases[0].volume, None);
        }

        #[test]
        fn reads_a_locked_file_and_a_fifo() {
            let body = "[[case.file]]\npath = \"home/a\"\nlocked = true\n[[case.fifo]]\npath = \"home/pipe\"\n";
            let text =
                format!("feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n{body}[case.expect]\n");
            let case = CaseFile::parse("demo", &text).unwrap().cases.remove(0);
            assert_eq!(case.files, vec![FileSpec { locked: Some(true), ..spec("home/a") }]);
            assert_eq!(case.fifos, vec![FifoSpec { path: "home/pipe".to_owned() }]);
        }

        #[test]
        fn reads_mode_and_locked_in_expect() {
            let after = "[[case.expect.after]]\npath = \"home/a\"\nmode = 0o644\n[[case.expect.after]]\npath = \"home/b\"\nlocked = false\n";
            let text =
                format!("feature = \"demo\"\n[[case]]\nname = \"one\"\nkind = \"positive\"\n[case.expect]\n{after}");
            let case = CaseFile::parse("demo", &text).unwrap().cases.remove(0);
            assert_eq!(
                case.expect.after,
                vec![
                    Expected { mode: Some(0o644), ..expected("home/a") },
                    Expected { locked: Some(false), ..expected("home/b") },
                ]
            );
        }

        #[test]
        fn reads_an_age_in_each_unit() {
            use crate::case_path::age_seconds;
            for (age, seconds) in [("90s", 90), ("2m", 120), ("3h", 10_800), ("3d", 259_200)] {
                assert_eq!(age_seconds(age), Some(seconds));
            }
            let text = "feature = \"demo\"\n[[case]]\nname = \"a\"\nkind = \"positive\"\n[[case.file]]\npath = \"home/a\"\nage = \"3d\"\nmode = 0o000\n[case.expect]\n";
            let file = CaseFile::parse("demo", text).unwrap();
            assert_eq!(file.cases[0].files[0].age.as_deref(), Some("3d"));
            assert_eq!(file.cases[0].files[0].mode, Some(0));
        }

        #[test]
        fn lists_the_features_of_a_folder_sorted() {
            let tree = FixtureTree::build(&[
                Node::File("panels.toml", 0),
                Node::File("demo.toml", 0),
                Node::File("notes.md", 0),
                Node::File("golden/x.toml", 0),
            ])
            .unwrap();

            assert_eq!(CaseFile::features(tree.root()).unwrap(), ["demo", "panels"]);
        }

        #[test]
        fn a_dangling_link_inside_is_accepted() {
            let text = "feature = \"demo\"\n[[case]]\nname = \"a\"\nkind = \"positive\"\n[[case.link]]\npath = \"home/l\"\ntarget = \"missing\"\n[case.expect]\nafter = [{ path = \"home/l\", link = \"missing\" }, { path = \"home/.Trash\", folder = true }]\n";
            let file = CaseFile::parse("demo", text).unwrap();
            assert_eq!(file.cases[0].links[0].target, "missing");
        }

        #[test]
        fn one_case_may_name_a_folder_and_its_child() {
            let body = "[[case.dir]]\npath = \"home/a\"\n[[case.file]]\npath = \"home/a/b\"\n[[case.file]]\npath = \"home/a/c\"\n";
            let text =
                format!("feature = \"demo\"\n[[case]]\nname = \"a\"\nkind = \"positive\"\n{body}[case.expect]\n");
            assert!(CaseFile::parse("demo", &text).is_ok());
        }

        #[test]
        fn reads_every_step() {
            let text = r#"
feature = "demo"
[[case]]
name = "a"
kind = "positive"
[[case.step]]
do = "open"
panel = "left"
name = "docs"
[[case.step]]
do = "parent"
panel = "left"
[[case.step]]
do = "cursor"
panel = "right"
name = "a.txt"
[[case.step]]
do = "select"
panel = "left"
names = [".."]
[[case.step]]
do = "activate"
panel = "right"
[[case.step]]
do = "run"
panel = "left"
action = "demo.hello"
[[case.step]]
do = "answer"
answer = "confirm"
for-all = true
values = { name = "albums", open = true }
[case.expect]
"#;
            let steps = CaseFile::parse("demo", text).unwrap().cases[0].steps.clone();
            assert_eq!(
                steps,
                vec![
                    Step::Open { panel: Side::Left, name: "docs".to_owned() },
                    Step::Parent { panel: Side::Left },
                    Step::Cursor { panel: Side::Right, name: "a.txt".to_owned() },
                    Step::Select { panel: Side::Left, names: vec!["..".to_owned()] },
                    Step::Activate { panel: Side::Right },
                    Step::Run { panel: Side::Left, action: "demo.hello".to_owned() },
                    Step::Answer {
                        answer: "confirm".to_owned(),
                        for_all: true,
                        values: BTreeMap::from([
                            ("name".to_owned(), CaseValue::Text("albums".to_owned())),
                            ("open".to_owned(), CaseValue::Check(true)),
                        ]),
                    },
                ]
            );
        }

        const KEY_EDITOR_STEPS: &str = r#"
[[case.step]]
do = "bind"
chord = { key = "k", modifiers = ["control", "command"] }
command = "file-operations.make-folder"
[[case.step]]
do = "unbind"
chord = { key = "F8", modifiers = [] }
[[case.step]]
do = "reset-keys"
"#;

        fn key_editor_steps() -> Vec<Step> {
            let text = format!(
                "feature = \"demo\"\n[[case]]\nname = \"a\"\nkind = \"positive\"\n{KEY_EDITOR_STEPS}[case.expect]\n"
            );
            CaseFile::parse("demo", &text).unwrap().cases[0].steps.clone()
        }

        #[test]
        fn a_bind_step_reads_its_chord_and_command() {
            let chord = KeyChord::new("k", &[Modifier::Control, Modifier::Command]).unwrap();
            let expected = Step::Bind { chord, command: "file-operations.make-folder".to_owned() };
            assert_eq!(key_editor_steps()[0], expected);
        }

        #[test]
        fn an_unbind_step_reads_its_chord() {
            assert_eq!(key_editor_steps()[1], Step::Unbind { chord: KeyChord::new("F8", &[]).unwrap() });
        }

        #[test]
        fn a_reset_keys_step_has_no_field() {
            assert_eq!(key_editor_steps()[2], Step::ResetKeys {});
        }

        #[test]
        fn reads_the_mask_steps() {
            let body = "[[case.step]]\ndo = \"select-by-mask\"\npanel = \"left\"\n\
                        [[case.step]]\ndo = \"unselect-by-mask\"\npanel = \"right\"\n";
            let text =
                format!("feature = \"demo\"\n[[case]]\nname = \"a\"\nkind = \"positive\"\n{body}[case.expect]\n");
            let steps = CaseFile::parse("demo", &text).unwrap().cases[0].steps.clone();
            assert_eq!(steps, [Step::SelectByMask { panel: Side::Left }, Step::UnselectByMask { panel: Side::Right }]);
        }

        fn steps_of(body: &str) -> Vec<Step> {
            let text =
                format!("feature = \"demo\"\n[[case]]\nname = \"a\"\nkind = \"positive\"\n{body}[case.expect]\n");
            CaseFile::parse("demo", &text).unwrap().cases[0].steps.clone()
        }

        #[test]
        fn reads_save_command_with_its_defaults() {
            let steps = steps_of(
                "[[case.step]]\ndo = \"save-command\"\nname = \"Write\"\nprogram = \"{sandbox}/home/c1/bin/w.sh\"\n",
            );
            let expected = Step::SaveCommand {
                name: "Write".to_owned(),
                program: "{sandbox}/home/c1/bin/w.sh".to_owned(),
                args: Vec::new(),
                folder: "active-folder".to_owned(),
                output: "hidden".to_owned(),
                group: None,
            };
            assert_eq!(steps, [expected]);
        }

        #[test]
        fn reads_run_command() {
            let steps = steps_of("[[case.step]]\ndo = \"run-command\"\npanel = \"left\"\nname = \"Write\"\n");
            assert_eq!(steps, [Step::RunCommand { panel: Side::Left, name: "Write".to_owned() }]);
        }

        #[test]
        fn the_filter_and_quick_search_steps_are_read() {
            let steps = steps_of(
                "[[case.step]]\ndo = \"filter\"\npanel = \"left\"\ntext = \"rep\"\n\
                 [[case.step]]\ndo = \"quick-search\"\npanel = \"right\"\ntext = \"re\"\n",
            );
            assert_eq!(
                steps,
                [
                    Step::Filter { panel: Side::Left, text: "rep".to_owned() },
                    Step::QuickSearch { panel: Side::Right, text: "re".to_owned() },
                ]
            );
        }

        #[test]
        fn a_pick_step_is_read_with_other_false_by_default() {
            let steps = steps_of(
                "[[case.step]]\ndo = \"pick\"\nlabel = \"Home\"\n\
                 [[case.step]]\ndo = \"pick\"\nlabel = \"Work\"\nother = true\n",
            );
            assert_eq!(
                steps,
                [
                    Step::Pick { label: "Home".to_owned(), other: false },
                    Step::Pick { label: "Work".to_owned(), other: true },
                ]
            );
        }

        #[test]
        fn reads_a_command_step() {
            let steps = steps_of("[[case.step]]\ndo = \"command\"\npanel = \"left\"\ncommand = \"compare-panels\"\n");
            assert_eq!(steps, [Step::Command { panel: Side::Left, command: "compare-panels".to_owned() }]);
        }

        #[test]
        fn reads_an_answer_with_values() {
            let body = "[[case.step]]\ndo = \"answer\"\nanswer = \"cancel\"\n";
            let text =
                format!("feature = \"demo\"\n[[case]]\nname = \"a\"\nkind = \"positive\"\n{body}[case.expect]\n");
            let steps = CaseFile::parse("demo", &text).unwrap().cases[0].steps.clone();
            assert_eq!(steps, [Step::Answer { answer: "cancel".to_owned(), for_all: false, values: BTreeMap::new() }]);
        }

        fn case_of(body: &str, expect: &str) -> Case {
            let text = format!(
                "feature = \"demo\"\n[[case]]\nname = \"a\"\nkind = \"positive\"\n{body}[case.expect]\n{expect}"
            );
            CaseFile::parse("demo", &text).unwrap().cases.remove(0)
        }

        #[test]
        fn reads_a_phone_with_its_storages_and_its_fault() {
            use crate::phone_spec::{PhoneAbility, PhoneAct, PhoneFail, PhoneFileSpec, SecondEntrySpec, StorageSpec};

            let body = r#"
[[case.phone]]
name = "My phone"
without = ["rename", "partial-reads"]
drops-dates = true
ignores-case = true
fail = { unplug = { on = "send", after = 4096 } }
[[case.phone.storage]]
name = "Internal"
free = 1000
folders = ["Pictures"]
files = [{ path = "DCIM/a.jpg", size = 3 }]
second-entries = [{ path = "DCIM/a.jpg", name = "A.JPG" }]
[[case.phone.storage]]
name = "Card"
[[case.phone]]
name = "Other phone"
state = "locked"
fail = { malformed = { on = "list" } }
"#;
            let phones = case_of(body, "").phones;

            let internal = StorageSpec {
                name: "Internal".to_owned(),
                free: Some(1000),
                folders: vec!["Pictures".to_owned()],
                files: vec![PhoneFileSpec { path: "DCIM/a.jpg".to_owned(), size: 3 }],
                second_entries: vec![SecondEntrySpec { path: "DCIM/a.jpg".to_owned(), name: "A.JPG".to_owned() }],
            };
            let card = StorageSpec {
                name: "Card".to_owned(),
                free: None,
                folders: vec![],
                files: vec![],
                second_entries: vec![],
            };
            let mine = PhoneSpec {
                name: "My phone".to_owned(),
                without: vec![PhoneAbility::Rename, PhoneAbility::PartialReads],
                state: None,
                drops_dates: true,
                ignores_case: true,
                fail: Some(PhoneFail::Unplug { on: PhoneAct::Send, after: 4096 }),
                storages: vec![internal, card],
            };
            let other = PhoneSpec {
                name: "Other phone".to_owned(),
                without: vec![],
                state: Some(crate::phone_spec::PhoneState::Locked),
                drops_dates: false,
                ignores_case: false,
                fail: Some(PhoneFail::Malformed { on: PhoneAct::List }),
                storages: vec![],
            };
            assert_eq!(phones, [mine, other]);
        }

        #[test]
        fn two_files_of_one_path_are_two_objects() {
            let files = "files = [{ path = \"DCIM/a.jpg\", size = 3 }, { path = \"DCIM/a.jpg\", size = 5 }]\n";
            let case = case_of(
                &format!("[[case.phone]]\nname = \"P\"\n[[case.phone.storage]]\nname = \"Internal\"\n{files}"),
                "",
            );
            let sizes: Vec<u64> = case.phones[0].storages[0].files.iter().map(|file| file.size).collect();
            assert_eq!(sizes, [3, 5]);
        }

        #[test]
        fn reads_a_disk_with_its_refusals() {
            use crate::disk_spec::{DiskAct, DiskKind, DiskRefusal, SpaceSpec};

            let body = r#"
[[case.dir]]
path = "home/c/CARD"
[[case.disk]]
name = "CARD"
kind = "removable"
root = "c/CARD"
device = "one"
read-only = true
space = { free = 5, total = 10 }
refuses = { eject = "in-use-by", unmount = "no-answer" }
[[case.disk]]
name = "SCANS"
kind = "disk-image"
device = "one"
[[case.step]]
do = "zone-act"
panel = "left"
zone = "CARD"
act = "eject"
[[case.step]]
do = "unplug-disk"
disk = "CARD"
[[case.step]]
do = "plug-disk"
disk = "CARD"
"#;
            let case = case_of(body, "");

            let card = DiskSpec {
                name: "CARD".to_owned(),
                kind: DiskKind::Removable,
                root: Some("c/CARD".to_owned()),
                device: Some("one".to_owned()),
                read_only: true,
                space: Some(SpaceSpec { free: 5, total: 10 }),
                refuses: [(DiskAct::Eject, DiskRefusal::InUseBy), (DiskAct::Unmount, DiskRefusal::NoAnswer)].into(),
            };
            let scans = DiskSpec {
                name: "SCANS".to_owned(),
                kind: DiskKind::DiskImage,
                root: None,
                device: Some("one".to_owned()),
                read_only: false,
                space: None,
                refuses: BTreeMap::new(),
            };
            assert_eq!(case.disks, [card, scans]);
            assert_eq!(
                case.steps,
                [
                    Step::ZoneAct { panel: Side::Left, zone: "CARD".to_owned(), act: DiskAct::Eject },
                    Step::UnplugDisk { disk: "CARD".to_owned() },
                    Step::PlugDisk { disk: "CARD".to_owned() },
                ]
            );
        }

        #[test]
        fn two_disks_of_one_name_have_zones_of_their_own() {
            let body = r#"
[[case.dir]]
path = "home/p/CARD"
[[case.dir]]
path = "home/p/CARD 1"
[[case.disk]]
name = "CARD"
kind = "removable"
root = "p/CARD"
[[case.disk]]
name = "CARD"
kind = "removable"
root = "p/CARD 1"
[[case.disk]]
name = "SCANS"
kind = "removable"
[[case.step]]
do = "open-zone"
panel = "left"
zone = "CARD"
[[case.step]]
do = "open-zone"
panel = "right"
zone = "CARD 1"
[[case.step]]
do = "open-zone"
panel = "right"
zone = "SCANS"
"#;
            let case = case_of(body, "");

            let zones: Vec<String> = case.disks.iter().map(|disk| disk.zone_in(&case.disks)).collect();
            assert_eq!(zones, ["CARD", "CARD 1", "SCANS"]);
        }

        #[test]
        fn reads_the_steps_and_the_expectations_of_phones() {
            let body = r#"
[[case.phone]]
name = "P"
state = "locked"
[[case.phone.storage]]
name = "Internal"
[[case.step]]
do = "open-zone"
panel = "right"
zone = "P"
[[case.step]]
do = "unlock"
phone = "P"
[[case.step]]
do = "open-zone"
panel = "left"
zone = "P — Internal"
[[case.step]]
do = "unplug"
phone = "P"
[[case.step]]
do = "plug"
phone = "P"
[[case.step]]
do = "allow-access"
phone = "P"
"#;
            let expect = "phone = [{ zone = \"P — Internal\", path = \"DCIM\", folder = true }]\n";
            let case = case_of(body, expect);

            let phone = || "P".to_owned();
            assert_eq!(
                case.steps,
                [
                    Step::OpenZone { panel: Side::Right, zone: phone() },
                    Step::Unlock { phone: phone() },
                    Step::OpenZone { panel: Side::Left, zone: "P — Internal".to_owned() },
                    Step::Unplug { phone: phone() },
                    Step::Plug { phone: phone() },
                    Step::AllowAccess { phone: phone() },
                ]
            );
            let expected = PhoneExpected {
                zone: "P — Internal".to_owned(),
                path: "DCIM".to_owned(),
                size: None,
                text: None,
                folder: Some(true),
                absent: None,
            };
            assert_eq!(case.expect.phone, [expected]);
        }
    }
}
