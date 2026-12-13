//! What a phone can do beyond being listed and read.

use crate::codes::Op;
use crate::datasets::DeviceInfo;

/// What `GetDeviceInfo` says the phone supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "each is one answer of the phone's, none excludes another")]
pub(crate) struct Abilities {
    pub(crate) renames: bool,
    pub(crate) moves: bool,
    pub(crate) partial_reads: bool,
    /// A file changed in place: all four operations of it.
    pub(crate) edits: bool,
    pub(crate) property_values: bool,
    pub(crate) property_list: bool,
    pub(crate) sends: bool,
    pub(crate) deletes: bool,
}

impl Abilities {
    pub(crate) fn of(info: &DeviceInfo) -> Self {
        let all = |ops: &[Op]| ops.iter().all(|op| info.operations.contains(&op.code()));
        Self {
            renames: all(&[Op::SetObjectPropValue]),
            moves: all(&[Op::MoveObject]),
            partial_reads: all(&[Op::GetPartialObject64]),
            edits: all(&[Op::BeginEditObject, Op::SendPartialObject, Op::TruncateObject, Op::EndEditObject]),
            property_values: all(&[Op::GetObjectPropValue]),
            property_list: all(&[Op::GetObjectPropList]),
            sends: all(&[Op::SendObjectInfo, Op::SendObject]),
            deletes: all(&[Op::DeleteObject]),
        }
    }

    /// Whether a file can be copied through the Mac without its bytes ever being held whole: read and written by parts.
    pub(crate) fn copies_within(self) -> bool {
        self.partial_reads && self.edits
    }
}

#[cfg(test)]
mod tests {
    use super::Abilities;
    use crate::codes::Op;
    use crate::datasets::DeviceInfo;

    const ALL: Abilities = Abilities {
        renames: true,
        moves: true,
        partial_reads: true,
        edits: true,
        property_values: true,
        property_list: true,
        sends: true,
        deletes: true,
    };

    fn without(missing: &[Op]) -> Abilities {
        let operations = Op::ALL.into_iter().filter(|op| !missing.contains(op)).map(Op::code).collect();
        Abilities::of(&DeviceInfo { operations, events: Vec::new(), maker: String::new(), model: String::new() })
    }

    mod negative {
        use super::{ALL, Abilities, Op, without};

        #[test]
        fn one_operation_missing_takes_its_ability_away() {
            for (op, left) in [
                (Op::SetObjectPropValue, Abilities { renames: false, ..ALL }),
                (Op::MoveObject, Abilities { moves: false, ..ALL }),
                (Op::GetPartialObject64, Abilities { partial_reads: false, ..ALL }),
                (Op::BeginEditObject, Abilities { edits: false, ..ALL }),
                (Op::SendPartialObject, Abilities { edits: false, ..ALL }),
                (Op::TruncateObject, Abilities { edits: false, ..ALL }),
                (Op::EndEditObject, Abilities { edits: false, ..ALL }),
                (Op::GetObjectPropValue, Abilities { property_values: false, ..ALL }),
                (Op::GetObjectPropList, Abilities { property_list: false, ..ALL }),
                (Op::SendObjectInfo, Abilities { sends: false, ..ALL }),
                (Op::SendObject, Abilities { sends: false, ..ALL }),
                (Op::DeleteObject, Abilities { deletes: false, ..ALL }),
            ] {
                assert_eq!(without(&[op]), left, "{op:?}");
            }
        }
    }

    mod positive {
        use super::{ALL, without};

        #[test]
        fn a_phone_that_supports_all_can_do_all() {
            assert_eq!(without(&[]), ALL);
        }
    }
}
