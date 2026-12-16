//! One agent's session on the engine: opened with `agent_connected`, ended with `agent_disconnected`, answering the
//! lines of a stream.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use commander_core::{
    AgentPlace, AgentSessionId, CommandError, Event, ListingState, PanelId, PanelView, Refusal, Snapshot, Text, ZoneId,
};
use commander_engine::Engine;

use crate::player::{Call, PlayError, Played, Player, Silent, Until, Witness};
use crate::protocol::{Handled, Line, MESSAGE_LIMIT, Protocol, read_line, too_long, tool_result};
use crate::tools;

/// How long a command's own end is waited for in a session before it answers `running`.
pub const SESSION_GUARD: Duration = Duration::from_secs(60);

/// Why a session could not be served.
#[derive(Debug, thiserror::Error)]
pub enum ControlError {
    /// The engine did not open the session (`control-off`, `agent-connected`).
    #[error("the engine refused the session: {}", .0.code)]
    Refused(Refusal),
    /// The stream failed.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// One agent's session on an engine: the answer to each line of its stream.
#[derive(Debug)]
pub struct Session<'e> {
    engine: &'e Engine,
    id: AgentSessionId,
    place: AgentPlace,
    player: Player<'e>,
    protocol: Protocol,
    notices: Notices,
}

impl<'e> Session<'e> {
    /// Opens a session in `place`: `Refused` with the engine's refusal. Its player receives every event from before
    /// the session began and plays for it, so the session's end ends any wait in progress.
    pub fn open(engine: &'e Engine, place: AgentPlace) -> Result<Self, ControlError> {
        Self::open_on(engine, place, engine.subscribe())
    }

    /// `open` on a receiver subscribed before: the parity's runner settles both panels on it first, so no event
    /// between its settling and the session is lost.
    pub fn open_on(engine: &'e Engine, place: AgentPlace, events: Receiver<Event>) -> Result<Self, ControlError> {
        Self::open_with(engine, place, events, SESSION_GUARD)
    }

    /// `open` with another guard than `SESSION_GUARD`: a test's, for a command held on purpose.
    pub fn open_with_guard(engine: &'e Engine, place: AgentPlace, guard: Duration) -> Result<Self, ControlError> {
        Self::open_with(engine, place, engine.subscribe(), guard)
    }

    fn open_with(
        engine: &'e Engine,
        place: AgentPlace,
        events: Receiver<Event>,
        guard: Duration,
    ) -> Result<Self, ControlError> {
        let refused = |error: CommandError| ControlError::Refused(error.refusal());
        let notices = Notices::of(&engine.peek().map_err(refused)?);
        let id = engine.agent_connected(place).map_err(refused)?;
        let player = Player::new(engine, events, guard).of_session(id);
        Ok(Self { engine, id, place, player, protocol: Protocol::default(), notices })
    }

    /// The session's number.
    pub fn id(&self) -> AgentSessionId {
        self.id
    }

    /// Whether the engine still has this session open: Disconnect and the switch end it there.
    pub fn is_open(&self) -> bool {
        self.engine.agent_session().is_ok_and(|open| open == Some(self.id))
    }

    /// The answer to one line: `None` for a notification.
    pub fn answer(&mut self, line: &[u8]) -> Option<Vec<u8>> {
        self.answer_with(line, &mut Silent)
    }

    /// `answer`, every event the player receives told `witness` too (the parity's runner, 02/04).
    pub fn answer_with(&mut self, line: &[u8], witness: &mut dyn Witness) -> Option<Vec<u8>> {
        match self.protocol.handle(line) {
            Handled::Reply(bytes) => Some(bytes),
            Handled::Silent => None,
            Handled::Call { id, tool, arguments } => {
                let (structured, is_error) = tools::call(self, tool, &arguments, witness);
                Some(tool_result(&id, &structured, is_error))
            }
        }
    }

