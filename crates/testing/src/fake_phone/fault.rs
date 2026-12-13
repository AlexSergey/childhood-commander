//! What a test takes away from a phone and what it makes go wrong.

use std::sync::Weak;

use commander_core::CancelToken;

use super::FakePhone;
use crate::gate::Gate;

/// What a phone can do, each one or more of the operations it says it supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ability {
    /// `SetPropertyValue`.
    Rename,
    /// `MoveObject`.
    Move,
    /// `GetPartialObject64`.
    PartialReads,
    /// `BeginEditObject`, `SendPartialObject`, `TruncateObject` and `EndEditObject`.
    Edits,
    /// `GetPropertyValue`.
    PropertyValues,
    /// `GetPropertyList`.
    PropertyList,
    /// `SendObjectInfo` and `SendObject`.
    Send,
    /// `DeleteObject`.
    Delete,
}

/// An operation of the protocol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhoneOperation {
    GetDeviceInfo,
    OpenSession,
    CloseSession,
    GetStorageIds,
    GetStorageInfo,
    GetObjectHandles,
    GetObjectInfo,
    GetObject,
    DeleteObject,
    SendObjectInfo,
    SendObject,
    MoveObject,
    GetPropertiesSupported,
    GetPropertyValue,
    SetPropertyValue,
    GetPropertyList,
    GetPartialObject64,
    SendPartialObject,
    TruncateObject,
    BeginEditObject,
    EndEditObject,
    /// One the fake does not know, by its code.
    Other(u16),
}

impl PhoneOperation {
    /// Every one the fake knows, in the order the device info says them.
    pub(super) const KNOWN: [Self; 21] = [
        Self::GetDeviceInfo,
        Self::OpenSession,
        Self::CloseSession,
        Self::GetStorageIds,
        Self::GetStorageInfo,
        Self::GetObjectHandles,
        Self::GetObjectInfo,
        Self::GetObject,
        Self::DeleteObject,
        Self::SendObjectInfo,
        Self::SendObject,
        Self::MoveObject,
        Self::GetPropertiesSupported,
        Self::GetPropertyValue,
        Self::SetPropertyValue,
        Self::GetPropertyList,
        Self::GetPartialObject64,
        Self::SendPartialObject,
        Self::TruncateObject,
        Self::BeginEditObject,
        Self::EndEditObject,
    ];

    /// The protocol's number.
    pub fn code(self) -> u16 {
        match self {
            Self::GetDeviceInfo => 0x1001,
            Self::OpenSession => 0x1002,
            Self::CloseSession => 0x1003,
            Self::GetStorageIds => 0x1004,
            Self::GetStorageInfo => 0x1005,
            Self::GetObjectHandles => 0x1007,
            Self::GetObjectInfo => 0x1008,
            Self::GetObject => 0x1009,
            Self::DeleteObject => 0x100B,
            Self::SendObjectInfo => 0x100C,
            Self::SendObject => 0x100D,
            Self::MoveObject => 0x1019,
            Self::GetPropertiesSupported => 0x9801,
            Self::GetPropertyValue => 0x9803,
            Self::SetPropertyValue => 0x9804,
            Self::GetPropertyList => 0x9805,
            Self::GetPartialObject64 => 0x95C1,
            Self::SendPartialObject => 0x95C2,
            Self::TruncateObject => 0x95C3,
            Self::BeginEditObject => 0x95C4,
            Self::EndEditObject => 0x95C5,
            Self::Other(code) => code,
        }
    }

    pub(super) fn of(code: u16) -> Self {
        Self::KNOWN.into_iter().find(|known| known.code() == code).unwrap_or(Self::Other(code))
    }

    /// Whether the host sends data after the command.
    pub(super) fn takes_data(self) -> bool {
        matches!(self, Self::SendObjectInfo | Self::SendObject | Self::SetPropertyValue | Self::SendPartialObject)
    }

