//! The one channel the engine's events, and the shell's own, reach the UI through.

use std::fmt;
use std::io;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use commander_core::Event;
use tauri::ipc::Channel;

/// Told of each event of the engine once it was forwarded.
pub(crate) type Heard = Box<dyn Fn(&Event) + Send>;

type Current = Arc<Mutex<Option<Channel<Event>>>>;

/// Forwards every event of the engine to the channel the UI gave last; with no channel, events are dropped.
pub(crate) struct EventForwarder {
    current: Current,
}

impl fmt::Debug for EventForwarder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventForwarder").finish_non_exhaustive()
    }
}

impl EventForwarder {
    /// Starts the thread `commander-events`; it ends when the engine's bus is gone. Each event is
    /// forwarded (sent or not), then given to `heard`; after `QuitConfirmed` it calls `quit` once.
    pub(crate) fn start(events: Receiver<Event>, quit: Box<dyn Fn() + Send>, heard: Heard) -> io::Result<Self> {
        let current: Current = Arc::new(Mutex::new(None));
        let shared = Arc::clone(&current);
        thread::Builder::new().name("commander-events".to_owned()).spawn(move || {
            for event in events {
                let quits = event == Event::QuitConfirmed;
                deliver(&shared, event.clone());
                heard(&event);
                if quits {
                    quit();
                }
            }
        })?;
        Ok(Self { current })
    }

    /// Sends one event of the shell's own to the current channel, as the engine's are sent (dropped without one; a
    /// refused send drops the channel).
    pub(crate) fn send(&self, event: Event) {
        deliver(&self.current, event);
    }

    /// Sends the events that follow to `channel` instead of the one before.
    pub(crate) fn replace(&self, channel: Channel<Event>) {
        *self.current.lock().unwrap_or_else(PoisonError::into_inner) = Some(channel);
    }
}

