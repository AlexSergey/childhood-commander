//! The old file of a Replace by two renames, at its hidden name: it goes when the new one was read under the real name,
//! or gets its own name back, or a visible one. Where it is in the end is said, and as a fact only once it was read
//! there.

use std::path::Path;

use commander_core::{CancelToken, EntryKind, LineKind, REPORT_KEPT_REPLACED, ZoneError, ZoneItem};

use super::check::{same_facts, same_item};
use super::conflict::{free_beside, stands_alone};
use super::copy::{Acting, TAKEN_ATTEMPTS, unanswered};
use super::leftover::may_be_at;
use super::place::kept_at;
use super::proof::{Proof, proof_of};
use super::replace::{Acted, Renamed, acted, rename_and_prove};
use super::run::{ItemEnd, ZoneRun, name_of};
use crate::deletion::remove_in_zone;

/// The old file of a Replace at its hidden name, where it was read.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Old {
    pub(super) item: ZoneItem,
    pub(super) proof: Proof,
    /// As the question showed it, at its own name.
    pub(super) answered: ZoneItem,
}

impl Old {
    /// Its own name, which is not that of the new one in every case.
    pub(super) fn own(&self) -> &Path {
        &self.answered.path
    }

    pub(super) fn hidden(&self) -> &Path {
        &self.item.path
    }
}

/// Where the old file is after it was not replaced, or not removed.
pub(super) enum Shown {
    /// At its own name again, read there.
    Back,
    /// At a visible name, read there, and said.
    Visible,
    /// At one of two names, and said so.
    Either,
    /// At its hidden name still; nothing is said yet.
    Hidden,
    /// The zone is lost.
    Lost {
        end: ItemEnd,
        /// It may be at one of two names, which was said; else it is at its hidden one, and nothing is said yet.
        is_said: bool,
    },
}

impl Shown {
    /// The old file was not renamed, for `error`.
    fn not_renamed(error: &ZoneError) -> Shown {
        ItemEnd::of_run(error).map_or(Shown::Hidden, |end| Shown::Lost { end, is_said: false })
    }
}

/// What is at the hidden name of `old`, when it is that very file still. Another program's is left alone; where the old
/// one is by then nobody knows, and that is said.
fn still_hidden(run: &mut ZoneRun<'_>, acting: &Acting<'_>, old: &Old) -> Result<ZoneItem, Shown> {
    match acting.to.files().look(old.hidden(), &CancelToken::new()) {
        Ok(Some(now)) if now.id == old.item.id => Ok(now),
        Ok(_) => {
            not_known(run, acting, old);
            Err(Shown::Either)
        }
        Err(error) => Err(Shown::not_renamed(&error)),
    }
}

/// The old file gets its own name again, which nothing took, or else a visible one.
pub(super) fn give_back(run: &mut ZoneRun<'_>, acting: &mut Acting<'_>, old: &Old) -> Shown {
    let now = match still_hidden(run, acting, old) {
        Ok(now) => now,
        Err(shown) => return shown,
    };
    // One that was written to is another file now.
    if !same_facts(&old.item, &now) {
        return show(run, acting, old);
    }
    match rename_and_prove(run, acting.to, &now, old.own(), &old.proof) {
        Ok(Renamed::Done(_)) => Shown::Back,
        Ok(Renamed::Unproved | Renamed::Elsewhere) => {
            may_be_at(run, acting.to, old.own(), (old.own(), old.hidden()));
            Shown::Either
        }
        Ok(Renamed::Unknown(error)) => {
            may_be_at(run, acting.to, old.own(), (old.own(), old.hidden()));
            Shown::Lost { end: ItemEnd::lost(&error), is_said: true }
        }
        Ok(Renamed::NotDone(_) | Renamed::GivenBack) | Err(_) => show(run, acting, old),
    }
}

