//! Going through the pictures of a folder: whose rows they are, the panel's cursor, the picture loaded ahead, the mark,
//! and how many pictures macOS decodes at once.

use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use commander_core::{
    BrowseStep, BrowseView, CancelToken, CommandError, ContentError, Event, FilterRequest, PanelId, PanelView, Place,
    PreviewError, Previews, SelectRequest, SettingUpdate, SettingValue, SortKey, VIEWER_AROUND_SETTING,
    VIEWER_FAILED_GONE, ViewerBody, ViewerId, ViewerMode, ViewerPlace, ViewerRequest, ViewerView, ZoneAct,
};
use commander_engine::{HUNG_VIEWERS, Served};
use commander_testing::{FakeContent, FakeFolderSource, FakePreviews, Gate, MemoryZoneFiles, Node};

use crate::support::{
    Setup, assert_no_event_before_the_barrier, engine_with_previews, next_event, root, until_these_listed_again,
    wait_both_ready,
};
use crate::viewer::helpers::*;

/// How long a test waits for what must come: a guard, never a timing assumption.
const GUARD: Duration = Duration::from_secs(10);

/// The pictures of `home`, in the panel's order: each is as wide as its place in the alphabet.
const PICTURES: [&str; 4] = ["a.png", "b.png", "c.png", "d.png"];

fn in_home(name: &str) -> PathBuf {
    root().join("home").join(name)
}

/// The PNG of `name`: its first letter is its width.
fn picture_of(name: &str) -> Vec<u8> {
    png(width_of(name), 1)
}

fn width_of(name: &str) -> u32 {
    u32::from(name.as_bytes()[0] - b'a') + 1
}

/// An engine whose `home` holds `names` over `content`: a `.png` is a PNG, a `.heic` a HEIC, the rest a text.
fn folder_with(content: FakeContent, previews: Arc<dyn Previews>, names: &[&str]) -> Setup {
    for name in names {
        let bytes = match name.rsplit_once('.') {
            Some((_, "png")) => picture_of(name),
            Some((_, "heic")) => HEIC.to_vec(),
            _ => b"a text".to_vec(),
        };
        content.put(&in_home(name), &bytes);
    }
    let paths: Vec<String> = names.iter().map(|name| format!("home/{name}")).collect();
    let mut tree: Vec<Node<'_>> = paths.iter().map(|path| Node::File(path, 1)).collect();
    tree.push(Node::File("home/zoo/inner.png", 1));
    let setup = engine_with_previews(&tree, content, previews);
    wait_both_ready(&setup);
    setup
}

fn folder(names: &[&str]) -> Setup {
    folder_with(FakeContent::new(), Arc::new(FakePreviews::refusing(PreviewError::Unreadable)), names)
}

fn browse(setup: &Setup, viewer: ViewerId, step: BrowseStep) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::Browse { viewer, step })
}

fn mark(setup: &Setup, viewer: ViewerId) -> Result<(), CommandError> {
    setup.engine.viewer(ViewerRequest::Mark { viewer })
}

/// One step from what is shown; what is shown then, asked for at once.
fn step(setup: &Setup, step: BrowseStep) -> ViewerView {
    browse(setup, shown(setup).unwrap().viewer, step).unwrap();
    shown(setup).unwrap()
}

/// `step`, and what is shown once it was read.
fn step_and_settle(setup: &Setup, way: BrowseStep) -> ViewerView {
    let viewer = step(setup, way).viewer;
    until(setup, |view| view.viewer == viewer && view.body != ViewerBody::Opening)
}

/// The first viewer published, or shown now, that is `wanted`.
fn until(setup: &Setup, wanted: impl Fn(&ViewerView) -> bool) -> ViewerView {
    let mut view = shown(setup).unwrap();
    while !wanted(&view) {
        view = next_viewer(setup).unwrap();
    }
    view
}

/// What is shown once the picture after it is loaded ahead.
fn until_next(setup: &Setup) -> ViewerView {
    let viewer = shown(setup).unwrap().viewer;
    until(setup, |view| view.viewer == viewer && next_of(view).is_some())
}

fn next_of(view: &ViewerView) -> Option<String> {
    let ViewerBody::Image { next, .. } = &view.body else { return None };
    next.clone()
}

/// Nothing was loaded ahead when every thread has ended.
fn assert_nothing_ahead(setup: &Setup) {
    let published = published_to_the_end(setup);
    assert!(published.iter().flatten().all(|view| next_of(view).is_none()), "{published:?}");
    assert_eq!(shown(setup).as_ref().and_then(next_of), None);
}

/// Opens `name` and waits until it was looked at.
fn open_picture(setup: &Setup, name: &str) -> ViewerView {
    open_file(setup, name);
    let viewer = shown(setup).unwrap().viewer;
    until(setup, |view| view.viewer == viewer && view.body != ViewerBody::Opening)
}

