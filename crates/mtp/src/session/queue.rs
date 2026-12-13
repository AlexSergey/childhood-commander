//! Who has the turn and who waits for it: first come, first served.

use std::collections::BTreeSet;
use std::thread::{self, ThreadId};

use super::SessionEnd;
use super::wire::Wire;

/// The state behind the session's lock, which is held only for a moment and never during a transfer.
pub(super) struct Queue {
    /// The next ticket to give out.
    next: u64,
    /// The ticket served now, or the next one when nobody has the turn.
    served: u64,
    /// Those whose owners do not wait any more.
    given_up: BTreeSet<u64>,
    /// Who has the turn, or closes the link.
    holder: Option<ThreadId>,
    /// The link, while nobody has the turn and the session goes on.
    pub(super) wire: Option<Wire>,
    pub(super) end: Option<SessionEnd>,
    /// The end was told.
    told: bool,
    /// Somebody was refused a free turn and wants to know when there is one.
    asked_when_idle: bool,
    /// How many wait for the holder to give the link back, so as to close it.
    pub(super) closing: usize,
}

impl Queue {
    pub(super) fn new(wire: Wire) -> Self {
        Self {
            next: 0,
            served: 0,
            given_up: BTreeSet::new(),
            holder: None,
            wire: Some(wire),
            end: None,
            told: false,
            asked_when_idle: false,
            closing: 0,
        }
    }

    pub(super) fn is_held(&self) -> bool {
        self.holder.is_some()
    }

    pub(super) fn is_mine(&self) -> bool {
        self.holder == Some(thread::current().id())
    }

    /// Nobody has the turn and nobody waits for it.
    pub(super) fn is_free(&self) -> bool {
        !self.is_held() && self.served == self.next
    }

    pub(super) fn take_ticket(&mut self) -> u64 {
        self.next += 1;
        self.next - 1
    }

    /// The link for the owner of `ticket`, once it is served.
    pub(super) fn serve(&mut self, ticket: u64) -> Option<Wire> {
        if self.served == ticket { self.take_wire() } else { None }
    }

    /// The link and the turn, whoever is served.
    pub(super) fn take_wire(&mut self) -> Option<Wire> {
        let wire = self.wire.take()?;
        self.holder = Some(thread::current().id());
        Some(wire)
    }

    pub(super) fn give_up(&mut self, ticket: u64) {
        self.given_up.insert(ticket);
        self.skip_the_given_up();
    }

    /// The turn is over, the link given back or dropped.
    pub(super) fn serve_the_next(&mut self) {
        self.let_go();
        self.served += 1;
        self.skip_the_given_up();
    }

    pub(super) fn let_go(&mut self) {
        self.holder = None;
    }

    fn skip_the_given_up(&mut self) {
        while self.given_up.remove(&self.served) {
            self.served += 1;
        }
    }

    pub(super) fn ask_when_idle(&mut self) {
        self.asked_when_idle = true;
    }

    /// Whether to tell that the turn is free now; once for each time it was asked.
    pub(super) fn tells_idle(&mut self) -> bool {
        self.end.is_none() && self.is_free() && std::mem::take(&mut self.asked_when_idle)
    }

    /// The end, when it is there and was not told; never to a thread that has the turn, which tells it as it gives it
    /// back.
    pub(super) fn tells_the_end(&mut self) -> Option<SessionEnd> {
        let end = self.end.filter(|_| !self.told && !self.is_mine())?;
        self.told = true;
        Some(end)
    }

    /// How many wait for the turn.
    #[cfg(test)]
    pub(super) fn waiting(&self) -> u64 {
        self.next - self.served - self.given_up.len() as u64 - u64::from(self.is_held())
    }
}
