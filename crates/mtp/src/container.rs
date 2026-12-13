//! The containers the protocol's messages travel in: a header of 12 bytes, then the payload.

use crate::codec::{Decoder, Encoder};
use crate::codes::{MORE, Op};
use crate::error::MtpError;

/// The size of a container's header.
pub(crate) const HEADER: usize = 12;
/// The same, as a container's length counts it.
const HEADER_LENGTH: u32 = 12;
/// The most parameters a command can have.
const PARAMETERS: usize = 5;

/// What a container holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub(crate) enum ContainerKind {
    Command = 1,
    Data = 2,
    Response = 3,
    Event = 4,
}

impl ContainerKind {
    fn read(raw: u16) -> Result<Self, MtpError> {
        match raw {
            1 => Ok(Self::Command),
            2 => Ok(Self::Data),
            3 => Ok(Self::Response),
            4 => Ok(Self::Event),
            _ => Err(MtpError::Malformed),
        }
    }
}

/// A container's header, but its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Container {
    pub(crate) kind: ContainerKind,
    pub(crate) code: u16,
    pub(crate) transaction: u32,
}

/// How long the payload after a header is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Payload {
    Known(u64),
    /// Longer than a `u32` tells: it ends with a short packet.
    UntilShort,
}

impl Container {
    /// The header of a container with `payload` bytes after it; `MORE` when the whole does not fit a `u32`.
    pub(crate) fn header(self, payload: u64) -> [u8; HEADER] {
        let length = u32::try_from(payload.saturating_add(u64::from(HEADER_LENGTH))).unwrap_or(MORE);
        let mut header = [0; HEADER];
        header[..4].copy_from_slice(&length.to_le_bytes());
        header[4..6].copy_from_slice(&(self.kind as u16).to_le_bytes());
        header[6..8].copy_from_slice(&self.code.to_le_bytes());
        header[8..].copy_from_slice(&self.transaction.to_le_bytes());
        header
    }

    /// A whole command: the header and at most five parameters (a sixth is never written).
    pub(crate) fn command(op: Op, transaction: u32, params: &[u32]) -> Vec<u8> {
        let mut encoder = Encoder::new();
        for param in params.iter().take(PARAMETERS) {
            encoder.u32(*param);
        }
        let payload = encoder.finish();
        let container = Self { kind: ContainerKind::Command, code: op.code(), transaction };
        [&container.header(payload.len() as u64), payload.as_slice()].concat()
    }

    /// The header at the start of `bytes`; a length under 12, an unknown kind or fewer than 12 bytes is `Malformed`.
    pub(crate) fn read(bytes: &[u8]) -> Result<(Self, Payload), MtpError> {
        let mut decoder = Decoder::new(bytes);
        let length = decoder.u32()?;
        let kind = ContainerKind::read(decoder.u16()?)?;
        let container = Self { kind, code: decoder.u16()?, transaction: decoder.u32()? };
        let payload = match length.checked_sub(HEADER_LENGTH) {
            None => return Err(MtpError::Malformed),
            Some(_) if length == MORE => Payload::UntilShort,
            Some(payload) => Payload::Known(u64::from(payload)),
        };
        Ok((container, payload))
    }
}

#[cfg(test)]
mod tests {
    use super::{Container, ContainerKind};

    const DATA: Container = Container { kind: ContainerKind::Data, code: 0x1009, transaction: 2 };

    mod negative {
        use commander_testing::hex_fixture;

        use super::DATA;
        use crate::codes::Op;
        use crate::container::{Container, HEADER};
        use crate::error::MtpError;

        #[test]
        fn a_header_cut_short_is_malformed() {
            let whole = DATA.header(0);

            for length in 0..HEADER {
                assert_eq!(Container::read(&whole[..length]), Err(MtpError::Malformed), "{length} bytes");
            }
        }

        #[test]
        fn a_length_under_the_header_is_malformed() {
            assert_eq!(Container::read(&hex_fixture("bad-length").unwrap()), Err(MtpError::Malformed));

            let mut header = DATA.header(0);
            header[0] = 11;
            assert_eq!(Container::read(&header), Err(MtpError::Malformed));
        }

        #[test]
        fn an_unknown_kind_is_malformed() {
            for kind in [0, 5, 0xFF] {
                let mut header = DATA.header(0);
                header[4] = kind;

                assert_eq!(Container::read(&header), Err(MtpError::Malformed), "{kind}");
            }
        }

        #[test]
        fn a_sixth_parameter_is_never_written() {
            let five = Container::command(Op::GetObject, 1, &[1, 2, 3, 4, 5]);

            assert_eq!(five.len(), HEADER + 20);
            assert_eq!(Container::command(Op::GetObject, 1, &[1, 2, 3, 4, 5, 6]), five);
        }
    }

    mod positive {
        use commander_testing::hex_fixture;
        use proptest::prelude::*;

        use super::DATA;
        use crate::codes::Op;
        use crate::container::{Container, ContainerKind, HEADER, Payload};

        #[test]
        fn a_command_is_the_fixtures_bytes() {
            assert_eq!(Container::command(Op::OpenSession, 0, &[1]), hex_fixture("command-open-session").unwrap());
        }

        #[test]
        fn every_container_of_the_fixtures_is_read() {
            let response = Container { kind: ContainerKind::Response, code: 0x2001, transaction: 1 };
            let event = Container { kind: ContainerKind::Event, code: 0x4004, transaction: 0 };

            for (name, container, payload) in [
                ("data-header-long", DATA, Payload::UntilShort),
                ("response-ok", response, Payload::Known(0)),
                ("response-five-params", response, Payload::Known(20)),
                ("event-storage-added", event, Payload::Known(4)),
            ] {
                assert_eq!(Container::read(&hex_fixture(name).unwrap()), Ok((container, payload)), "{name}");
            }
        }

        #[test]
        fn a_payload_past_a_u32_is_written_and_read_as_until_short() {
            let most = u64::from(u32::MAX);

            for payload in [most - 12, most - 11, 5 << 30, u64::MAX] {
                let header = DATA.header(payload);

                assert_eq!(header[..4], [0xFF; 4], "{payload}");
                assert_eq!(Container::read(&header), Ok((DATA, Payload::UntilShort)), "{payload}");
            }
            assert_eq!(Container::read(&DATA.header(most - 13)), Ok((DATA, Payload::Known(most - 13))));
        }

        proptest! {
            #[test]
            fn any_bytes_are_read_or_refused(bytes in proptest::collection::vec(any::<u8>(), 0..40)) {
                let read = Container::read(&bytes);
                prop_assert!(read.is_err() || bytes.len() >= HEADER);
            }

            #[test]
            fn every_header_written_is_read_back(
                kind in prop::sample::select(vec![
                    ContainerKind::Command, ContainerKind::Data, ContainerKind::Response, ContainerKind::Event,
                ]),
                code in any::<u16>(),
                transaction in any::<u32>(),
                payload in 0..u64::from(u32::MAX) - 12,
                after in proptest::collection::vec(any::<u8>(), 0..8),
            ) {
                let container = Container { kind, code, transaction };
                let mut bytes = container.header(payload).to_vec();
                prop_assert_eq!(bytes.len(), HEADER);
                bytes.extend(after);

                prop_assert_eq!(Container::read(&bytes), Ok((container, Payload::Known(payload))));
            }
        }
    }
}