/// Sends `event` to the current channel; without one it is dropped, and a refused send drops the channel unless a
/// newer one replaced it meanwhile.
fn deliver(current: &Current, event: Event) {
    let channel = current.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some(channel) = channel else { return };
    if channel.send(event).is_err() {
        let mut slot = current.lock().unwrap_or_else(PoisonError::into_inner);
        if slot.as_ref().is_some_and(|current| current.id() == channel.id()) {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Sender, channel};

    use commander_core::{Event, PanelId, QuestionId};
    use tauri::ipc::{Channel, InvokeResponseBody};

    use crate::events::{EventForwarder, Heard};
    use crate::test_support::GUARD;

    fn changed(panel: PanelId) -> Event {
        Event::ActivePanelChanged { panel }
    }

    fn activated(item: &str) -> Event {
        Event::MenuActivated { item: item.to_owned() }
    }

    fn no_quit() -> Box<dyn Fn() + Send> {
        Box::new(|| {})
    }

    fn nobody() -> Heard {
        Box::new(|_| {})
    }

    /// A callback that records each call on `called`.
    fn quit_to(called: Sender<()>) -> Box<dyn Fn() + Send> {
        Box::new(move || {
            let _ = called.send(());
        })
    }

    /// A channel that hands each message's JSON to `received`; refuses the send when `accept` is false.
    fn channel_to(received: Sender<String>, accept: bool) -> Channel<Event> {
        Channel::new(move |body| {
            if !accept {
                return Err(tauri::Error::WebviewNotFound);
            }
            if let InvokeResponseBody::Json(json) = body {
                let _ = received.send(json);
            }
            Ok(())
        })
    }

    mod negative {
        use super::*;

        #[test]
        fn send_without_a_channel_drops_the_event() {
            let (_events, source) = channel();
            let forwarder = EventForwarder::start(source, no_quit(), nobody()).unwrap();
            let (received, seen) = channel();

            forwarder.send(activated("m1"));
            forwarder.replace(channel_to(received, true));
            forwarder.send(activated("m2"));

            assert_eq!(seen.recv_timeout(GUARD).unwrap(), r#"{"type":"menu-activated","item":"m2"}"#);
            assert!(seen.try_recv().is_err());
        }

        #[test]
        fn another_event_does_not_quit() {
            let (events, source) = channel();
            let (called, quits) = channel();
            let forwarder = EventForwarder::start(source, quit_to(called), nobody()).unwrap();
            let (received, seen) = channel();
            forwarder.replace(channel_to(received, true));

            events.send(changed(PanelId::Left)).unwrap();
            events.send(Event::QuestionClosed { question: QuestionId::new(1) }).unwrap();
            // The barrier: both events were forwarded, so the thread passed them without calling `quit`.
            seen.recv_timeout(GUARD).unwrap();
            seen.recv_timeout(GUARD).unwrap();

            assert!(quits.try_recv().is_err());
        }

        #[test]
        fn a_refused_send_drops_the_channel() {
            let (events, source) = channel();
            let forwarder = EventForwarder::start(source, no_quit(), nobody()).unwrap();
            let (attempted, attempts) = channel();
            forwarder.replace(Channel::new(move |_| {
                let _ = attempted.send(());
                Err(tauri::Error::WebviewNotFound)
            }));

            events.send(changed(PanelId::Left)).unwrap();
            attempts.recv_timeout(GUARD).unwrap();

            let dropped = (0..1_000_000).any(|_| {
                std::thread::yield_now();
                forwarder.current.lock().unwrap().is_none()
            });
            assert!(dropped);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn every_event_is_heard_also_without_a_channel() {
            let (events, source) = channel();
            let (told, heard) = channel();
            let hear: Heard = Box::new(move |event| told.send(event.clone()).unwrap());
            let _forwarder = EventForwarder::start(source, no_quit(), hear).unwrap();

            events.send(changed(PanelId::Left)).unwrap();
            events.send(changed(PanelId::Right)).unwrap();

            assert_eq!(heard.recv_timeout(GUARD).unwrap(), changed(PanelId::Left));
            assert_eq!(heard.recv_timeout(GUARD).unwrap(), changed(PanelId::Right));
        }

        #[test]
        fn quit_confirmed_is_forwarded_then_quits() {
            let (events, source) = channel();
            let (called, quits) = channel();
            let forwarder = EventForwarder::start(source, quit_to(called), nobody()).unwrap();
            let (received, seen) = channel();
            forwarder.replace(channel_to(received, true));

            events.send(Event::QuitConfirmed).unwrap();

            assert_eq!(seen.recv_timeout(GUARD).unwrap(), r#"{"type":"quit-confirmed"}"#);
            quits.recv_timeout(GUARD).unwrap();
            assert!(quits.try_recv().is_err());
        }

        #[test]
        fn quit_confirmed_without_a_channel_still_quits() {
            let (events, source) = channel();
            let (called, quits) = channel();
            let _forwarder = EventForwarder::start(source, quit_to(called), nobody()).unwrap();

            events.send(Event::QuitConfirmed).unwrap();

            quits.recv_timeout(GUARD).unwrap();
        }

        #[test]
        fn send_forwards_a_shell_event() {
            let (_events, source) = channel();
            let forwarder = EventForwarder::start(source, no_quit(), nobody()).unwrap();
            let (received, seen) = channel();
            forwarder.replace(channel_to(received, true));

            forwarder.send(activated("m3"));

            assert_eq!(seen.recv_timeout(GUARD).unwrap(), r#"{"type":"menu-activated","item":"m3"}"#);
        }

        #[test]
        fn subscribe_forwards_engine_events() {
            let (events, source) = channel();
            let forwarder = EventForwarder::start(source, no_quit(), nobody()).unwrap();
            let (received, seen) = channel();
            forwarder.replace(channel_to(received, true));

            events.send(changed(PanelId::Right)).unwrap();

            let json = seen.recv_timeout(GUARD).unwrap();
            assert!(json.contains("active-panel-changed"), "{json}");
        }

        #[test]
        fn a_refused_send_does_not_drop_a_newer_channel() {
            let (events, source) = channel();
            let forwarder = EventForwarder::start(source, no_quit(), nobody()).unwrap();
            let (attempted, attempts) = channel();
            forwarder.replace(Channel::new(move |_| {
                let _ = attempted.send(());
                Err(tauri::Error::WebviewNotFound)
            }));
            events.send(changed(PanelId::Left)).unwrap();
            attempts.recv_timeout(GUARD).unwrap();
            let (received, seen) = channel();
            forwarder.replace(channel_to(received, true));

            events.send(changed(PanelId::Right)).unwrap();

            seen.recv_timeout(GUARD).unwrap();
        }

        #[test]
        fn a_new_subscribe_replaces_the_channel() {
            let (events, source) = channel();
            let forwarder = EventForwarder::start(source, no_quit(), nobody()).unwrap();
            let (first_received, first_seen) = channel();
            let (second_received, second_seen) = channel();
            forwarder.replace(channel_to(first_received, true));
            forwarder.replace(channel_to(second_received, true));

            events.send(changed(PanelId::Left)).unwrap();

            second_seen.recv_timeout(GUARD).unwrap();
            assert!(first_seen.try_recv().is_err());
        }
    }
}
