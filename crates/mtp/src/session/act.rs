//! What became of an operation that changes the phone.

use std::io::Read;

use super::turn::Turn;
use crate::codes::{Op, SESSION_NOT_OPEN};
use crate::error::MtpError;

/// Why an act is not known to be done.
///
/// It does not turn into an `MtpError` by `?`: whoever sends an act says what it does in each of the two cases.
#[must_use]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ActError {
    /// Nothing of it began: the phone refused it for a reason that says so, or it was cancelled before it was sent. Of
    /// a file that was announced the entry may still be listed, whether its `SendObject` was refused or never sent.
    #[error("not done: {0}")]
    NotDone(MtpError),
    /// It may be done, in part or not at all: look at the phone. Never assumed, never sent again.
    #[error("not known whether it is done: {0}")]
    Unknown(MtpError),
}

impl Turn<'_> {
    /// An operation that changes the phone, without data.
    pub(crate) fn act(&mut self, op: Op, params: &[u32]) -> Result<[u32; 5], ActError> {
        self.acted(op, |turn| turn.ask(op, params))
    }

    /// An operation that changes the phone, with exactly `size` bytes of `data`; `written` gets each block's bytes once
    /// taken. A file that was begun and then cancelled, refused or left without its source is `Unknown`.
    pub(crate) fn act_with(
        &mut self,
        op: Op,
        params: &[u32],
        size: u64,
        data: &mut dyn Read,
        written: &mut dyn FnMut(u64),
    ) -> Result<[u32; 5], ActError> {
        self.acted(op, |turn| turn.write(op, params, size, data, written))
    }

    fn acted(
        &mut self,
        op: Op,
        act: impl FnOnce(&mut Self) -> Result<[u32; 5], MtpError>,
    ) -> Result<[u32; 5], ActError> {
        let before = self.wire.commands;
        act(self).map_err(|error| {
            let nothing_began = match error {
                MtpError::Refused { code } => {
                    let is_content = matches!(op, Op::SendObject | Op::SendPartialObject);
                    !(is_content && self.wire.handed_data) && says_nothing_began(op, code)
                }
                MtpError::Cancelled => self.wire.commands == before,
                _ => false,
            };
            if nothing_began { ActError::NotDone(error) } else { ActError::Unknown(error) }
        })
    }
}

/// Whether a refusal of `op` by `code` means that the phone changed nothing. A code that is not here may mean anything:
/// `0x2012` deleted a part, `0x2007` took a part, `0x2013` lost the storage, perhaps on the way, `0x201F` was cut.
fn says_nothing_began(op: Op, code: u16) -> bool {
    match code {
        // What was asked cannot be: the operation, its number, a parameter (also with a group or a destination the
        // phone does not know), the storage, the object, the format, the parent.
        0x2004 | 0x2005 | 0x2006 | 0x2008 | 0x2009 | 0x200B | 0x201A | 0x201D | 0x2020
        // There is no session to act in.
        | SESSION_NOT_OPEN
        // It may not be: the storage is read only, the access is denied.
        | 0x200E | 0x200F
        // Not now: no file was announced for these bytes, or the phone is busy with something else.
        | 0x2015 | 0x2019
        // The property is unknown, or its value is none it takes; the file is larger than the storage can hold.
        | 0xA801 | 0xA803 | 0xA809 | 0xA80A => true,
        // A protected object; but in a delete it may be one of many inside a folder.
        0x200D => op != Op::DeleteObject,
        // No room: told at the announcement, before anything is made.
        0x200C => op == Op::SendObjectInfo,
        // "It failed", without a reason. Of a rename onto a name that is taken the first phone changed nothing, and by
        // Android's source a rename that fails is put back. An announcement is another matter: a folder is listed before
        // it is made, and its entry stays when it cannot be made.
        0x2002 => op == Op::SetObjectPropValue,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::says_nothing_began;
    use crate::codes::Op;

    fn those_that_say_so(op: Op) -> Vec<u16> {
        let codes = (0x2000..0x2030).chain(0xA800..0xA810);
        codes.filter(|code| says_nothing_began(op, *code)).collect()
    }

    /// Those that mean it for every act.
    const ALWAYS: [u16; 18] = [
        0x2003, 0x2004, 0x2005, 0x2006, 0x2008, 0x2009, 0x200B, 0x200E, 0x200F, 0x2015, 0x2019, 0x201A, 0x201D, 0x2020,
        0xA801, 0xA803, 0xA809, 0xA80A,
    ];

    fn with(more: &[u16]) -> Vec<u16> {
        let mut codes = [&ALWAYS, more].concat();
        codes.sort_unstable();
        codes
    }

    mod negative {
        use super::{Op, those_that_say_so, with};

        #[test]
        fn a_refusal_that_may_mean_a_part_never_says_that_nothing_began() {
            assert_eq!(those_that_say_so(Op::DeleteObject), with(&[]));
            for op in [Op::MoveObject, Op::SendObject, Op::SendPartialObject, Op::TruncateObject] {
                assert_eq!(those_that_say_so(op), with(&[0x200D]), "{op:?}");
            }
        }
    }

    mod positive {
        use super::{Op, those_that_say_so, with};

        #[test]
        fn a_full_storage_is_told_before_anything_is_made_and_a_refused_name_is_put_back() {
            assert_eq!(those_that_say_so(Op::SendObjectInfo), with(&[0x200C, 0x200D]));
            assert_eq!(those_that_say_so(Op::SetObjectPropValue), with(&[0x2002, 0x200D]));
        }
    }
}