fn unmarked(at: u32, of: u32) -> BrowseView {
    BrowseView { at, of, marked: false }
}

fn left(setup: &Setup) -> PanelView {
    setup.engine.snapshot().unwrap().left
}

fn cursor_name(setup: &Setup) -> String {
    let view = left(setup);
    let cursor = view.cursor.unwrap();
    view.rows.entries.iter().find(|entry| entry.id == cursor.entry).unwrap().name.clone()
}

fn selected(setup: &Setup) -> Vec<String> {
    left(setup).rows.entries.into_iter().filter(|entry| entry.selected).map(|entry| entry.name).collect()
}

fn go_around(setup: &Setup) {
    let update = SettingUpdate { key: VIEWER_AROUND_SETTING.to_owned(), value: SettingValue::Toggle(true) };
    setup.engine.update_setting(update).unwrap();
}

fn filter(setup: &Setup, text: &str) {
    setup.engine.filter(PanelId::Left, FilterRequest::Quick { text: text.to_owned() }).unwrap();
}

/// `name` is gone from the folder, and the left panel listed it again.
fn removed(setup: &Setup, name: &str) {
    setup.source.remove(&format!("home/{name}"));
    setup.engine.open_place(PanelId::Left, Place::Home).unwrap();
    until_these_listed_again(setup, &[PanelId::Left]);
}

/// Takes every event of what was done so far, also one whose change is in the snapshot already but which is still to
/// come: events come in the order of their changes.
fn drain(setup: &Setup) {
    for active in [PanelId::Right, PanelId::Left] {
        setup.engine.activate_panel(active).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::ActivePanelChanged { panel } if *panel == active));
    }
}

/// HEICs of `home` in the panel's order.
fn heics(count: usize) -> Vec<String> {
    (0..count).map(|number| format!("{number:02}.heic")).collect()
}

/// A folder of `count` HEICs whose decoder waits at the gate, the first one opened.
fn held_heics(count: usize) -> (Setup, Arc<FakePreviews>, Arc<Gate>) {
    let names = heics(count);
    held_folder(FakeContent::new(), &names.iter().map(String::as_str).collect::<Vec<_>>())
}

/// `names` over `content`, whose decoder waits at the gate, the HEIC `00.heic` opened.
fn held_folder(content: FakeContent, names: &[&str]) -> (Setup, Arc<FakePreviews>, Arc<Gate>) {
    let (previews, gate) = FakePreviews::of(4, 3).held();
    let previews = Arc::new(previews);
    let setup = folder_with(content, Arc::clone(&previews) as _, names);
    open_file(&setup, "00.heic");
    assert!(gate.wait_until_reached());
    (setup, previews, gate)
}

/// Whether the last read of `content` is one of the whole HEIC `path`: its head is asked for by more bytes.
fn is_whole_read(content: &FakeContent, path: &Path) -> bool {
    let len = u64::try_from(HEIC.len()).unwrap();
    content.reads().last().is_some_and(|read| read.path == path && read.len == len)
}

/// Three HEICs, two in the decoder, whose gate is closed, and the third shown: it waits for its turn. What it was read
/// whole for comes by the channel, each time.
fn third_waits() -> (Setup, Arc<FakePreviews>, Arc<Gate>, mpsc::Receiver<()>) {
    let (told, reads) = mpsc::channel();
    let content = FakeContent::new().before_reads(move |content| {
        if is_whole_read(content, &in_home("02.heic")) {
            told.send(()).unwrap();
        }
    });
    let (setup, previews, gate) = held_folder(content, &["00.heic", "01.heic", "02.heic", "z.png"]);
    step(&setup, BrowseStep::Next);
    assert!(previews.wait_until_asked(2));
    step(&setup, BrowseStep::Next);
    assert_eq!(reads.recv_timeout(GUARD), Ok(()), "it is read before its turn comes");
    (setup, previews, gate, reads)
}

/// 51 pictures on a disk that answers nothing until the gate opens, the first one opened.
fn fifty_one_held() -> (Setup, Arc<Gate>) {
    let names: Vec<String> = (0..51).map(|number| format!("{number:02}.png")).collect();
    let (content, gate) = FakeContent::new().held();
    for name in &names {
        content.put(&in_home(name), &png(1, 1));
    }
    let paths: Vec<String> = names.iter().map(|name| format!("home/{name}")).collect();
    let tree: Vec<Node<'_>> = paths.iter().map(|path| Node::File(path, 1)).collect();
    let setup = engine_with_previews(&tree, content, Arc::new(FakePreviews::refusing(PreviewError::Unreadable)));
    wait_both_ready(&setup);
    open_file(&setup, "00.png");
    assert!(gate.wait_until_reached());
    (setup, gate)
}

mod negative {
    use super::*;

