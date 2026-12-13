//! The lists of names saved on a phone, loaded in the composed app.

use commander_core::{PANEL_LIST_LOADED, PanelId, TextArg, core_text};
use commander_testing::{FakePhone, Node, PhoneOperation as Op};

use super::support::App;

mod positive {
    use super::*;

    #[test]
    fn a_saved_list_on_the_phone_selects_its_names() {
        // The Mac has a list of the same path too, which names another file.
        let mut app = App::with(&[Node::File("sandbox/home/a.txt", 3), Node::File("sandbox/home/list.txt", 1)]);
        std::fs::write(app.home.join("list.txt"), "a.txt").unwrap();
        let home = app.home.to_str().unwrap().trim_start_matches('/').to_owned();
        let below = |name: &str| format!("{home}/{name}");
        let [text, photo, film, list] = ["a.txt", "b.jpg", "c.mp4", "list.txt"].map(below);
        let nodes = [Node::File(&text, 3), Node::File(&photo, 5), Node::File(&film, 7), Node::File(&list, 1)];
        let lines = format!("b.jpg\n/{film}\ngone.jpg\n");
        let phone = FakePhone::new("My phone")
            .with_storage("Internal", 1000, 2000, &nodes)
            .with_content(&format!("Internal/{list}"), lines.as_bytes());
        app.bus.plug(&phone);
        let zone = app.until_phones(&["My phone — Internal"]).remove(0);
        app.open(PanelId::Left, &zone, &home.split('/').collect::<Vec<_>>());

        app.engine().load_selection(PanelId::Left, app.row(PanelId::Left, "list.txt")).unwrap();

        let loaded = core_text(PANEL_LIST_LOADED).with("count", TextArg::Count(1)).with("selected", TextArg::Count(2));
        let view = app.until_panel(PanelId::Left, |view| view.status == loaded);
        let selected = view.rows.entries.iter().filter(|entry| entry.selected).map(|entry| entry.name.as_str());
        assert_eq!(selected.collect::<Vec<_>>(), ["b.jpg", "c.mp4"]);
        let changes = [Op::DeleteObject, Op::SendObjectInfo, Op::SendObject, Op::SetPropertyValue, Op::MoveObject];
        assert!(phone.calls().iter().all(|call| !changes.contains(&call.operation)));
        app.end(&phone);
    }
}
