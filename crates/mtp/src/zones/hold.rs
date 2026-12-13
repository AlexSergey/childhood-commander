//! Who works in a session for more than one question, so that it is not closed between two of them.

use std::sync::{Arc, Mutex};

use commander_core::UsbId;

use super::{Open, Shared, locked};

/// The work under way in one session. Its lock is the last of the crate's four, a leaf: held for a moment, no other one
/// taken in it, and nothing asked of the phone.
#[derive(Debug, Default)]
pub(crate) struct Holds(Mutex<Count>);

#[derive(Debug, Default)]
struct Count {
    listings: usize,
    /// The runs of operations. They are counted apart: beside a run listings go on.
    runs: usize,
    /// How near the session is to its end.
    ending: Ending,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Ending {
    #[default]
    NotWanted,
    /// The phone is to be opened anew once nobody works in the session. No listing begins in it but beside a run, or
    /// those that follow one another would put it off for ever.
    Waited,
    /// It is being closed: nothing begins in it any more.
    Begun,
}

impl Count {
    fn is_free(&self) -> bool {
        self.listings == 0 && self.runs == 0
    }

    fn lets_in(&self, work: Work) -> bool {
        match self.ending {
            Ending::NotWanted => true,
            Ending::Waited => work == Work::Run || self.runs > 0,
            Ending::Begun => false,
        }
    }

    fn of(&mut self, work: Work) -> &mut usize {
        match work {
            Work::Listing => &mut self.listings,
            Work::Run => &mut self.runs,
        }
    }
}

impl Holds {
    /// The session is to be closed once nobody works in it; whether nobody does now. The end of the last work wakes
    /// `commander-phones`.
    pub(super) fn want_the_end(&self) -> bool {
        let mut count = locked(&self.0);
        if count.ending == Ending::NotWanted {
            count.ending = Ending::Waited;
        }
        count.is_free()
    }

    /// Nothing begins in the session from now on; `false` when a run came since `want_the_end`, and nothing is changed.
    pub(super) fn begin_the_end(&self) -> bool {
        let mut count = locked(&self.0);
        if count.is_free() {
            count.ending = Ending::Begun;
        }
        count.is_free()
    }

    pub(super) fn lets_listings_in(&self) -> bool {
        locked(&self.0).lets_in(Work::Listing)
    }
}

/// What holds a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Work {
    /// One listing of a folder.
    Listing,
    /// One run of an operation, or one file read: no copy can begin again by itself, so it has no limit.
    Run,
}

/// Work under way: until its drop `commander-phones` does not close the session by itself. It keeps no session alive
/// that ends another way.
pub(crate) struct Hold {
    shared: Arc<Shared>,
    phone: UsbId,
    open: Arc<Open>,
    work: Work,
}

impl Hold {
    /// `None` when the session is to be closed: the work belongs in the next one.
    pub(super) fn of(shared: &Arc<Shared>, phone: UsbId, open: &Arc<Open>, work: Work) -> Option<Self> {
        let mut count = locked(&open.holds.0);
        if !count.lets_in(work) {
            return None;
        }
        *count.of(work) += 1;
        drop(count);
        Some(Self { shared: Arc::clone(shared), phone, open: Arc::clone(open), work })
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let mut count = locked(&self.open.holds.0);
        *count.of(self.work) -= 1;
        let is_waited_for = count.ending == Ending::Waited && count.is_free();
        drop(count);
        if is_waited_for {
            self.shared.refresh_storages(self.phone, self.open.session.epoch());
        }
    }
}