    /// Whether the phone sends data before its response.
    pub(super) fn gives_data(self) -> bool {
        matches!(
            self,
            Self::GetDeviceInfo
                | Self::GetStorageIds
                | Self::GetStorageInfo
                | Self::GetObjectHandles
                | Self::GetObjectInfo
                | Self::GetObject
                | Self::GetPropertiesSupported
                | Self::GetPropertyValue
                | Self::GetPropertyList
                | Self::GetPartialObject64
        )
    }

    /// Whether its data starts with the count of what follows.
    pub(super) fn gives_a_count(self) -> bool {
        matches!(
            self,
            Self::GetStorageIds | Self::GetObjectHandles | Self::GetPropertiesSupported | Self::GetPropertyList
        )
    }

    /// What a test takes away with it; `None` for what every phone does.
    pub(super) fn ability(self) -> Option<Ability> {
        match self {
            Self::SetPropertyValue => Some(Ability::Rename),
            Self::MoveObject => Some(Ability::Move),
            Self::GetPartialObject64 => Some(Ability::PartialReads),
            Self::BeginEditObject | Self::SendPartialObject | Self::TruncateObject | Self::EndEditObject => {
                Some(Ability::Edits)
            }
            Self::GetPropertyValue => Some(Ability::PropertyValues),
            Self::GetPropertyList => Some(Ability::PropertyList),
            Self::SendObjectInfo | Self::SendObject => Some(Ability::Send),
            Self::DeleteObject => Some(Ability::Delete),
            _ => None,
        }
    }
}

/// What goes wrong. The bytes are those of the data phase, its header not counted; more than there are means all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// After `bytes` of the data phase, either way, the phone is gone and the bus calls its watcher; with 0, or without
    /// a data phase, when the command came. The act is not done.
    UnplugAfter { operation: PhoneOperation, bytes: u64 },
    /// The act is done and nothing is answered, nor anything after it, until the next plug.
    Silent { operation: PhoneOperation },
    /// The data is taken, the act is not done, the response is `code`.
    Refuse { operation: PhoneOperation, code: u16 },
    /// The act is done. The data for the host says 4 more than comes, in its first count or else in its header; without
    /// such data the response has the next transaction's number.
    Malformed { operation: PhoneOperation },
    /// To the host: the data ends with a short packet after `bytes`, then "done". To the phone: the pipe halts after
    /// `bytes`, then `0x2007`, the object as after a cut send. Only for an operation with data.
    Ends { operation: PhoneOperation, bytes: u64 },
    /// The act is done; the data for the host has 4 bytes more than its count says, the container's length right. Only
    /// for an operation with data for the host.
    TrailingBytes { operation: PhoneOperation },
    /// At `SendObjectInfo`: the object is made as asked, the answer says these in place of the true ones.
    PutsElsewhere { storage: Option<u32>, parent: Option<u32>, handle: Option<u32> },
    /// From now on a send cut short leaves its object, with the bytes that came.
    KeepsPartial,
    /// From now on a cancel request is taken and nothing comes of it, until the link is dropped.
    NoCancel,
}

impl Fault {
    /// The operation it waits for; `None` when it holds from now on.
    pub(super) fn operation(&self) -> Option<PhoneOperation> {
        match self {
            Self::UnplugAfter { operation, .. }
            | Self::Silent { operation }
            | Self::Refuse { operation, .. }
            | Self::Malformed { operation }
            | Self::Ends { operation, .. }
            | Self::TrailingBytes { operation } => Some(*operation),
            Self::PutsElsewhere { .. } => Some(PhoneOperation::SendObjectInfo),
            Self::KeepsPartial | Self::NoCancel => None,
        }
    }

    /// Whether it can happen at its operation at all.
    pub(super) fn can_happen(&self) -> bool {
        match self {
            Self::Ends { operation, .. } => operation.takes_data() || operation.gives_data(),
            Self::TrailingBytes { operation } => operation.gives_data(),
            _ => true,
        }
    }
}

pub(super) type Act = Box<dyn FnOnce(&FakePhone) + Send>;