    #[test]
    fn next_at_the_last_picture_stays() {
        for (name, way) in [("d.png", BrowseStep::Next), ("a.png", BrowseStep::Previous)] {
            let setup = folder(&PICTURES);
            let opened = open_picture(&setup, name);
            // The first one has a picture after it: nothing is under way once that is told.
            let view = if way == BrowseStep::Previous { until_next(&setup) } else { opened };
            drain(&setup);

            assert_eq!(browse(&setup, view.viewer, way), Ok(()));

            assert_no_event_before_the_barrier(&setup);
            assert_eq!(shown(&setup), Some(view));
            assert_eq!(cursor_name(&setup), name);
        }
    }

    #[test]
    fn the_only_picture_stays_also_when_it_goes_around() {
        let setup = folder(&["a.png", "b.txt"]);
        go_around(&setup);
        let view = open_picture(&setup, "a.png");
        drain(&setup);

        for way in [BrowseStep::Next, BrowseStep::Previous] {
            assert_eq!(browse(&setup, view.viewer, way), Ok(()));
        }

        assert_no_event_before_the_barrier(&setup);
        assert_eq!((shown(&setup), view.browse), (Some(view.clone()), Some(unmarked(1, 1))));
    }

    #[test]
    fn browse_on_a_text_is_refused_unknown_viewer() {
        let setup = folder(&["a.png", "b.txt", "c.png"]);
        open_picture(&setup, "b.txt");
        // Its lines are counted: nothing is under way.
        let view = settled(&setup);
        assert_eq!(view.browse, None);
        drain(&setup);

        assert_eq!(browse(&setup, view.viewer, BrowseStep::Next), Err(CommandError::UnknownViewer));
        assert_eq!(mark(&setup, view.viewer), Err(CommandError::UnknownViewer));

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(shown(&setup), Some(view));
        assert_eq!((cursor_name(&setup).as_str(), selected(&setup).len()), ("b.txt", 0));
    }

    #[test]
    fn browse_of_a_folder_with_a_pictures_name_is_refused() {
        let setup = folder(&["a.png"]);
        setup.content.folder(&in_home("zoo"));

        let view = open_picture(&setup, "zoo");

        assert_eq!(view.browse, None);
        assert_eq!(browse(&setup, view.viewer, BrowseStep::Next), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn browse_after_the_panel_left_the_folder_is_refused() {
        let setup = folder(&PICTURES);
        let view = open_picture(&setup, "b.png");
        let zoo = left(&setup).rows.entries.iter().find(|entry| entry.name == "zoo").unwrap().id;
        setup.engine.open_entry(PanelId::Left, zoo).unwrap();
        next_event(
            &setup.events,
            |event| matches!(event, Event::ViewerChanged { viewer: Some(view) } if view.browse.is_none()),
        );

        assert_eq!(browse(&setup, view.viewer, BrowseStep::Next), Err(CommandError::UnknownViewer));
        assert_eq!(mark(&setup, view.viewer), Err(CommandError::UnknownViewer));

        let after = shown(&setup).unwrap();
        assert_eq!((after.name.as_str(), after.browse), ("b.png", None));
        assert_eq!(selected(&setup), [""; 0]);
    }

    #[test]
    fn a_request_with_the_number_of_the_picture_before_is_refused() {
        let setup = folder(&PICTURES);
        let first = open_picture(&setup, "a.png").viewer;
        let second = step_and_settle(&setup, BrowseStep::Next);
        assert_ne!(second.viewer, first);

        assert_eq!(browse(&setup, first, BrowseStep::Next), Err(CommandError::UnknownViewer));
        assert_eq!(mark(&setup, first), Err(CommandError::UnknownViewer));
        assert_eq!(reload(&setup, first), Err(CommandError::UnknownViewer));
        assert_eq!(set_mode(&setup, first, ViewerMode::Info), Err(CommandError::UnknownViewer));

        let view = shown(&setup).unwrap();
        assert_eq!((view.name.as_str(), view.viewer), ("b.png", second.viewer));
    }

    #[test]
    fn the_next_picture_is_asked_with_numbers_of_its_own() {
        let setup = folder(&PICTURES);
        let answers = |viewer: ViewerId, asked: u32| {
            move |view: &ViewerView| {
                let ViewerBody::Text(body) = &view.body else { return false };
                view.viewer == viewer && body.answers == asked
            }
        };
        let show = |viewer: ViewerId, asked: u32| {
            set_mode(&setup, viewer, ViewerMode::Text).unwrap();
            until(&setup, answers(viewer, 0));
            let at = ViewerPlace::End;
            setup.engine.viewer(ViewerRequest::Show { viewer, at, before: 0, fills: false, asked }).unwrap();
            until(&setup, answers(viewer, asked));
        };
        show(open_picture(&setup, "a.png").viewer, 7);

        show(step_and_settle(&setup, BrowseStep::Next).viewer, 1);
    }

    #[test]
    fn nothing_of_the_picture_before_is_under_the_new_name() {
        let (content, gate) = FakeContent::new().held_at(&in_home("b.png"));
        let setup =
            folder_with(content, Arc::new(FakePreviews::refusing(PreviewError::Unreadable)), &["a.png", "b.png"]);
        let first = open_picture(&setup, "a.png");
        assert_ne!(first.facts, []);

        let view = step(&setup, BrowseStep::Next);

        assert_eq!((view.name.as_str(), &view.body), ("b.png", &ViewerBody::Opening));
        assert_eq!((view.facts.len(), view.notes.len(), view.browse), (0, 0, Some(unmarked(2, 2))));
        assert_eq!(cursor_name(&setup), "b.png", "before its disk answered");
        let (address, ..) = image_of(&first);
        assert_eq!(served(&setup, &address), Served::NotFound, "the one before is let go");
        gate.open();
        let settled = until(&setup, |now| now.viewer == view.viewer && now.body != ViewerBody::Opening);
        assert_eq!((settled.name.as_str(), image_of(&settled).1), ("b.png", Some(2)));
    }

    #[test]
    fn a_picture_that_is_gone_says_so_and_the_next_step_goes_on() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "a.png");
        setup.content.fail(&in_home("b.png"), ContentError::NotFound);

        let gone = step_and_settle(&setup, BrowseStep::Next);

        assert_eq!(
            (gone.name.as_str(), &gone.body, gone.browse),
            ("b.png", &failed(VIEWER_FAILED_GONE), Some(unmarked(2, 4)))
        );
        let after = step_and_settle(&setup, BrowseStep::Next);
        assert_eq!((after.name.as_str(), after.mode, after.browse), ("c.png", ViewerMode::Image, Some(unmarked(3, 4))));
    }

