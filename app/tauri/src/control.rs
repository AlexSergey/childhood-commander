//! The listener an agent connects to: one Unix domain socket of this user, one agent at a time, never the network; and
//! the Help menu's switch that starts it and stops it.

mod place;
mod socket;
#[cfg(test)]
mod tests;

use std::io::{self, BufReader, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use commander_control::{ControlError, another_agent, serve};
use commander_core::{AgentPlace, CommandError};
use commander_engine::Engine;

use crate::compose::tell;
use crate::control::place::SocketPlace;
use crate::control::socket::{Bound, SocketError, bind, bound, holds, prepare, remove, remove_bound};
use crate::mode::Build;

/// Serves one accepted connection until it ends; it runs on the thread `commander-agent`.
pub(crate) type Serve = Arc<dyn Fn(UnixStream) + Send + Sync>;

/// Told once when the listening ends by itself (a run of `accept`'s errors, a panic of its loop), never by `stop`.
pub(crate) type Deaf = Box<dyn FnOnce() + Send>;

/// The open connection, kept to shut it: a clone of the stream its session reads.
type Open = Arc<Mutex<Option<UnixStream>>>;

/// How long the line of a second agent may take to be written: an agent that reads nothing never holds the listener.
const REFUSAL_WRITE: Duration = Duration::from_secs(1);

/// The errors of `accept` in a row that end the listening: one that does not clear by itself (no descriptor left)
/// would otherwise spin the thread. A connection taken starts the count again.
pub(crate) const ACCEPT_ERRORS: usize = 16;

/// How long `stop` waits for the accepting thread to end once woken; then it is left. At the quit it comes before the
/// engine's own 5 s of `shut_down`, so a thread that does not end makes the quit 2 s longer.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// The listener while it runs: the place and the socket bound there, the flag, the open connection, the accepting
/// thread and the word it sends as it ends.
pub(crate) struct AgentControl {
    place: SocketPlace,
    bound: Bound,
    stopping: Arc<AtomicBool>,
    open: Open,
    accepting: JoinHandle<()>,
    ended: Receiver<()>,
}

impl AgentControl {
    /// `prepare`, `bind`, then the thread `commander-control` accepts. A connection while none is open: a clone of it
    /// kept in `open`, `serve` run on a new thread `commander-agent`, `open` emptied when `serve` returns. A
    /// connection while one is open: `another_agent()` written to it, then shut both ways and dropped. An error of
    /// `accept` ends nothing but after `ACCEPT_ERRORS` in a row: the listening then ends, the open connection is shut
    /// and `deaf` is told. A
    /// thread that cannot start: the listener closed, the socket removed, `Io`.
    pub(crate) fn start(place: SocketPlace, serve: Serve, deaf: Deaf) -> Result<AgentControl, SocketError> {
        prepare(place.socket())?;
        let listener = bind(place.socket())?;
        let bound = match bound(place.socket()) {
            Ok(bound) => bound,
            Err(error) => {
                drop(listener);
                let _ = remove(place.socket());
                return Err(error);
            }
        };
        let stopping = Arc::new(AtomicBool::new(false));
        let open: Open = Arc::new(Mutex::new(None));
        let (done, ended) = mpsc::channel();
        let (flag, slot) = (Arc::clone(&stopping), Arc::clone(&open));
        let started = thread::Builder::new().name("commander-control".to_owned()).spawn(move || {
            listen(listener.incoming(), &flag, &slot, &serve, deaf);
            drop(listener);
            // The last word: nobody listens any more.
            let _ = done.send(());
        });
        match started {
            Ok(accepting) => Ok(AgentControl { place, bound, stopping, open, accepting, ended }),
            Err(error) => {
                // The closure, and the listener with it, is dropped by the refused spawn.
                let _ = remove_bound(place.socket(), bound);
                Err(SocketError::Io(error))
            }
        }
    }

    /// Whether the accepting thread still runs: `false` once the listening ended by itself.
    pub(crate) fn listening(&self) -> bool {
        !self.accepting.is_finished()
    }

    /// Shuts the open connection both ways (its session's next read ends); `false` when none is open.
    pub(crate) fn disconnect(&self) -> bool {
        shut(&self.open)
    }

    /// The flag set, the open connection shut both ways; while the path still holds the socket bound by `start`, one
    /// connection of its own made to wake `accept`, and the thread `commander-control` joined once it tells its end
    /// within `STOP_WAIT` (else it is left); the socket removed only while the path still holds it (`remove_bound`).
    /// The thread `commander-agent` is not joined: it ends by its shut stream, and a wait of its session by the
    /// engine's `AgentDisconnected`.
    pub(crate) fn stop(self) {
        self.stopping.store(true, Ordering::SeqCst);
        shut(&self.open);
        let socket = self.place.socket();
        let woken = holds(socket, self.bound) && UnixStream::connect(socket).is_ok();
        let ended = if woken { self.ended.recv_timeout(STOP_WAIT).is_ok() } else { self.ended.try_recv().is_ok() };
        if ended {
            let _ = self.accepting.join();
        }
        let _ = remove_bound(socket, self.bound);
    }
}

/// The Help menu's switch, managed by Tauri: the socket's folder, the composition's place and the listener while on.
pub(crate) struct AgentSwitch {
    folder: PathBuf,
    place: AgentPlace,
    on: Mutex<Option<AgentControl>>,
}

impl AgentSwitch {
    /// Off: nothing listens until `turn_on`.
    pub(crate) fn new(folder: PathBuf, place: AgentPlace) -> AgentSwitch {
        AgentSwitch { folder, place, on: Mutex::new(None) }
    }

    /// The composition's place, given to every session.
    pub(crate) fn place(&self) -> AgentPlace {
        self.place
    }

    /// On while off: `SocketPlace::of(folder, Build::CURRENT)`, `AgentControl::start(place, serve, deaf)`, then
    /// `engine.set_agent_listening(true)`; a refused place or start → `ControlUnavailable { detail }`, nothing
    /// listens and the check stays off; the engine refusing → the control stopped, its error. On while on: `Ok`,
    /// nothing changes; a listener that ended by itself is stopped and started anew.
    pub(crate) fn turn_on(&self, engine: &Engine, serve: Serve, deaf: Deaf) -> Result<(), CommandError> {
        let mut on = self.lock();
        if on.as_ref().is_some_and(AgentControl::listening) {
            return Ok(());
        }
        // A listener that ended by itself is put away before a new one starts.
        if let Some(ended) = on.take() {
            ended.stop();
        }
        let control = SocketPlace::of(&self.folder, Build::CURRENT)
            .and_then(|place| AgentControl::start(place, serve, deaf))
            .map_err(|error| error.command_error())?;
        if let Err(error) = engine.set_agent_listening(true) {
            control.stop();
            return Err(error);
        }
        *on = Some(control);
        Ok(())
    }

    /// `AgentControl::stop`, then `engine.set_agent_listening(false)` (which ends the session). Off while off: only
    /// `set_agent_listening(false)`.
    pub(crate) fn turn_off(&self, engine: &Engine) -> Result<(), CommandError> {
        let mut on = self.lock();
        if let Some(control) = on.take() {
            control.stop();
        }
        engine.set_agent_listening(false)
    }

    /// Ends the open session at once: `engine.agent_disconnected(session)` with the session of
    /// `engine.agent_session()` first, so a call the session reads from now on is refused, then
    /// `AgentControl::disconnect`; none open → `NoAgent`. The listener stays on.
    pub(crate) fn disconnect(&self, engine: &Engine) -> Result<(), CommandError> {
        let session = engine.agent_session()?.ok_or(CommandError::NoAgent)?;
        engine.agent_disconnected(session);
        if let Some(control) = self.lock().as_ref() {
            control.disconnect();
        }
        Ok(())
    }

    /// At the quit, before `shut_down`: `turn_off`, its error ignored, so a wait of the session ends by
    /// `AgentDisconnected` at once; only the thread `commander-control` is joined, never `commander-agent`.
    pub(crate) fn quit(&self, engine: &Engine) {
        let _ = self.turn_off(engine);
    }

    fn lock(&self) -> MutexGuard<'_, Option<AgentControl>> {
        self.on.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One connection served by `commander_control::serve(engine, place, BufReader::new(clone), stream)`. A session the
/// engine refuses (`ControlError::Refused`, as when the switch goes off at that moment) ends quietly; an `Io` error
/// is told on stderr through `compose::tell`.
pub(crate) fn serve_on(engine: &Engine, place: AgentPlace, stream: UnixStream) {
    let served = match stream.try_clone() {
        Ok(clone) => serve(engine, place, BufReader::new(clone), stream),
        Err(error) => Err(ControlError::Io(error)),
    };
    if let Err(ControlError::Io(error)) = served {
        tell(&format!("an agent's connection failed: {error}"));
    }
}

/// The body of `commander-control`: `accept` inside `catch_unwind`; when it ended by itself (a run of errors, a panic)
/// and not by `stop`, the open connection is shut both ways, so the agent's stream ends with the session, and only
/// then `deaf` is told, inside `catch_unwind` too.
pub(crate) fn listen(
    incoming: impl Iterator<Item = io::Result<UnixStream>>,
    stopping: &AtomicBool,
    open: &Open,
    serve: &Serve,
    deaf: Deaf,
) {
    let by_itself = catch_unwind(AssertUnwindSafe(|| accept(incoming, stopping, open, serve))).unwrap_or(true);
    if by_itself && !stopping.load(Ordering::SeqCst) {
        shut(open);
        let _ = catch_unwind(AssertUnwindSafe(deaf));
    }
}

/// Accepts until the flag is set; `true` when `ACCEPT_ERRORS` errors came in a row.
pub(crate) fn accept(
    incoming: impl Iterator<Item = io::Result<UnixStream>>,
    stopping: &AtomicBool,
    open: &Open,
    serve: &Serve,
) -> bool {
    let mut errors = 0;
    for incoming in incoming {
        if stopping.load(Ordering::SeqCst) {
            return false;
        }
        let Ok(stream) = incoming else {
            errors += 1;
            if errors == ACCEPT_ERRORS {
                return true;
            }
            continue;
        };
        errors = 0;
        admit(stream, stopping, open, serve);
    }
    false
}

/// Serves `stream` on a thread of its own when no connection is open, refuses it otherwise. The flag is looked at
/// under the lock, so `stop` either sees the stream to shut or the stream is never served.
fn admit(stream: UnixStream, stopping: &AtomicBool, open: &Open, serve: &Serve) {
    let mut slot = open.lock().unwrap_or_else(PoisonError::into_inner);
    if stopping.load(Ordering::SeqCst) {
        return;
    }
    if slot.is_some() {
        drop(slot);
        refuse(stream);
        return;
    }
    let Ok(kept) = stream.try_clone() else { return };
    *slot = Some(kept);
    drop(slot);
    let (slot, serve) = (Arc::clone(open), Arc::clone(serve));
    let session = thread::Builder::new().name("commander-agent".to_owned()).spawn(move || {
        // A panic ends this connection only: the session is dropped while unwinding.
        let _ = catch_unwind(AssertUnwindSafe(|| serve(stream)));
        *slot.lock().unwrap_or_else(PoisonError::into_inner) = None;
    });
    if session.is_err() {
        // The refused spawn dropped the stream; its clone goes with the slot.
        *open.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// Writes the line of a second agent, then shuts the stream both ways; a write that fails is not told.
fn refuse(mut stream: UnixStream) {
    let _ = stream.set_write_timeout(Some(REFUSAL_WRITE));
    let _ = stream.write_all(&another_agent());
    let _ = stream.shutdown(Shutdown::Both);
}

/// Shuts the open connection both ways; `false` when none is open.
fn shut(open: &Open) -> bool {
    let slot = open.lock().unwrap_or_else(PoisonError::into_inner);
    match slot.as_ref() {
        Some(stream) => {
            let _ = stream.shutdown(Shutdown::Both);
            true
        }
        None => false,
    }
}
