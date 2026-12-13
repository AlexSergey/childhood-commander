//! A phone's storages browsed in the composed app, and what is refused on them.

use commander_core::{PanelId, PanelView, SizeView, ZoneView};
use commander_testing::{FakePhone, Node, PhoneOperation as Op};

use super::support::App;

const LEFT: PanelId = PanelId::Left;
const RIGHT: PanelId = PanelId::Right;

/// The names of a listed folder.
fn names(view: &PanelView) -> Vec<&str> {
    view.rows.entries.iter().map(|entry| entry.name.as_str()).collect()
}

fn size_of(view: &PanelView, name: &str) -> SizeView {
    view.rows.entries.iter().find(|entry| entry.name == name).unwrap().size
}

/// Plugs `phone` in and gives its one zone.
fn plugged(app: &mut App, phone: &FakePhone, name: &str) -> ZoneView {
    app.bus.plug(phone);
    app.until_phones(&[name]).remove(0)
}

/// Whether nothing that came changes the phone or reads a file's content.
fn only_lists(phone: &FakePhone) -> bool {
    let lists = [
        Op::GetDeviceInfo,
        Op::OpenSession,
        Op::GetStorageIds,
        Op::GetStorageInfo,
        Op::GetObjectHandles,
        Op::GetObjectInfo,
        Op::GetPropertyValue,
        Op::GetPropertyList,
    ];
    phone.calls().iter().all(|call| lists.contains(&call.operation))
}

mod negative {
    use std::path::Path;

    use super::*;
    use commander_core::{
        Arg, CommandError, FolderArg, Output, PANEL_ZONE_GONE, Placeholder, UserCommandDraft, UserCommandId,
        UserCommandsEdit, core_text,
    };

    /// The app with `a.txt`, `list.txt` and `photos` in the sandbox's home, the left panel on a phone in a folder of the
    /// very same path that holds the very same names, the right one at home.
    struct Twins {
        app: App,
        phone: FakePhone,
        zone: ZoneView,
    }

    impl Twins {
        fn new() -> Self {
            let mut app = App::with(&[
                Node::File("sandbox/home/a.txt", 3),
                Node::File("sandbox/home/list.txt", 5),
                Node::File("sandbox/home/photos/b.jpg", 4),
            ]);
            std::fs::write(app.home.join("list.txt"), "a.txt").unwrap();
            let home = app.home.to_str().unwrap().trim_start_matches('/').to_owned();
            let below = |name: &str| format!("{home}/{name}");
            let (text, list, photo) = (below("a.txt"), below("list.txt"), below("photos/b.jpg"));
            let nodes = [Node::File(&text, 3), Node::File(&list, 5), Node::File(&photo, 4)];
            let phone = FakePhone::new("My phone").with_storage("Internal", 1000, 2000, &nodes);
            let zone = plugged(&mut app, &phone, "My phone — Internal");
            let names: Vec<&str> = home.split('/').collect();
            let view = app.open(LEFT, &zone, &names);
            assert_eq!(super::names(&view), ["..", "photos", "a.txt", "list.txt"]);
            Self { app, phone, zone }
        }

        #[track_caller]
        fn end(self) {
            assert!(only_lists(&self.phone), "{:?}", self.phone.calls());
            self.app.end(&self.phone);
        }
    }

    #[test]
    fn a_user_command_on_the_phone_starts_nothing() {
        let twins = Twins::new();
        let command = UserCommandDraft {
            id: None,
            name: "Touch".to_owned(),
            program: Path::new("/usr/bin/touch").to_path_buf(),
            args: vec![Arg::Placeholder { placeholder: Placeholder::CursorPath }],
            folder: FolderArg::ActiveFolder,
            output: Output::Hidden,
            group: None,
        };
        twins.app.engine().edit_user_commands(UserCommandsEdit::SaveCommand { command }).unwrap();
        twins.app.point_at(LEFT, "a.txt");

        let answer = twins.app.engine().run_user_command(UserCommandId::new(1), LEFT);

        assert!(matches!(answer, Err(CommandError::NotOnDisk { .. })), "{answer:?}");
        assert_eq!(twins.app.programs.invocations(), []);
        twins.end();
    }

    #[test]
    fn unplugged_while_shown_the_panel_goes_home() {
        let mut twins = Twins::new();
        let right = twins.app.snapshot().right;

        twins.app.bus.unplug(&twins.phone);

        let view = twins.app.until_panel(LEFT, |view| view.zone != twins.zone.id && view.total > 0);
        assert_eq!((names(&view), &view.folder), (vec!["..", "photos", "a.txt", "list.txt"], &right.folder));
        assert_eq!(view.status, core_text(PANEL_ZONE_GONE), "it says why");
        assert_eq!(twins.app.snapshot().right.folder, right.folder);
        twins.end();
    }
}