    /// The engine it is a session of.
    pub(crate) fn engine(&self) -> &'e Engine {
        self.engine
    }

    /// Where it acts.
    pub(crate) fn place(&self) -> AgentPlace {
        self.place
    }

    /// The session's own player: a step with no tool is played on it, so one stream of events serves both (the
    /// parity's runner).
    pub fn player(&mut self) -> &mut Player<'e> {
        &mut self.player
    }

    /// Its player, to look up a name or the last report.
    pub(crate) fn player_ref(&self) -> &Player<'e> {
        &self.player
    }

    /// What it kept of the events for the reads.
    pub(crate) fn notices(&self) -> &Notices {
        &self.notices
    }

    /// Tells `witness` every event the player received already, the session's notices kept on the way.
    pub(crate) fn catch_up(&mut self, witness: &mut dyn Witness) {
        self.player.catch_up(&mut Noting { notices: &mut self.notices, witness });
    }

    /// Plays `call` on its player, the session's notices kept on the way.
    pub(crate) fn play(&mut self, call: Call<'_>, witness: &mut dyn Witness) -> Result<Played, PlayError> {
        self.player.play(call, &mut Noting { notices: &mut self.notices, witness })
    }

    /// Waits on its player for `until` at most `limit`, the session's notices kept on the way.
    pub(crate) fn wait(&mut self, until: Until, limit: Duration, witness: &mut dyn Witness) -> Result<bool, PlayError> {
        self.player.wait(until, limit, &mut Noting { notices: &mut self.notices, witness })
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        self.engine.agent_disconnected(self.id);
    }
}

/// A folder of a zone, by its segments below the zone's root.
type Place = (ZoneId, Vec<String>);

/// What the session keeps of the events for the reads: the reason of each panel's last `OpenFailed`, until that
/// panel's next `PanelChanged` that is `Ready` on another folder. Tells every event on to the caller's witness.
#[derive(Debug)]
pub(crate) struct Notices {
    /// The folder each panel showed last.
    shown: BTreeMap<PanelId, Place>,
    /// The reason of each panel's last `OpenFailed`, and the folder it showed then.
    failed: BTreeMap<PanelId, (Text, Place)>,
}

impl Notices {
    fn of(snapshot: &Snapshot) -> Self {
        let shown = [(PanelId::Left, &snapshot.left), (PanelId::Right, &snapshot.right)]
            .into_iter()
            .map(|(panel, view)| (panel, place_of(view)))
            .collect();
        Self { shown, failed: BTreeMap::new() }
    }

    /// The reason of `panel`'s last `OpenFailed`, while it shows the same folder.
    pub(crate) fn of_panel(&self, panel: PanelId) -> Option<&Text> {
        self.failed.get(&panel).map(|(reason, _)| reason)
    }

    fn see(&mut self, event: &Event) {
        match event {
            Event::OpenFailed { panel, reason } => {
                if let Some(place) = self.shown.get(panel) {
                    self.failed.insert(*panel, (reason.clone(), place.clone()));
                }
            }
            Event::PanelChanged { panel, view } => {
                let place = place_of(view);
                if view.listing == ListingState::Ready
                    && self.failed.get(panel).is_some_and(|(_, failed_in)| *failed_in != place)
                {
                    self.failed.remove(panel);
                }
                self.shown.insert(*panel, place);
            }
            _ => {}
        }
    }
}

fn place_of(view: &PanelView) -> Place {
    (view.zone, view.folder.segments.clone())
}

/// The caller's witness, the session's notices kept on the way.
struct Noting<'a> {
    notices: &'a mut Notices,
    witness: &'a mut dyn Witness,
}

impl Witness for Noting<'_> {
    fn saw(&mut self, event: &Event) -> bool {
        self.notices.see(event);
        self.witness.saw(event)
    }

    fn refused(&mut self, refusal: &Refusal) {
        self.witness.refused(refusal);
    }

    fn settling(&mut self, panel: Option<PanelId>) {
        self.witness.settling(panel);
    }

    fn listed_again(&mut self, panel: PanelId, view: &PanelView) {
        self.witness.listed_again(panel, view);
    }

    fn takes_over(&mut self) -> bool {
        self.witness.takes_over()
    }
}

/// One agent's session on `engine`: `agent_connected` first, `agent_disconnected` when the input ends, the output
/// fails, or the engine says the session ended (Disconnect, the switch).
pub fn serve(
    engine: &Engine,
    place: AgentPlace,
    mut input: impl BufRead,
    mut output: impl Write,
) -> Result<(), ControlError> {
    let mut session = Session::open(engine, place)?;
    loop {
        let answer = match read_line(&mut input, MESSAGE_LIMIT)? {
            Line::End => return Ok(()),
            Line::TooLong => Some(too_long()),
            Line::Message(line) => session.answer(&line),
        };
        if let Some(bytes) = answer {
            output.write_all(&bytes)?;
            output.flush()?;
        }
        if !session.is_open() {
            return Ok(());
        }
    }
}