/// The old file gets a free name beside its own, where the user sees it.
pub(super) fn show(run: &mut ZoneRun<'_>, acting: &mut Acting<'_>, old: &Old) -> Shown {
    let to = acting.to;
    for _ in 0..TAKEN_ATTEMPTS {
        let now = match still_hidden(run, acting, old) {
            Ok(now) => now,
            Err(shown) => return shown,
        };
        let visible = match free_beside(run, acting, old.own(), EntryKind::File, &CancelToken::new()) {
            Ok(Some(free)) => old.own().with_file_name(free),
            Ok(None) => return Shown::Hidden,
            Err(error) => return Shown::not_renamed(&error),
        };
        // One that was written to gives other bytes than before.
        let written_to = (!same_facts(&old.item, &now)).then(|| proof_of(to, &now, &CancelToken::new())).transpose();
        let proof = match written_to {
            Ok(proof) => proof.unwrap_or_else(|| old.proof.clone()),
            Err(error) => return Shown::not_renamed(&error),
        };
        match rename_and_prove(run, to, &now, &visible, &proof) {
            Ok(Renamed::Done(now)) => {
                // The report says where it is: no later item of the run may replace it there.
                acting.remember(now);
                kept_at(run, REPORT_KEPT_REPLACED, old.own(), &visible);
                return Shown::Visible;
            }
            Ok(Renamed::NotDone(ZoneError::Exists)) => {}
            Ok(Renamed::NotDone(error)) => return Shown::not_renamed(&error),
            Ok(Renamed::Unproved | Renamed::Elsewhere) => {
                may_be_at(run, to, old.own(), (old.hidden(), &visible));
                return Shown::Either;
            }
            Ok(Renamed::Unknown(error)) => {
                may_be_at(run, to, old.own(), (old.hidden(), &visible));
                return Shown::Lost { end: ItemEnd::lost(&error), is_said: true };
            }
            Ok(Renamed::GivenBack) | Err(_) => return Shown::Hidden,
        }
    }
    Shown::Hidden
}

/// Nobody knows where the old file is: not at its hidden name as far as the zone says.
fn not_known(run: &mut ZoneRun<'_>, acting: &Acting<'_>, old: &Old) {
    run.shut(acting.to, old.hidden());
    may_be_at(run, acting.to, old.own(), (old.own(), old.hidden()));
}

/// The removal of the old file is only said. The new one was read at its own name, so only the hidden one is named.
fn may_be_removed(run: &mut ZoneRun<'_>, acting: &Acting<'_>, old: &Old) {
    run.shut(acting.to, old.hidden());
    run.line(LineKind::Failed, ZoneError::Unconfirmed.text(&name_of(old.hidden()), acting.to.name()));
}

/// The old file has its hidden name still: it is said.
pub(super) fn stays_hidden(run: &mut ZoneRun<'_>, acting: &Acting<'_>, old: &Old) {
    run.shut(acting.to, old.hidden());
    kept_at(run, REPORT_KEPT_REPLACED, old.own(), old.hidden());
}

/// The old file goes, now that the new one was read under the name: only the very file the user answered about, as it
/// was then and alone. Any other, and one that stays, gets a visible name and is said. `Some` ends the run; the new
/// file has its name all the same.
pub(super) fn remove_old(run: &mut ZoneRun<'_>, acting: &mut Acting<'_>, old: &Old) -> Option<ItemEnd> {
    let (to, hidden, go_on) = (acting.to, old.hidden(), CancelToken::new());
    let now = match to.files().look(hidden, &go_on) {
        Ok(Some(now)) => now,
        Ok(None) => return None,
        Err(error) => {
            stays_hidden(run, acting, old);
            return ItemEnd::of_run(&error);
        }
    };
    if same_item(to, &old.answered, &now) && stands_alone(&now).is_ok() {
        let removed = match run.reach.admit_item(&to.zone, &now) {
            Ok(admitted) => acted(remove_in_zone(&run.trace, &admitted)),
            Err(error) => {
                stays_hidden(run, acting, old);
                return Some(run.refused(hidden, &error));
            }
        };
        match removed {
            // A removal that is called done proves nothing either.
            Acted::Done(()) => {
                return match to.files().look(hidden, &go_on) {
                    Ok(there) if there.as_ref().is_none_or(|there| there.id != now.id) => None,
                    Err(error) if ItemEnd::of_run(&error).is_some() => Some(unanswered(run, to, hidden, &error)),
                    Ok(_) | Err(_) => {
                        may_be_removed(run, acting, old);
                        None
                    }
                };
            }
            Acted::Refused(ZoneError::NotFound) => return None,
            Acted::Refused(_) => {}
            // Nobody knows what the disk did: no other act on it.
            Acted::OnlySaid => {
                may_be_removed(run, acting, old);
                return None;
            }
            Acted::Unknown(error) => return Some(unanswered(run, to, hidden, &error)),
        }
    }
    match show(run, acting, old) {
        Shown::Back | Shown::Visible | Shown::Either => None,
        Shown::Hidden => {
            stays_hidden(run, acting, old);
            None
        }
        Shown::Lost { end, is_said } => {
            if !is_said {
                stays_hidden(run, acting, old);
            }
            Some(end)
        }
    }
}
