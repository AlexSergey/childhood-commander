//! The one channel the engine's events reach the UI through.

use std::fmt;
use std::io;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use commander_core::Event;
use tauri::ipc::Channel;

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
    /// Starts the thread `commander-events`; it ends when the engine's bus is gone.
    pub(crate) fn start(events: Receiver<Event>) -> io::Result<Self> {
        let current: Current = Arc::new(Mutex::new(None));
        let shared = Arc::clone(&current);
        thread::Builder::new().name("commander-events".to_owned()).spawn(move || {
            for event in events {
                let channel = shared.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let Some(channel) = channel else { continue };
                if channel.send(event).is_err() {
                    let mut slot = shared.lock().unwrap_or_else(PoisonError::into_inner);
                    if slot.as_ref().is_some_and(|current| current.id() == channel.id()) {
                        *slot = None;
                    }
                }
            }
        })?;
        Ok(Self { current })
    }

    /// Sends the events that follow to `channel` instead of the one before.
    pub(crate) fn replace(&self, channel: Channel<Event>) {
        *self.current.lock().unwrap_or_else(PoisonError::into_inner) = Some(channel);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Sender, channel};
    use std::time::Duration;

    use commander_core::{Event, PanelId};
    use tauri::ipc::{Channel, InvokeResponseBody};

    use crate::events::EventForwarder;

    const WAIT: Duration = Duration::from_secs(5);

    fn changed(panel: PanelId) -> Event {
        Event::ActivePanelChanged { panel }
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
        fn a_refused_send_drops_the_channel() {
            let (events, source) = channel();
            let forwarder = EventForwarder::start(source).unwrap();
            let (attempted, attempts) = channel();
            forwarder.replace(Channel::new(move |_| {
                let _ = attempted.send(());
                Err(tauri::Error::WebviewNotFound)
            }));

            events.send(changed(PanelId::Left)).unwrap();
            attempts.recv_timeout(WAIT).unwrap();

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
        fn subscribe_forwards_engine_events() {
            let (events, source) = channel();
            let forwarder = EventForwarder::start(source).unwrap();
            let (received, seen) = channel();
            forwarder.replace(channel_to(received, true));

            events.send(changed(PanelId::Right)).unwrap();

            let json = seen.recv_timeout(WAIT).unwrap();
            assert!(json.contains("active-panel-changed"), "{json}");
        }

        #[test]
        fn a_refused_send_does_not_drop_a_newer_channel() {
            let (events, source) = channel();
            let forwarder = EventForwarder::start(source).unwrap();
            let (attempted, attempts) = channel();
            forwarder.replace(Channel::new(move |_| {
                let _ = attempted.send(());
                Err(tauri::Error::WebviewNotFound)
            }));
            events.send(changed(PanelId::Left)).unwrap();
            attempts.recv_timeout(WAIT).unwrap();
            let (received, seen) = channel();
            forwarder.replace(channel_to(received, true));

            events.send(changed(PanelId::Right)).unwrap();

            seen.recv_timeout(WAIT).unwrap();
        }

        #[test]
        fn a_new_subscribe_replaces_the_channel() {
            let (events, source) = channel();
            let forwarder = EventForwarder::start(source).unwrap();
            let (first_received, first_seen) = channel();
            let (second_received, second_seen) = channel();
            forwarder.replace(channel_to(first_received, true));
            forwarder.replace(channel_to(second_received, true));

            events.send(changed(PanelId::Left)).unwrap();

            second_seen.recv_timeout(WAIT).unwrap();
            assert!(first_seen.try_recv().is_err());
        }
    }
}
