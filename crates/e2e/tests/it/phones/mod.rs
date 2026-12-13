//! Phones in the composed app: their zones, the words of one that is not ready, and how it comes and goes.

mod browsing;
mod copy_from;
mod copy_to;
mod in_place;
mod lists;
mod moves;
pub(crate) mod support;

use commander_testing::{FakePhone, Node};

fn phone() -> FakePhone {
    FakePhone::new("My phone").with_storage("Internal", 100, 200, &[Node::File("a.jpg", 3)])
}

mod negative {
    use commander_core::Text;
    use commander_testing::PhoneOperation;

    use super::phone;
    use super::support::App;

    fn key(text: &Text) -> &str {
        text.key().as_str()
    }

    #[test]
    fn a_locked_phone_is_one_zone_that_says_why() {
        let (mut app, phone) = (App::start(), phone().locked());

        app.bus.plug(&phone);

        let zones = app.until_phones(&["My phone"]);
        assert_eq!(zones[0].notice.as_ref().map(key), Some("core.source.locked"));
        assert_eq!(zones[0].space, None);
        assert!(app.panels_are_kept());
        app.end(&phone);
    }

    #[test]
    fn opening_it_keeps_the_panel_and_says_the_same() {
        let (mut app, phone) = (App::start(), phone().locked());
        app.bus.plug(&phone);
        let zones = app.until_phones(&["My phone"]);

        let reason = app.refused(&zones[0]);

        assert_eq!(Some(reason), zones[0].notice);
        assert!(app.panels_are_kept());
        app.end(&phone);
    }

    #[test]
    fn an_unplugged_phones_zones_go() {
        let (mut app, phone) = (App::start(), phone());
        app.bus.plug(&phone);
        app.until_phones(&["My phone — Internal"]);

        app.bus.unplug(&phone);

        app.until_phones(&[]);
        assert!(app.panels_are_kept() && app.no_event_says_an_error());
        app.end(&phone);
    }

    #[test]
    fn no_event_or_snapshot_holds_the_serial_number() {
        let (mut app, phone) = (App::start(), phone().with_serial(Some("canary-7f3a")).locked());
        app.bus.plug(&phone);
        let zones = app.until_phones(&["My phone"]);
        let locked = app.snapshot();
        app.refused(&zones[0]);
        app.bus.unlock(&phone);
        app.until_phones(&["My phone — Internal"]);

        let said = serde_json::to_string(&(&app.seen, &locked, app.snapshot())).unwrap();

        assert!(said.contains("My phone"), "the phone is in what was said");
        assert!(!said.contains("canary") && !said.contains("7f3a"), "the serial number is in it");
        app.end(&phone);
    }

    #[test]
    fn no_folder_of_a_phone_is_read_unasked() {
        let (mut app, phone) = (App::start(), phone());
        app.bus.plug(&phone);
        app.until_phones(&["My phone — Internal"]);

        assert!(phone.calls().iter().all(|call| call.operation != PhoneOperation::GetObjectHandles));
        app.end(&phone);
    }
}

mod positive {
    use commander_core::{ByteSize, Space};

    use super::phone;
    use super::support::App;

    #[test]
    fn unlocking_gives_a_zone_per_storage_with_its_space() {
        let (mut app, phone) = (App::start(), phone().with_storage("Card", 1, 2, &[]).locked());
        app.bus.plug(&phone);
        app.until_phones(&["My phone"]);

        app.bus.unlock(&phone);

        let zones = app.until_phones(&["My phone — Card", "My phone — Internal"]);
        for (zone, free, total) in [(&zones[0], 1, 2), (&zones[1], 100, 200)] {
            assert_eq!(zone.space, Some(Space { free: ByteSize::new(free), total: ByteSize::new(total) }));
            assert_eq!(zone.notice, None);
        }
        app.end(&phone);
    }

    #[test]
    fn allowing_access_replaces_the_tab_and_no_event_says_an_error() {
        let (mut app, phone) = (App::start(), phone().leaving_as_failed().locked());
        app.bus.plug(&phone);
        app.until_phones(&["My phone"]);
        let before = phone.objects("Internal")[0].handle;

        app.bus.allow_access(&phone);

        app.until_phones(&["My phone — Internal"]);
        assert!(app.panels_are_kept() && app.no_event_says_an_error());
        assert_ne!(phone.objects("Internal")[0].handle, before, "nothing can be kept by a handle");
        app.end(&phone);
    }
}
