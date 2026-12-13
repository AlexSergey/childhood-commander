//! The phones of a case: simulated by the runner, never laid out on the disk.

use serde::{Deserialize, Serialize};

/// What joins a phone's name and its storage's in the name of a zone.
const JOINED: &str = " — ";

/// A phone the runner simulates.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PhoneSpec {
    /// The phone's name, unique in its case.
    pub name: String,
    /// What it cannot do.
    #[serde(default)]
    pub without: Vec<PhoneAbility>,
    /// How it shows itself at the start; ready when left out.
    pub state: Option<PhoneState>,
    /// A sent date is dropped, as the first phone does; without it one is kept, as the specification promises.
    #[serde(default)]
    pub drops_dates: bool,
    /// Its storage ignores case, its own check does not, as Android's.
    #[serde(default)]
    pub ignores_case: bool,
    /// What goes wrong, once.
    pub fail: Option<PhoneFail>,
    /// Its storages, in order.
    #[serde(default, rename = "storage")]
    pub storages: Vec<StorageSpec>,
}

impl PhoneSpec {
    /// The name of the zone of `storage`, once the phone is ready.
    pub fn zone_of(&self, storage: &StorageSpec) -> String {
        format!("{}{JOINED}{}", self.name, storage.name)
    }

    /// The storage whose zone is named `zone`.
    pub fn storage_of(&self, zone: &str) -> Option<&StorageSpec> {
        self.storages.iter().find(|storage| self.zone_of(storage) == zone)
    }

    /// Whether a step may name the zone `zone`: a storage's of a phone that is ready or becomes so, the phone's own of
    /// one that is not ready at the start.
    pub(crate) fn shows(&self, zone: &str) -> bool {
        let shows_storages = matches!(self.state, None | Some(PhoneState::Locked));
        (self.state.is_some() && self.name == zone) || (shows_storages && self.storage_of(zone).is_some())
    }
}

/// What a phone can do, for the `without` of a phone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhoneAbility {
    /// To rename.
    Rename,
    /// To move within itself.
    Move,
    /// To give a part of a file.
    PartialReads,
    /// To change a file in place.
    Edits,
    /// To say one property of an item.
    PropertyValues,
    /// To say the properties of a whole folder at once.
    PropertyList,
    /// To take a file.
    Send,
    /// To delete.
    Delete,
}

/// Why a phone is not ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhoneState {
    /// The access to its files is not allowed yet.
    Locked,
    /// It only charges.
    Charging,
    /// Another program holds it.
    Busy,
}

/// What goes wrong with a phone, once: `fail = { unplug = { on = "send", after = 4096 } }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum PhoneFail {
    /// Its cable comes out.
    Unplug {
        /// At the next one.
        on: PhoneAct,
        /// How many bytes pass first.
        #[serde(default)]
        after: u64,
    },
    /// Its answer cannot be read.
    Malformed {
        /// At the next one.
        on: PhoneAct,
    },
}

impl PhoneFail {
    /// The act it waits for.
    pub fn on(self) -> PhoneAct {
        match self {
            PhoneFail::Unplug { on, .. } | PhoneFail::Malformed { on } => on,
        }
    }
}

/// An act of the phone, as it goes over the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PhoneAct {
    /// `GetObjectHandles`.
    List,
    /// `GetPartialObject64`.
    Read,
    /// `SendObject`.
    Send,
    /// `DeleteObject`.
    Delete,
    /// `SetPropertyValue`.
    Rename,
    /// `MoveObject`.
    Move,
}

/// A storage of a phone.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct StorageSpec {
    /// The storage's name, unique in its phone.
    pub name: String,
    /// The free bytes; 1 000 000 000 when left out.
    pub free: Option<u64>,
    /// The folders to make; a folder above a file needs no line.
    #[serde(default)]
    pub folders: Vec<String>,
    /// The files.
    #[serde(default)]
    pub files: Vec<PhoneFileSpec>,
    /// The second entries of files.
    #[serde(default)]
    pub second_entries: Vec<SecondEntrySpec>,
}

/// A file on a phone, its bytes made up by the simulated phone. One path twice: two objects of one name.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PhoneFileSpec {
    /// The path in the storage.
    pub path: String,
    /// The size in bytes.
    pub size: u64,
}

/// `name` beside `path`, in the same folder: a second entry of that one file, as another case of a name leaves it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct SecondEntrySpec {
    /// A file of the storage.
    pub path: String,
    /// The same name in another case.
    pub name: String,
}

/// One expectation on a phone: exactly one of size, text, folder and absent.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct PhoneExpected {
    /// The zone of one of its storages.
    pub zone: String,
    /// The path in the storage.
    pub path: String,
    /// A file of this size.
    pub size: Option<u64>,
    /// A file with this content.
    pub text: Option<String>,
    /// A folder; only `true` says something.
    pub folder: Option<bool>,
    /// Nothing there; only `true` says something.
    pub absent: Option<bool>,
}
