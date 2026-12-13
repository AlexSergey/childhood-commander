//! The protocol's numbers the client uses.

/// The operations the client sends; `code()` is the protocol's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub(crate) enum Op {
    GetDeviceInfo = 0x1001,
    OpenSession = 0x1002,
    CloseSession = 0x1003,
    GetStorageIds = 0x1004,
    GetStorageInfo = 0x1005,
    GetObjectHandles = 0x1007,
    GetObjectInfo = 0x1008,
    GetObject = 0x1009,
    DeleteObject = 0x100B,
    SendObjectInfo = 0x100C,
    SendObject = 0x100D,
    MoveObject = 0x1019,
    #[cfg_attr(not(test), expect(dead_code, reason = "only the probes send it"))]
    GetObjectPropsSupported = 0x9801,
    GetObjectPropValue = 0x9803,
    SetObjectPropValue = 0x9804,
    GetObjectPropList = 0x9805,
    GetPartialObject64 = 0x95C1,
    SendPartialObject = 0x95C2,
    TruncateObject = 0x95C3,
    BeginEditObject = 0x95C4,
    EndEditObject = 0x95C5,
}

impl Op {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 21] = [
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
        Self::GetObjectPropsSupported,
        Self::GetObjectPropValue,
        Self::SetObjectPropValue,
        Self::GetObjectPropList,
        Self::GetPartialObject64,
        Self::SendPartialObject,
        Self::TruncateObject,
        Self::BeginEditObject,
        Self::EndEditObject,
    ];

    pub(crate) fn code(self) -> u16 {
        self as u16
    }

    /// Whether it changes the phone; the session sends such a one as an act alone.
    pub(crate) fn changes(self) -> bool {
        match self {
            Self::DeleteObject
            | Self::SendObjectInfo
            | Self::SendObject
            | Self::MoveObject
            | Self::SetObjectPropValue
            | Self::SendPartialObject
            | Self::TruncateObject
            | Self::BeginEditObject
            | Self::EndEditObject => true,
            Self::GetDeviceInfo
            | Self::OpenSession
            | Self::CloseSession
            | Self::GetStorageIds
            | Self::GetStorageInfo
            | Self::GetObjectHandles
            | Self::GetObjectInfo
            | Self::GetObject
            | Self::GetObjectPropsSupported
            | Self::GetObjectPropValue
            | Self::GetObjectPropList
            | Self::GetPartialObject64 => false,
        }
    }
}

/// The answer "done".
pub(crate) const OK: u16 = 0x2001;
/// The answer to an operation that needs a session when none is open: the phone has lost it.
pub(crate) const SESSION_NOT_OPEN: u16 = 0x2003;
/// The answers that refuse a storage: there is none of this number, or it is not there now.
pub(crate) const INVALID_STORAGE: u16 = 0x2008;
pub(crate) const STORE_NOT_AVAILABLE: u16 = 0x2013;
/// The answer to a handle the phone does not know.
pub(crate) const INVALID_HANDLE: u16 = 0x2009;
/// The answer to a folder that is none.
pub(crate) const INVALID_PARENT: u16 = 0x201A;
pub(crate) const ACCESS_DENIED: u16 = 0x200F;
/// The answers that refuse a change: the storage is full, the object is protected, the storage is read only, the file
/// is larger than the storage can hold.
pub(crate) const STORE_FULL: u16 = 0x200C;
pub(crate) const WRITE_PROTECTED: u16 = 0x200D;
pub(crate) const STORE_READ_ONLY: u16 = 0x200E;
pub(crate) const OBJECT_TOO_LARGE: u16 = 0xA809;
/// The answer to a status request while the phone is not ready yet.
pub(crate) const DEVICE_BUSY: u16 = 0x2019;
/// The answer to `OpenSession` when one is open already.
pub(crate) const SESSION_ALREADY_OPEN: u16 = 0x201E;

