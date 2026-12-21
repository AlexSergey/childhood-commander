use commander_core::{
    ActionId, ByteSize, EntryId, EntryKind, EntryView, Event, FilterView, ListingState, MenuBar, OperationId,
    OperationKind, OperationOutcome, OperationReport, PANEL_COUNTING, PANEL_SAVE_UNLISTABLE, PanelId, PanelView,
    PathStart, PathView, QuestionId, RowWindow, SizeView, Sort, Text, TextKey, VolumeKind, VolumeView, ZoneId,
    ZoneKind, ZoneView, core_text, quit_question,
};

use super::*;

fn here() -> ZoneId {
    ZoneId::new(2)
}

fn elsewhere() -> ZoneId {
    ZoneId::new(3)
}

fn text() -> Text {
    core_text(PANEL_COUNTING)
}

/// A `Ready` view of the folder `segments` in `zone`, its status `status` and one file of size `size`.
fn view(zone: ZoneId, segments: &[&str], status: Text, size: SizeView) -> PanelView {
    let entry = EntryView {
        id: EntryId::new(1),
        name: "a.txt".to_owned(),
        kind: EntryKind::File,
        size,
        extension: Some("txt".to_owned()),
        modified: None,
        hidden: false,
        selected: false,
    };
    PanelView {
        zone,
        space: None,
        folder: PathView {
            segments: segments.iter().map(|segment| (*segment).to_owned()).collect(),
            start: PathStart::default(),
        },
        total: 1,
        rows: RowWindow { first: 0, entries: vec![entry] },
        cursor: None,
        selected: 0,
        sort: Sort::default(),
        listing: ListingState::Ready,
        status,
        stale: false,
        filter: FilterView::default(),
        favourite: None,
    }
}

fn ready(zone: ZoneId, segments: &[&str]) -> PanelView {
    view(zone, segments, Text::new(TextKey::new("core.panel.status").unwrap()), bytes())
}

fn bytes() -> SizeView {
    SizeView::Bytes { bytes: ByteSize::new(3) }
}

fn changed(panel: PanelId, view: PanelView) -> Event {
    Event::PanelChanged { panel, view }
}

fn open_failed(panel: PanelId) -> Event {
    Event::OpenFailed { panel, reason: text() }
}

fn asked() -> Event {
    Event::QuestionAsked { question: Box::new(quit_question().view(QuestionId::new(1))) }
}

fn closed() -> Event {
    Event::QuestionClosed { question: QuestionId::new(1) }
}

fn action_failed() -> Event {
    Event::ActionFailed { action: ActionId::parse("demo.peek").unwrap(), reason: text() }
}

fn finished() -> Event {
    let outcome = OperationOutcome::Done { report: OperationReport::default() };
    Event::operation_finished(OperationId::new(1), OperationKind::Copy, outcome)
}

fn zone(id: ZoneId, mounted: Option<bool>) -> ZoneView {
    ZoneView {
        id,
        kind: ZoneKind::Volume,
        name: "CARD".to_owned(),
        parts: None,
        space: None,
        notice: None,
        volume: mounted.map(|mounted| VolumeView {
            kind: VolumeKind::External,
            read_only: false,
            can_eject: true,
            what: text(),
            mounted,
        }),
    }
}

fn zones(zones: Vec<ZoneView>) -> Event {
    Event::ZonesChanged { zones }
}

/// Every end but `Nothing`, which every event reaches.
fn every_end() -> Vec<End> {
    vec![
        End::Listed { panel: PanelId::Left, from: vec!["home".to_owned()] },
        End::Entered { panel: PanelId::Left, zone: here() },
        End::ActionDone,
        End::Answered { cancel: true },
        End::Answered { cancel: false },
        End::Activated { panel: PanelId::Left },
        End::Program,
        End::Operation,
        End::Settled { panel: PanelId::Left },
        End::Saved { panel: PanelId::Left },
        End::Sorted { panel: PanelId::Left },
        End::ZoneActed { zone: here(), was_mounted: true },
        End::ZoneActed { zone: here(), was_mounted: false },
        End::Arrived { panels: vec![PanelId::Left] },
        End::GoneTo { panel: PanelId::Left },
    ]
}

mod negative {
    use super::*;

    #[test]
    fn no_end_is_reached_by_an_event_it_does_not_wait_for() {
        let menu = Event::MenuChanged { menu: MenuBar::default() };
        let unsettled = view(here(), &["home", "photos"], text(), SizeView::Counting);
        let right = |view: PanelView| changed(PanelId::Right, view);

        for end in every_end() {
            assert!(!end.reached(&menu), "{end:?} by a menu change");
            assert!(!end.reached(&right(ready(here(), &["home", "photos"]))), "{end:?} by the right panel");
            assert!(!end.reached(&open_failed(PanelId::Right)), "{end:?} by the right panel's failure");
            assert!(!end.reached(&Event::ActivePanelChanged { panel: PanelId::Right }), "{end:?} by the right");
            if !matches!(
                end,
                End::Listed { .. }
                    | End::Entered { .. }
                    | End::Sorted { .. }
                    | End::Arrived { .. }
                    | End::GoneTo { .. }
            ) {
                assert!(!end.reached(&changed(PanelId::Left, unsettled.clone())), "{end:?} by an unsettled view");
            }
        }
        let listed = End::Listed { panel: PanelId::Left, from: vec!["home".to_owned()] };
        let entered = End::Entered { panel: PanelId::Left, zone: here() };
        let acted = End::ZoneActed { zone: here(), was_mounted: true };
        // An act on a volume not mounted before it: an eject of one, or a mount.
        let unmounted_before = End::ZoneActed { zone: here(), was_mounted: false };
        let unrelated = zones(vec![zone(here(), Some(false)), zone(elsewhere(), Some(true))]);

        assert!(!listed.reached(&changed(PanelId::Left, ready(here(), &["home"]))));
        assert!(!entered.reached(&changed(PanelId::Left, ready(elsewhere(), &[]))));
        assert!(!acted.reached(&zones(vec![zone(here(), Some(true))])));
        assert!(!acted.reached(&zones(vec![zone(here(), None)])));
        assert!(!acted.reached(&Event::ZoneActFailed { zone: elsewhere(), reason: text() }));
        assert!(!unmounted_before.reached(&unrelated), "an unrelated change while the volume is unmounted");
        assert!(!unmounted_before.reached(&Event::ZoneActFailed { zone: elsewhere(), reason: text() }));
        assert!(!End::Answered { cancel: true }.reached(&asked()));
        assert!(!End::Operation.reached(&asked()));
        assert!(!settled(&unsettled));
    }