mod positive {
    use commander_core::{BreakdownRequest, ByteSize, Event, SelectRequest, SizeScope};

    use super::*;

    fn counted(bytes: u64) -> SizeView {
        SizeView::Counted { bytes: ByteSize::new(bytes), partial: false }
    }

    fn phone(name: &str, nodes: &[Node<'_>]) -> FakePhone {
        FakePhone::new(name).with_storage("Internal", 10_000, 20_000, nodes)
    }

    const TREE: [Node<'static>; 4] = [
        Node::File("DCIM/Camera/1.jpg", 30),
        Node::File("DCIM/Camera/2.jpg", 40),
        Node::File("DCIM/cover.jpg", 5),
        Node::File("note.txt", 3),
    ];

    #[test]
    fn a_phone_is_browsed_down_and_up() {
        let (mut app, phone) = (App::start(), phone("My phone", &TREE));
        let zone = plugged(&mut app, &phone, "My phone — Internal");

        assert_eq!(names(&app.open(LEFT, &zone, &[])), ["DCIM", "note.txt"]);
        assert_eq!(names(&app.open(LEFT, &zone, &["DCIM", "Camera"])), ["..", "1.jpg", "2.jpg"]);
        app.engine().open_parent(LEFT).unwrap();
        let view = app.until_shown(LEFT, &zone, &["DCIM"]);
        assert_eq!(names(&view), ["..", "Camera", "cover.jpg"]);
        assert_eq!(view.cursor.unwrap().index, 1, "on the folder that was left");
        app.engine().open_parent(LEFT).unwrap();
        app.until_shown(LEFT, &zone, &[]);

        assert!(only_lists(&phone));
        app.end(&phone);
    }

    #[test]
    fn the_free_space_follows_a_listing_of_the_root() {
        let (mut app, phone) = (App::start(), phone("My phone", &TREE));
        let zone = plugged(&mut app, &phone, "My phone — Internal");
        app.open(LEFT, &zone, &["DCIM"]);
        phone.add_on_phone("Internal", Node::File("film.mp4", 4000));

        app.engine().open_parent(LEFT).unwrap();

        let free = ByteSize::new(6000);
        app.until_panel(LEFT, |view| view.zone == zone.id && view.space.is_some_and(|space| space.free == free));
        app.end(&phone);
    }

    #[test]
    fn folder_sizes_and_the_breakdown_count_a_phones_tree() {
        let (mut app, phone) = (App::start(), phone("My phone", &TREE));
        let zone = plugged(&mut app, &phone, "My phone — Internal");
        app.open(LEFT, &zone, &[]);

        app.engine().size_folders(LEFT, SizeScope::All).unwrap();
        app.until_panel(LEFT, |view| size_of(view, "DCIM") == counted(75));

        app.engine().breakdown(BreakdownRequest::Show { panel: LEFT }).unwrap();
        let view = loop {
            if let Event::BreakdownChanged { breakdown: Some(view) } = app.next()
                && view.total == counted(75)
            {
                break view;
            }
        };
        assert_eq!(view.lines.iter().map(|line| line.name.as_str()).collect::<Vec<_>>(), ["Camera", "cover.jpg"]);
        assert!(only_lists(&phone));
        app.end(&phone);
    }

    #[test]
    fn two_phones_compare_side_by_side() {
        let mut app = App::start();
        let one = phone("One", &[Node::File("x/same.jpg", 3), Node::File("x/only.jpg", 4)]);
        let two = phone("Two", &[Node::File("x/same.jpg", 3)]);
        app.bus.plug(&one);
        app.bus.plug(&two);
        let zones = app.until_phones(&["One — Internal", "Two — Internal"]);
        app.open(LEFT, &zones[0], &["x"]);
        app.open(RIGHT, &zones[1], &["x"]);
        app.engine().select(LEFT, SelectRequest::None).unwrap();

        app.engine().compare_panels().unwrap();
        app.confirm();

        let view = app.until_panel(LEFT, |view| view.selected > 0);
        let selected = |view: &PanelView| -> Vec<String> {
            view.rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.clone()).collect()
        };
        assert_eq!(selected(&view), ["only.jpg"]);
        assert_eq!(app.snapshot().right.selected, 0);
        app.end_all(&[&one, &two]);
    }
}
