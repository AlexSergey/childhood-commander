//! A session against answers no phone should give.

use commander_core::{CancelToken, UsbError};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;

use super::scripted_link::{ScriptedLink, SharedLink, Transfer, answered};
use super::testing::Told;
use super::{Epochs, Session, SessionEnd, Turn};
use crate::codes::{OK, Op};
use crate::container::{Container, ContainerKind};
use crate::error::MtpError;
use crate::fuzz::{any_bytes, changed_fixture};

/// Transfers that make some sense: the right number and code now and then, so that the script comes past the header.
fn transfer() -> impl Strategy<Value = Vec<u8>> {
    let ops = [Op::GetDeviceInfo, Op::GetStorageIds, Op::GetStorageInfo, Op::GetObjectHandles];
    let data =
        (select(ops.map(Op::code).to_vec()), 0..4_u32, changed_fixture()).prop_map(|(code, transaction, bytes)| {
            let header = Container { kind: ContainerKind::Data, code, transaction }.header(bytes.len() as u64);
            [&header, bytes.as_slice()].concat()
        });
    let response = (0..4_u32).prop_map(|transaction| match answered(OK, transaction, &[]) {
        Transfer::Bytes(bytes) => bytes,
        Transfer::Fails(_) => Vec::new(),
    });
    prop_oneof![any_bytes(), changed_fixture(), data, response]
}

/// The bytes of some transfers, cut in packets and transfers of any length.
fn script() -> impl Strategy<Value = Vec<Vec<u8>>> {
    let cut = (transfer(), 1..200_usize)
        .prop_map(|(bytes, length)| bytes.chunks(length).map(<[u8]>::to_vec).collect::<Vec<_>>());
    vec(prop_oneof![3 => transfer().prop_map(|bytes| vec![bytes]), 1 => cut], 0..12).prop_map(|all| all.concat())
}

/// One thing asked of a session that nothing was asked of before.
type Ask = fn(&mut Turn<'_>) -> Result<(), MtpError>;

const ASKS: [Ask; 3] = [
    |turn| turn.ask(Op::GetObjectInfo, &[1]).map(drop),
    |turn| turn.read_all(Op::GetObjectHandles, &[1], 1000).map(drop),
    |turn| turn.storages().map(drop),
];

/// Runs each way to ask against the script; every one ends, within its receives and its memory.
fn all_end(script: &[Vec<u8>], packet: usize, stalls: bool) -> Result<(), TestCaseError> {
    for ask in ASKS.map(Some).into_iter().chain([None]) {
        let mut transfers: Vec<Transfer> = script.iter().cloned().map(Transfer::Bytes).collect();
        if stalls {
            transfers.insert(transfers.len() / 2, Transfer::Fails(UsbError::Stalled));
        }
        let link = SharedLink::new(ScriptedLink::new(packet, transfers));
        if let Some(ask) = ask {
            let session = Session::unopened(Box::new(link.clone()));
            let asked = session.turn(&CancelToken::new(), ask);
            // What is neither an answer nor a halt the phone came back from ends the session.
            let may_go_on = matches!(asked, Ok(()) | Err(MtpError::Refused { .. } | MtpError::Link(UsbError::Stalled)));
            prop_assert!(may_go_on || session.end() == Some(SessionEnd::Silent), "{asked:?}: {:?}", session.end());
        } else {
            let (epoch, told) = (Epochs::default().next(), Told::default());
            let opened = Session::open(Box::new(link.clone()), epoch, &CancelToken::new(), told.notify());
            prop_assert!(opened.is_ok() || link.is_let_go());
        }
        let packets: usize = script.iter().map(|bytes| bytes.len() / packet + 1).sum();
        let link = link.lock();
        prop_assert!(link.received.len() <= 4 * packets + 1000, "{} for {packets}", link.received.len());
        prop_assert!(link.longest_buffer() <= 1024 * 1024);
    }
    Ok(())
}

mod negative {
    use super::{ProptestConfig, all_end, any, prop_assert, proptest, script, select};

    proptest! {
        #[test]
        fn any_answers_end_the_turn_without_a_panic(
            script in script(),
            packet in select(vec![8_usize, 64, 512, 1024]),
            stalls in any::<bool>(),
        ) {
            all_end(&script, packet, stalls)?;
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1_000_000))]

        #[test]
        #[ignore = "by hand, before plan 023 is done"]
        fn a_million_cases_end_the_turn_without_a_panic(
            script in script(),
            packet in select(vec![8_usize, 64, 512, 1024]),
            stalls in any::<bool>(),
        ) {
            prop_assert!(all_end(&script, packet, stalls).is_ok());
        }
    }
}