    #[test]
    fn a_shown_picture_that_left_the_folder_goes_on_from_its_place() {
        for (way, expected) in [(BrowseStep::Next, "c.png"), (BrowseStep::Previous, "a.png")] {
            let setup = folder(&PICTURES);
            open_picture(&setup, "b.png");

            removed(&setup, "b.png");

            let view = shown(&setup).unwrap();
            assert_eq!((view.name.as_str(), view.browse), ("b.png", Some(unmarked(2, 4))), "still counted");
            assert_eq!(mark(&setup, view.viewer), Err(CommandError::UnknownViewer), "no other row is marked");
            let after = step(&setup, way);
            assert_eq!((after.name.as_str(), after.browse.map(|place| place.of)), (expected, Some(3)));
        }
    }

    #[test]
    fn a_filtered_picture_is_not_gone_through() {
        let setup = folder(&["a.png", "b1.png", "c1.png", "d.png", "e1.png"]);
        open_picture(&setup, "a.png");

        filter(&setup, "1");

        let view = shown(&setup).unwrap();
        assert_eq!((view.name.as_str(), view.browse), ("a.png", Some(unmarked(1, 4))));
        assert_eq!(mark(&setup, view.viewer), Err(CommandError::UnknownViewer));
        assert_eq!(step(&setup, BrowseStep::Next).name, "b1.png");
        assert_eq!(step(&setup, BrowseStep::Next).name, "c1.png");
        let last = step(&setup, BrowseStep::Next);
        assert_eq!((last.name.as_str(), last.browse), ("e1.png", Some(unmarked(3, 3))));
    }

    #[test]
    fn a_picture_filtered_out_goes_on_from_its_own_place() {
        let setup = folder(&["a1.png", "b1.png", "c.png", "d1.png"]);
        open_picture(&setup, "c.png");

        filter(&setup, "1");

        assert_eq!(shown(&setup).unwrap().browse, Some(unmarked(3, 4)));
        assert_eq!(step(&setup, BrowseStep::Previous).name, "b1.png");
    }

