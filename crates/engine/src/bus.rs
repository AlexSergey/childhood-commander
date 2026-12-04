use std::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

use commander_core::Event;

/// Fans every event out to every live subscriber; never blocks, drops subscribers whose receiver is gone.
#[derive(Default)]
pub struct EventBus {
    subscribers: Mutex<Vec<Sender<Event>>>,
}

impl EventBus {
    /// A bus with no subscribers.
    pub fn new() -> Self {
        Self::default()
    }

    /// A receiver of every event published from now on.
    pub fn subscribe(&self) -> Receiver<Event> {
        let (sender, receiver) = channel();
        self.lock().push(sender);
        receiver
    }

    /// Sends `event` to every subscriber still listening, in the order of publishing.
    pub fn publish(&self, event: &Event) {
        self.lock().retain(|subscriber| subscriber.send(event.clone()).is_ok());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Sender<Event>>> {
        // A poisoned list is still a valid list of senders.
        self.subscribers.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for EventBus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventBus").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use commander_core::PanelId;

    fn changed(panel: PanelId) -> Event {
        Event::ActivePanelChanged { panel }
    }

    mod negative {
        use super::*;

        #[test]
        fn a_dropped_subscriber_does_not_stop_the_others() {
            let bus = EventBus::new();
            let gone = bus.subscribe();
            let kept = bus.subscribe();
            drop(gone);
            bus.publish(&changed(PanelId::Left));
            assert_eq!(kept.try_recv(), Ok(changed(PanelId::Left)));
            assert_eq!(bus.lock().len(), 1);
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn every_subscriber_receives_every_event_in_order() {
            let bus = EventBus::new();
            let first = bus.subscribe();
            let second = bus.subscribe();
            bus.publish(&changed(PanelId::Left));
            bus.publish(&changed(PanelId::Right));
            for receiver in [first, second] {
                assert_eq!(receiver.try_recv(), Ok(changed(PanelId::Left)));
                assert_eq!(receiver.try_recv(), Ok(changed(PanelId::Right)));
                assert!(receiver.try_recv().is_err());
            }
        }
    }
}