    #[test]
    fn arrived_is_not_reached_by_a_loading_view() {
        let arrived = End::Arrived { panels: vec![PanelId::Left, PanelId::Right] };
        for panel in [PanelId::Left, PanelId::Right] {
            let loading = PanelView { listing: ListingState::Loading, ..ready(here(), &["home"]) };
            assert!(!arrived.reached(&changed(panel, loading)), "{panel:?}");
        }
        assert!(!End::Arrived { panels: Vec::new() }.reached(&open_failed(PanelId::Left)));
    }

    #[test]
    fn gone_to_is_not_reached_by_a_loading_view_or_a_close() {
        let gone_to = End::GoneTo { panel: PanelId::Left };
        let loading = PanelView { listing: ListingState::Loading, ..ready(here(), &["home"]) };
        assert!(!gone_to.reached(&changed(PanelId::Left, loading)));
        assert!(!gone_to.reached(&closed()));
    }
}

mod positive {
    use super::*;

    #[test]
    fn arrived_is_reached_by_an_open_failed() {
        let arrived = End::Arrived { panels: vec![PanelId::Left, PanelId::Right] };
        for panel in [PanelId::Left, PanelId::Right] {
            assert!(arrived.reached(&open_failed(panel)), "{panel:?}");
            assert!(arrived.reached(&changed(panel, ready(here(), &["home"]))), "{panel:?}");
            let failed = PanelView { listing: ListingState::Failed, ..ready(here(), &["home"]) };
            assert!(arrived.reached(&changed(panel, failed)), "{panel:?}");
        }
    }

    #[test]
    fn gone_to_is_reached_by_the_listing_its_failure_or_the_dialog_again() {
        let gone_to = End::GoneTo { panel: PanelId::Left };
        assert!(gone_to.reached(&changed(PanelId::Left, ready(here(), &["home", "docs"]))));
        let failed = PanelView { listing: ListingState::Failed, ..ready(here(), &["home"]) };
        assert!(gone_to.reached(&changed(PanelId::Left, failed)));
        assert!(gone_to.reached(&open_failed(PanelId::Left)));
        assert!(gone_to.reached(&asked()));
    }

    #[test]
    fn each_end_is_reached_by_its_event() {
        let left = |view: PanelView| changed(PanelId::Left, view);
        let listed = End::Listed { panel: PanelId::Left, from: vec!["home".to_owned()] };
        let entered = End::Entered { panel: PanelId::Left, zone: here() };
        let acted = End::ZoneActed { zone: here(), was_mounted: true };
        // An act on a volume not mounted before it: an eject of one, or a mount.
        let unmounted_before = End::ZoneActed { zone: here(), was_mounted: false };
        let saved = End::Saved { panel: PanelId::Left };
        let unlistable = core_text(PANEL_SAVE_UNLISTABLE);

        assert!(End::Nothing.reached(&closed()));
        assert!(listed.reached(&left(ready(here(), &["home", "photos"]))));
        assert!(listed.reached(&open_failed(PanelId::Left)));
        assert!(entered.reached(&left(ready(here(), &[]))));
        assert!(entered.reached(&open_failed(PanelId::Left)));
        for event in [asked(), action_failed(), finished()] {
            assert!(End::ActionDone.reached(&event), "{event:?}");
            assert!(End::Answered { cancel: false }.reached(&event), "{event:?}");
            assert!(saved.reached(&event) || matches!(event, Event::ActionFailed { .. }), "{event:?}");
        }
        assert!(End::Answered { cancel: true }.reached(&closed()));
        assert!(End::Activated { panel: PanelId::Left }.reached(&Event::ActivePanelChanged { panel: PanelId::Left }));
        assert!(End::Program.reached(&asked()));
        assert!(End::Operation.reached(&finished()));
        assert!(End::Settled { panel: PanelId::Left }.reached(&left(ready(here(), &["home"]))));
        assert!(saved.reached(&left(view(here(), &["home"], unlistable, bytes()))));
        assert!(End::Sorted { panel: PanelId::Left }.reached(&left(ready(here(), &["home"]))));
        assert!(acted.reached(&Event::ZoneActFailed { zone: here(), reason: text() }));
        assert!(acted.reached(&zones(vec![zone(elsewhere(), Some(true))])));
        assert!(acted.reached(&zones(vec![zone(here(), Some(false))])));
        assert!(unmounted_before.reached(&zones(vec![zone(here(), Some(true))])), "mounted");
        assert!(unmounted_before.reached(&Event::ZoneActFailed { zone: here(), reason: text() }));
        assert!(
            unmounted_before.reached(&zones(vec![zone(elsewhere(), Some(true))])),
            "gone: ejected, or mounted anew"
        );
        assert!(settled(&ready(here(), &["home"])));
    }
}