    #[test]
    fn only_two_pictures_are_served_at_a_time() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "a.png");
        let first = until_next(&setup);
        let (a, b) = (image_of(&first).0, next_of(&first).unwrap());
        let address = |name: &str| a.replace("a.png", name);
        for name in ["c.png", "d.png", "zoo"] {
            assert_eq!(served(&setup, &address(name)), Served::NotFound, "{name}");
        }

        step_and_settle(&setup, BrowseStep::Next);
        let second = until_next(&setup);

        assert_eq!(image_of(&second).0, b, "the address it was loaded ahead under");
        assert_eq!(served(&setup, &a), Served::NotFound, "the one before");
        assert_eq!(served(&setup, &b), found(picture_of("b.png"), "image/png"));
        assert_eq!(served(&setup, &next_of(&second).unwrap()), found(picture_of("c.png"), "image/png"));
        assert_eq!(served(&setup, &b.replace("b.png", "d.png")), Served::NotFound);
    }

    #[test]
    fn a_picture_ahead_that_left_for_the_cloud_is_fetched_only_once_it_is_stepped_to() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "a.png");
        let ahead = next_of(&until_next(&setup)).unwrap();
        setup.content.with_facts(&in_home("b.png"), |facts| facts.in_the_cloud = true);

        assert_eq!(served(&setup, &ahead), Served::NotFound);

        let view = step_and_settle(&setup, BrowseStep::Next);
        assert_eq!(image_of(&view).0, ahead);
        assert_eq!(served(&setup, &ahead), found(picture_of("b.png"), "image/png"));
    }

    #[test]
    fn a_next_picture_replaced_since_has_another_address() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "a.png");
        let ahead = next_of(&until_next(&setup)).unwrap();
        setup.content.replace(&in_home("b.png"), &png(77, 1));

        let view = step_and_settle(&setup, BrowseStep::Next);

        let (address, width, _) = image_of(&view);
        assert_eq!(width, Some(77));
        assert_ne!(address, ahead, "the window may hold what was there before");
        assert_eq!(served(&setup, &ahead), Served::NotFound);
        assert_eq!(served(&setup, &address), found(png(77, 1), "image/png"));
    }

    #[test]
    fn no_address_is_given_to_two_pictures_the_folder_gone_around() {
        let setup = folder(&["a.png", "b.png"]);
        go_around(&setup);
        let mut address = image_of(&open_picture(&setup, "a.png")).0;
        until_next(&setup);
        for number in 0..6_u32 {
            let name = if number % 2 == 0 { "b.png" } else { "a.png" };
            setup.content.replace(&in_home(name), &png(100 + number, 1));

            let view = step_and_settle(&setup, BrowseStep::Next);

            let (now, width, _) = image_of(&view);
            assert_eq!(width, Some(100 + number));
            assert_ne!(now, address);
            address = now;
        }
    }

    #[test]
    fn the_token_dies_when_the_viewer_closes_after_browsing() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "a.png");
        until_next(&setup);
        step_and_settle(&setup, BrowseStep::Next);
        let view = until_next(&setup);

        close(&setup).unwrap();

        for address in [image_of(&view).0, next_of(&view).unwrap()] {
            assert_eq!(served(&setup, &address), Served::NotFound);
            assert!(!setup.engine.is_token_alive(address.split('/').nth(3).unwrap()));
        }
    }

    #[test]
    fn a_picture_ahead_that_fails_says_nothing() {
        let refusing = || Arc::new(FakePreviews::refusing(PreviewError::Unreadable));
        let names = ["a.png", "b.png"];
        let gone = folder_with(FakeContent::new(), refusing(), &names);
        gone.content.fail(&in_home("b.png"), ContentError::NotFound);
        let unreadable = folder_with(FakeContent::new(), refusing(), &names);
        unreadable.content.fail_reads(&in_home("b.png"), ContentError::PermissionDenied);
        let panicking = folder_with(FakeContent::new().panicking_at(&in_home("b.png")), refusing(), &names);
        for setup in [gone, unreadable, panicking] {
            let view = open_picture(&setup, "a.png");

            assert_nothing_ahead(&setup);
            assert_eq!(shown(&setup), Some(view), "the picture shown stays");
        }
    }

    #[test]
    fn a_link_ahead_is_not_followed() {
        let setup = folder(&["a.png", "b.png"]);
        setup.content.link(&in_home("b.png"), &in_home("zoo/inner.png"));
        setup.content.put(&in_home("zoo/inner.png"), &png(9, 9));
        open_picture(&setup, "a.png");

        assert_nothing_ahead(&setup);

        assert!(!paths_read(&setup).contains(&in_home("zoo/inner.png")));
    }

    #[test]
    fn nothing_is_loaded_ahead_on_a_phone() {
        let setup = listed();
        let tree = [Node::File("a.png", 1), Node::File("b.png", 1)];
        let source: FakeFolderSource = phone_source(&tree);
        let files = [("/disk/a.png", picture_of("a.png")), ("/disk/b.png", picture_of("b.png"))];
        let files: Vec<(&str, &[u8])> = files.iter().map(|(name, bytes)| (*name, bytes.as_slice())).collect();
        open_phone(&setup, source, MemoryZoneFiles::new(&files));
        let view = open_picture(&setup, "a.png");
        assert_eq!((next_of(&view), view.browse), (None, Some(unmarked(1, 2))));

        let second = step_and_settle(&setup, BrowseStep::Next);

        let (address, width, _) = image_of(&second);
        assert_eq!((second.name.as_str(), width, next_of(&second)), ("b.png", Some(2), None));
        assert_eq!(served(&setup, &address), found(picture_of("b.png"), "image/png"));
    }

    #[test]
    fn an_eject_after_a_step_closes_the_viewer() {
        let setup = listed();
        let zone = plug(&setup, Arc::new(stick_source(&[Node::File("a.png", 1), Node::File("b.png", 1)])));
        for name in ["a.png", "b.png"] {
            setup.content.put(&stick_root().join(name), &picture_of(name));
        }
        open_zone(&setup, zone);
        open_picture(&setup, "a.png");
        let view = step_and_settle(&setup, BrowseStep::Next);

        setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

        assert_eq!(shown(&setup), None);
        assert_eq!(browse(&setup, view.viewer, BrowseStep::Previous), Err(CommandError::UnknownViewer));
        assert_eq!(served(&setup, &image_of(&view).0), Served::NotFound);
    }

    #[test]
    fn fifty_quick_steps_never_find_the_viewer_busy() {
        let (setup, gate) = fifty_one_held();

        for _ in 0..50 {
            step(&setup, BrowseStep::Next);
        }

        let view = shown(&setup).unwrap();
        assert_eq!((view.name.as_str(), view.browse), ("50.png", Some(unmarked(51, 51))));
        gate.open();
        let settled = until(&setup, |view| view.body != ViewerBody::Opening);
        assert_eq!(settled.name, "50.png");
    }

    #[test]
    fn a_step_past_a_read_that_hangs_shows_the_next_picture() {
        let (content, gate) = FakeContent::new().held_at(&in_home("a.png"));
        let setup = folder_with(content, Arc::new(FakePreviews::of(1, 1)), &PICTURES);
        open_file(&setup, "a.png");
        assert!(gate.wait_until_reached());

        let view = step_and_settle(&setup, BrowseStep::Next);

        assert_eq!((view.name.as_str(), image_of(&view).1), ("b.png", Some(2)));
        gate.open();
    }

    #[test]
    fn a_step_with_as_many_reads_hung_as_may_be_waits_and_is_not_refused() {
        let hung = ["a.png", "b.png", "c.png", "d.png", "e.png"];
        let (content, gates) = holding(FakeContent::new(), &hung);
        let names: Vec<&str> = hung.into_iter().chain(["f.png"]).collect();
        let setup = folder_with(content, Arc::new(FakePreviews::of(1, 1)), &names);
        open_file(&setup, "a.png");
        for gate in &gates[..HUNG_VIEWERS] {
            assert!(gate.wait_until_reached());
            step(&setup, BrowseStep::Next);
        }
        assert!(gates[HUNG_VIEWERS].wait_until_reached());

        let view = step(&setup, BrowseStep::Next);

        assert_eq!((view.name.as_str(), &view.body), ("f.png", &ViewerBody::Opening));
        gates[HUNG_VIEWERS].open();
        let view = until(&setup, |view| view.body != ViewerBody::Opening);
        assert_eq!((view.name.as_str(), image_of(&view).1), ("f.png", Some(6)));
        open_gates(&gates);
    }

    #[test]
    fn reads_that_hang_on_one_disk_do_not_stop_the_decodes_of_another() {
        let on_stick = |name: &str| stick_root().join(name);
        let gates = [Arc::new(Gate::new()), Arc::new(Gate::new())];
        let content = {
            let held = [on_stick("a.heic"), on_stick("b.heic")].into_iter().zip(gates.clone()).collect::<Vec<_>>();
            FakeContent::new().before_reads(move |content| {
                for (_, gate) in held.iter().filter(|(path, _)| is_whole_read(content, path)) {
                    gate.wait_or_cancel(&CancelToken::new());
                }
            })
        };
        let setup = folder_with(content, Arc::new(FakePreviews::of(4, 3)), &["a.heic", "b.heic", "c.heic"]);
        plug(&setup, Arc::new(stick_source(&[Node::File("a.heic", 12), Node::File("b.heic", 12)])));
        for name in ["a.heic", "b.heic"] {
            setup.content.put(&on_stick(name), HEIC);
            setup.content.link(&in_home(name), &on_stick(name));
        }
        open_file(&setup, "a.heic");
        assert!(gates[0].wait_until_reached());
        step(&setup, BrowseStep::Next);
        assert!(gates[1].wait_until_reached());

        let view = step_and_settle(&setup, BrowseStep::Next);

        assert_eq!((view.name.as_str(), image_of(&view).1), ("c.heic", Some(4)));
        open_gates(&gates);
    }

    #[test]
    fn a_picture_that_waits_for_its_turn_is_let_go_by_the_info() {
        let (setup, previews, gate, reads) = third_waits();
        let viewer = shown(&setup).unwrap().viewer;

        set_mode(&setup, viewer, ViewerMode::Info).unwrap();
        set_mode(&setup, viewer, ViewerMode::Image).unwrap();

        assert_eq!(reads.recv_timeout(GUARD), Ok(()), "the wait ended with its bytes: they are read again");
        assert_eq!(previews.asked().len(), 2);
        gate.open();
        let view = until(&setup, |view| view.mode == ViewerMode::Image && view.body != ViewerBody::Opening);
        assert_eq!(image_of(&view).1, Some(4), "{view:?}");
        published_to_the_end(&setup);
        assert_eq!(previews.asked().len(), 3);
    }

    #[test]
    fn a_reload_ends_the_wait_for_a_turn() {
        let (setup, previews, gate, reads) = third_waits();

        reload(&setup, shown(&setup).unwrap().viewer).unwrap();

        assert_eq!(reads.recv_timeout(GUARD), Ok(()), "it is read again while no turn has come");
        assert_eq!(previews.asked().len(), 2);
        gate.open();
    }

    #[test]
    fn a_step_from_one_that_waits_for_its_turn_shows_the_next_picture() {
        let (setup, previews, gate, _reads) = third_waits();

        let view = step_and_settle(&setup, BrowseStep::Next);

        assert_eq!((view.name.as_str(), previews.asked().len()), ("z.png", 2));
        assert!(matches!(view.body, ViewerBody::Image { .. }), "{view:?}");
        gate.open();
    }

    #[test]
    fn never_more_than_two_pictures_are_decoded_at_once() {
        let (setup, previews, gate) = held_heics(51);
        assert!(previews.wait_until_asked(1));
        step(&setup, BrowseStep::Next);
        assert!(previews.wait_until_asked(2));

        // The two permits are taken, and nobody gives one back: the arrow is held over the rest.
        for _ in 0..49 {
            step(&setup, BrowseStep::Next);
        }

        assert_eq!(previews.asked().len(), 2, "no step that waits has started a decode");
        gate.open();
        let view = until(&setup, |view| view.body != ViewerBody::Opening);
        assert_eq!((view.name.as_str(), view.mode), ("50.heic", ViewerMode::Image));
        published_to_the_end(&setup);
        assert_eq!((previews.asked().len(), previews.most_at_once()), (3, 2), "the two begun and the one shown");
    }

    #[test]
    fn closing_while_a_picture_waits_for_its_turn_decodes_nothing_more() {
        let (setup, previews, gate) = held_heics(3);
        step(&setup, BrowseStep::Next);
        assert!(previews.wait_until_asked(2));
        step(&setup, BrowseStep::Next);

        close(&setup).unwrap();

        gate.open();
        published_to_the_end(&setup);
        assert_eq!(previews.asked().len(), 2);
    }

    #[test]
    fn a_decoder_that_panics_gives_its_turn_back() {
        let names = heics(5);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let previews = Arc::new(FakePreviews::panicking());
        let setup = folder_with(FakeContent::new(), Arc::clone(&previews) as _, &names);
        open_picture(&setup, "00.heic");

        for _ in 0..4 {
            let view = step_and_settle(&setup, BrowseStep::Next);
            assert!(matches!(view.body, ViewerBody::Failed { .. }), "{view:?}");
        }

        assert_eq!(previews.asked().len(), 5);
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_pictures_come_in_the_panels_order() {
        let setup = folder(&["a.png", "b.txt", "c.PNG", "d.png"]);
        setup.content.put(&in_home("c.PNG"), &png(3, 1));
        setup.engine.sort_by(PanelId::Left, SortKey::Name).unwrap();
        next_event(
            &setup.events,
            |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.rows.entries.last().is_some_and(|last| last.name == "a.png")),
        );

        let first = open_picture(&setup, "d.png");
        let second = step_and_settle(&setup, BrowseStep::Next);
        let third = step_and_settle(&setup, BrowseStep::Next);
        let back = step_and_settle(&setup, BrowseStep::Previous);

        let of = |view: &ViewerView| (view.name.clone(), view.browse, view.panel);
        let expected = |name: &str, at| (name.to_owned(), Some(unmarked(at, 3)), PanelId::Left);
        assert_eq!(
            [of(&first), of(&second), of(&third), of(&back)],
            [expected("d.png", 1), expected("c.PNG", 2), expected("a.png", 3), expected("c.PNG", 2)]
        );
        assert_eq!(image_of(&back).1, Some(3));
    }

    #[test]
    fn a_picture_with_a_texts_name_is_gone_through_from() {
        let setup = folder(&["a.png", "b.txt", "c.png"]);
        setup.content.put(&in_home("b.txt"), &png(5, 5));

        let view = open_picture(&setup, "b.txt");

        assert_eq!(view.browse, Some(unmarked(2, 3)));
        let next = step(&setup, BrowseStep::Next);
        assert_eq!((next.name.as_str(), next.browse), ("c.png", Some(unmarked(2, 2))), "its name is no picture's");
    }

    #[test]
    fn around_goes_from_the_last_to_the_first() {
        let setup = folder(&PICTURES);
        go_around(&setup);
        open_picture(&setup, "d.png");

        assert_eq!(step(&setup, BrowseStep::Next).browse, Some(unmarked(1, 4)));
        assert_eq!(cursor_name(&setup), "a.png");
        assert_eq!(step(&setup, BrowseStep::Previous).browse, Some(unmarked(4, 4)));
        assert_eq!(cursor_name(&setup), "d.png");
    }

    #[test]
    fn the_cursor_is_on_the_picture_shown_after_the_close() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "a.png");
        step(&setup, BrowseStep::Next);
        step(&setup, BrowseStep::Next);

        close(&setup).unwrap();

        assert_eq!((shown(&setup), cursor_name(&setup).as_str()), (None, "c.png"));
        assert_eq!(selected(&setup), [""; 0]);
    }

    #[test]
    fn mark_selects_the_shown_picture_and_leaves_the_cursor() {
        let setup = folder(&PICTURES);
        let viewer = open_picture(&setup, "b.png").viewer;
        cursor_on(&setup, PanelId::Left, "d.png");

        mark(&setup, viewer).unwrap();

        assert_eq!((selected(&setup), cursor_name(&setup).as_str()), (vec!["b.png".to_owned()], "d.png"));
        assert_eq!(shown(&setup).unwrap().browse, Some(BrowseView { at: 2, of: 4, marked: true }));
        mark(&setup, viewer).unwrap();
        assert_eq!((selected(&setup).len(), shown(&setup).unwrap().browse), (0, Some(unmarked(2, 4))));
    }

    #[test]
    fn a_selection_made_elsewhere_is_told() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "a.png");

        setup.engine.select(PanelId::Left, SelectRequest::All).unwrap();

        let view = until(&setup, |view| view.browse.is_some_and(|place| place.marked));
        assert_eq!(view.name, "a.png");
    }

    #[test]
    fn many_steps_in_a_row_read_few_pictures() {
        let (setup, gate) = fifty_one_held();
        for _ in 0..50 {
            step(&setup, BrowseStep::Next);
        }

        gate.open();
        until(&setup, |view| view.body != ViewerBody::Opening);
        published_to_the_end(&setup);

        assert_eq!(paths_read(&setup), [in_home("50.png")], "none between is read");
    }

    #[test]
    fn the_next_picture_has_an_address_and_is_served() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "a.png");

        let next = next_of(&until_next(&setup)).unwrap();

        assert!(next.ends_with("/f/b.png"), "{next}");
        assert_eq!(served(&setup, &next), found(picture_of("b.png"), "image/png"));
    }

    #[test]
    fn going_back_loads_the_one_before_ahead() {
        let setup = folder(&PICTURES);
        open_picture(&setup, "d.png");

        step_and_settle(&setup, BrowseStep::Previous);

        assert!(next_of(&until_next(&setup)).unwrap().ends_with("/f/b.png"));
    }

    #[test]
    fn a_picture_macos_decodes_is_not_prepared_ahead() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let setup = folder_with(FakeContent::new(), Arc::clone(&previews) as _, &["a.png", "b.heic"]);
        open_picture(&setup, "a.png");

        assert_nothing_ahead(&setup);

        assert_eq!(previews.asked(), []);
    }

    #[test]
    fn the_picture_after_a_decoded_one_is_loaded_ahead() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let setup = folder_with(FakeContent::new(), Arc::clone(&previews) as _, &["a.heic", "b.png"]);
        open_picture(&setup, "a.heic");
        let view = until_next(&setup);
        assert_serves_a_png(&setup, &image_of(&view).0);
        let next = next_of(&view).unwrap();

        let after = step_and_settle(&setup, BrowseStep::Next);

        assert_eq!((image_of(&after).0, image_of(&after).1), (next, Some(2)));
        assert_eq!(served(&setup, &image_of(&view).0), Served::NotFound);
    }

    #[test]
    fn a_step_does_not_wait_for_a_decoder() {
        let (previews, gate) = FakePreviews::of(4, 3).held();
        let setup = folder_with(FakeContent::new(), Arc::new(previews), &["a.heic", "b.png"]);
        open_file(&setup, "a.heic");
        assert!(gate.wait_until_reached());

        let view = step_and_settle(&setup, BrowseStep::Next);

        assert_eq!((view.name.as_str(), image_of(&view).1), ("b.png", Some(2)));
        gate.open();
        published_to_the_end(&setup);
        assert_eq!(shown(&setup), Some(view), "the answer of the one before is dropped");
    }

    #[test]
    fn a_link_shows_its_target_and_goes_on_from_the_link() {
        let setup = folder(&["a.png", "b.png", "c.png"]);
        setup.content.link(&in_home("b.png"), &in_home("zoo/inner.png"));
        setup.content.put(&in_home("zoo/inner.png"), &png(9, 9));
        open_picture(&setup, "a.png");

        step(&setup, BrowseStep::Next);
        let target = until(&setup, |view| view.name == "inner.png" && view.body != ViewerBody::Opening);

        assert_eq!((image_of(&target).1, target.browse), (Some(9), Some(unmarked(2, 3))));
        assert_eq!(cursor_name(&setup), "b.png");
        assert_eq!(step(&setup, BrowseStep::Next).name, "c.png");
    }
}