/// The events the client listens for; each has one parameter, an object's handle or a storage.
pub(crate) const OBJECT_ADDED: u16 = 0x4002;
pub(crate) const OBJECT_REMOVED: u16 = 0x4003;
pub(crate) const STORAGE_ADDED: u16 = 0x4004;
pub(crate) const STORAGE_REMOVED: u16 = 0x4005;
pub(crate) const OBJECT_CHANGED: u16 = 0x4007;
pub(crate) const STORAGE_CHANGED: u16 = 0x400C;

/// The format of an object the client says nothing more about.
pub(crate) const FORMAT_UNDEFINED: u16 = 0x3000;
/// The format of a folder: an association.
pub(crate) const FORMAT_FOLDER: u16 = 0x3001;

/// A `u32` that means "more than fits": a size, a phase's length.
pub(crate) const MORE: u32 = 0xFFFF_FFFF;

#[cfg(test)]
mod tests {
    mod positive {
        use std::collections::BTreeSet;

        use crate::codes::{
            ACCESS_DENIED, DEVICE_BUSY, FORMAT_FOLDER, FORMAT_UNDEFINED, INVALID_HANDLE, INVALID_PARENT,
            INVALID_STORAGE, MORE, OBJECT_ADDED, OBJECT_CHANGED, OBJECT_REMOVED, OBJECT_TOO_LARGE, OK, Op,
            SESSION_ALREADY_OPEN, SESSION_NOT_OPEN, STORAGE_ADDED, STORAGE_CHANGED, STORAGE_REMOVED, STORE_FULL,
            STORE_NOT_AVAILABLE, STORE_READ_ONLY, WRITE_PROTECTED,
        };

        #[test]
        fn every_operation_has_the_code_of_the_specification() {
            let table = [
                (Op::GetDeviceInfo, 0x1001),
                (Op::OpenSession, 0x1002),
                (Op::CloseSession, 0x1003),
                (Op::GetStorageIds, 0x1004),
                (Op::GetStorageInfo, 0x1005),
                (Op::GetObjectHandles, 0x1007),
                (Op::GetObjectInfo, 0x1008),
                (Op::GetObject, 0x1009),
                (Op::DeleteObject, 0x100B),
                (Op::SendObjectInfo, 0x100C),
                (Op::SendObject, 0x100D),
                (Op::MoveObject, 0x1019),
                (Op::GetObjectPropsSupported, 0x9801),
                (Op::GetObjectPropValue, 0x9803),
                (Op::SetObjectPropValue, 0x9804),
                (Op::GetObjectPropList, 0x9805),
                (Op::GetPartialObject64, 0x95C1),
                (Op::SendPartialObject, 0x95C2),
                (Op::TruncateObject, 0x95C3),
                (Op::BeginEditObject, 0x95C4),
                (Op::EndEditObject, 0x95C5),
            ];

            for (op, code) in table {
                assert_eq!(op.code(), code, "{op:?}");
            }
            assert_eq!(Op::ALL, table.map(|(op, _)| op));
            assert_eq!(Op::ALL.iter().map(|op| op.code()).collect::<BTreeSet<_>>().len(), Op::ALL.len());
            assert_eq!((FORMAT_UNDEFINED, FORMAT_FOLDER, MORE), (0x3000, 0x3001, u32::MAX));
            assert_eq!((OK, SESSION_NOT_OPEN, DEVICE_BUSY, SESSION_ALREADY_OPEN), (0x2001, 0x2003, 0x2019, 0x201E));
            assert_eq!((INVALID_STORAGE, STORE_NOT_AVAILABLE), (0x2008, 0x2013));
            assert_eq!((INVALID_HANDLE, INVALID_PARENT, ACCESS_DENIED), (0x2009, 0x201A, 0x200F));
            assert_eq!((STORE_FULL, WRITE_PROTECTED, STORE_READ_ONLY), (0x200C, 0x200D, 0x200E));
            assert_eq!(OBJECT_TOO_LARGE, 0xA809);
            assert_eq!((OBJECT_ADDED, OBJECT_REMOVED, OBJECT_CHANGED), (0x4002, 0x4003, 0x4007));
            assert_eq!((STORAGE_ADDED, STORAGE_REMOVED, STORAGE_CHANGED), (0x4004, 0x4005, 0x400C));
        }
    }
}