/// What waits for an operation.
pub(super) enum Cue {
    Fault(Fault),
    /// Weak: a gate the test let go of can not be opened any more, and nobody waits at it.
    Hold(Weak<Gate>),
    Cancel(u64, CancelToken),
    Slow(u32),
    Act(Act),
}

/// The cues of a phone, each with its operation and at which one from now it is due.
#[derive(Default)]
pub(super) struct Cues(Vec<(PhoneOperation, usize, Cue)>);

/// What the cues ask of the running operation.
#[derive(Default)]
pub(super) struct Cued {
    pub(super) fault: Option<Fault>,
    pub(super) gate: Option<Weak<Gate>>,
    pub(super) cancels: Vec<(u64, CancelToken)>,
    pub(super) polls: u32,
    /// One of the polls was asked.
    pub(super) slowed: bool,
}

impl Cued {
    /// What has not happened at `operation`, each in words.
    pub(super) fn unused(&self, operation: PhoneOperation) -> Vec<String> {
        let fault = self.fault.iter().map(|fault| format!("{fault:?} changed nothing"));
        let gate = self.gate.iter().map(|_| format!("hold_at {operation:?}: no answer came to the gate"));
        let cancels = self.cancels.iter().map(|(bytes, _)| format!("cancel_at {operation:?}: never {bytes} bytes"));
        let slow = (self.polls > 0 && !self.slowed).then(|| format!("slow_at {operation:?}: no answer was asked"));
        fault.chain(gate).chain(cancels).chain(slow).collect()
    }
}

impl Cues {
    pub(super) fn add(&mut self, operation: PhoneOperation, nth: usize, cue: Cue) {
        self.0.push((operation, nth, cue));
    }

    /// What still waits for its operation, each in words.
    pub(super) fn waiting(&self) -> Vec<String> {
        let words = |(operation, nth, cue): &(PhoneOperation, usize, Cue)| {
            let what = match cue {
                Cue::Fault(fault) => format!("{fault:?}"),
                Cue::Hold(_) => "hold_at".to_owned(),
                Cue::Cancel(bytes, _) => format!("cancel_at {bytes} bytes"),
                Cue::Slow(polls) => format!("slow_at {polls} polls"),
                Cue::Act(_) => "when".to_owned(),
            };
            format!("{what} still waits for {operation:?}, number {nth} from now")
        };
        self.0.iter().map(words).collect()
    }

    /// The test's acts due at this `operation`, asked once for each command and before `due`.
    pub(super) fn acts(&mut self, operation: PhoneOperation) -> Vec<Act> {
        let (mine, others) =
            std::mem::take(&mut self.0).into_iter().partition(|(of, _, cue)| *of == operation && is_act(cue));
        self.0 = others;
        let mut due = Vec::new();
        for (of, nth, cue) in mine {
            match cue {
                Cue::Act(act) if nth <= 1 => due.push(act),
                cue => self.0.push((of, nth - 1, cue)),
            }
        }
        due
    }

    /// Everything else due at this `operation`. Of two faults due at once the second waits for the next one.
    pub(super) fn due(&mut self, operation: PhoneOperation) -> Cued {
        let mut cued = Cued::default();
        let mut kept = Vec::new();
        for (of, nth, cue) in std::mem::take(&mut self.0) {
            if of != operation || is_act(&cue) {
                kept.push((of, nth, cue));
                continue;
            }
            match cue {
                cue if nth > 1 => kept.push((of, nth - 1, cue)),
                Cue::Fault(fault) if cued.fault.is_none() => cued.fault = Some(fault),
                Cue::Hold(gate) if cued.gate.is_none() => cued.gate = Some(gate),
                Cue::Cancel(bytes, token) => cued.cancels.push((bytes, token)),
                Cue::Slow(polls) => cued.polls += polls,
                cue => kept.push((of, nth, cue)),
            }
        }
        self.0 = kept;
        cued
    }
}

fn is_act(cue: &Cue) -> bool {
    matches!(cue, Cue::Act(_))
}
