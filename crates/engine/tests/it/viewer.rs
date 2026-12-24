//! The viewer through the engine's public API: the file under the cursor opens at once, its info comes from a thread of
//! its own, and closing it, another file, its zone's end and shutdown end it whatever its disk does.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::TryRecvError;

use crate::support::{
    Setup, assert_no_event_before_the_barrier, connect_phone, connect_phone_over, engine_with_previews, next_event,
    phone_key, root, wait_both_ready, zones_where,
};
use commander_content::ENCODINGS;
use commander_core::{
    BREAKDOWN_UNREADABLE, ByteSize, CancelToken, CommandError, ContentError, CoreKey, CursorMove, Event, FactView,
    FolderSource, LineEndings, ListingState, PanelId, Picture, PreviewError, Previews, SortKey, SourceError, Tally,
    Text, TextArg, TextBody, TextRow, Timestamp, VIEWER_ENDINGS_NONE, VIEWER_FACT_CREATED, VIEWER_FACT_DIMENSIONS,
    VIEWER_FACT_DIMENSIONS_VALUE, VIEWER_FACT_ENCODING, VIEWER_FACT_ENDINGS, VIEWER_FACT_GROUP, VIEWER_FACT_HOLDS,
    VIEWER_FACT_HOLDS_VALUE, VIEWER_FACT_KIND, VIEWER_FACT_LINES, VIEWER_FACT_LINK, VIEWER_FACT_MODIFIED,
    VIEWER_FACT_NAME, VIEWER_FACT_OWNER, VIEWER_FACT_PERMISSIONS, VIEWER_FACT_SIZE, VIEWER_FACT_VALUE,
    VIEWER_FAILED_CHANGING, VIEWER_FAILED_GONE, VIEWER_FAILED_PERMISSION, VIEWER_FAILED_PHONE_TOO_LARGE,
    VIEWER_FAILED_PICTURE, VIEWER_FAILED_UNREADABLE, VIEWER_KIND_DRAWN, VIEWER_KIND_FOLDER, VIEWER_KIND_LINK,
    VIEWER_KIND_PICTURE, VIEWER_KIND_TEXT, VIEWER_NOTE_CHANGED, VIEWER_NOTE_GROWN, VIEWER_NOTE_LINK,
    VIEWER_NOTE_SCALED, ViewerBody, ViewerId, ViewerMode, ViewerRequest, ViewerView, VolumeInfo, VolumeKind, ZoneAct,
    ZoneId, ZoneInfo, ZoneKey, ZoneKind, core_text,
};
use commander_engine::Served;
use commander_testing::{
    ContentRead, FakeContent, FakeFolderSource, FakePreviews, Gate, MemoryZoneFiles, Node, ZoneCall, startup_disk,
};
use helpers::*;

#[cfg(test)]
pub(crate) mod helpers {
    use super::*;

    pub(crate) const TREE: &[Node<'_>] = &[
        Node::File("home/a.txt", 5),
        Node::File("home/b.txt", 6),
        Node::File("home/c.txt", 1),
        Node::File("home/docs/inner.txt", 1),
        Node::File("home/link", 1),
    ];

    /// An engine on `TREE` over `content`, both panels listed at `home`; `a.txt` holds `hello`, `b.txt` `second`.
    pub(crate) fn listed_over(content: FakeContent) -> Setup {
        listed_with(content, Arc::new(FakePreviews::refusing(PreviewError::Unreadable)))
    }

    /// `listed_over` whose pictures `previews` decodes; the others have none decoded.
    pub(crate) fn listed_with(content: FakeContent, previews: Arc<dyn Previews>) -> Setup {
        listed_by(content, |content| engine_with_previews(TREE, content, previews))
    }

    /// `listed_over` the engine that `engine` makes.
    pub(crate) fn listed_by(content: FakeContent, engine: impl FnOnce(FakeContent) -> Setup) -> Setup {
        content.put(&root().join("home/a.txt"), b"hello");
        content.put(&root().join("home/b.txt"), b"second");
        content.put(&root().join("home/c.txt"), b"c");
        content.folder(&root().join("home/docs"));
        content.link(&root().join("home/link"), Path::new("a.txt"));
        let setup = engine(content);
        wait_both_ready(&setup);
        setup
    }

    pub(crate) fn listed() -> Setup {
        listed_over(FakeContent::new())
    }

    /// Moves the cursor of `panel` to `name`.
    pub(crate) fn cursor_on(setup: &Setup, panel: PanelId, name: &str) {
        let snapshot = setup.engine.snapshot().unwrap();
        let view = if panel == PanelId::Left { snapshot.left } else { snapshot.right };
        let entry = view.rows.entries.iter().find(|entry| entry.name == name).unwrap().id;
        setup.engine.move_cursor(panel, CursorMove::To { entry }).unwrap();
    }

    pub(crate) fn open(setup: &Setup) -> Result<(), CommandError> {
        setup.engine.viewer(ViewerRequest::Open { panel: PanelId::Left })
    }

    /// Opens `name` of the left panel.
    pub(crate) fn open_file(setup: &Setup, name: &str) {
        cursor_on(setup, PanelId::Left, name);
        open(setup).unwrap();
    }

    pub(crate) fn close(setup: &Setup) -> Result<(), CommandError> {
        setup.engine.viewer(ViewerRequest::Close)
    }

    pub(crate) fn reload(setup: &Setup, viewer: ViewerId) -> Result<(), CommandError> {
        setup.engine.viewer(ViewerRequest::Reload { viewer })
    }

    pub(crate) fn set_mode(setup: &Setup, viewer: ViewerId, mode: ViewerMode) -> Result<(), CommandError> {
        setup.engine.viewer(ViewerRequest::SetMode { viewer, mode })
    }

    /// The number of the next request for a place: each has a higher one than those before.
    pub(crate) fn next_asked() -> u32 {
        thread_local!(static ASKED: Cell<u32> = const { Cell::new(0) });
        ASKED.set(ASKED.get() + 1);
        ASKED.get()
    }

    /// `body` whose rows answer no request, whichever they do.
    pub(crate) fn unasked(mut body: ViewerBody) -> ViewerBody {
        match &mut body {
            ViewerBody::Text(body) => (body.answers, body.gone) = (0, 0),
            ViewerBody::Hex(body) => (body.answers, body.gone) = (0, 0),
            ViewerBody::Table(body) => (body.answers, body.gone) = (0, 0),
            ViewerBody::Tree(body) => (body.answers, body.gone) = (0, 0),
            _ => {}
        }
        body
    }

    /// The next viewer published, `None` for a closed one.
    pub(crate) fn next_viewer(setup: &Setup) -> Option<ViewerView> {
        let event = next_event(&setup.events, |event| matches!(event, Event::ViewerChanged { .. }));
        let Event::ViewerChanged { viewer } = event else { unreachable!("only viewers are awaited") };
        viewer
    }

    /// The next viewer whose body is no longer `Opening`; a text once its lines are counted.
    pub(crate) fn settled(setup: &Setup) -> ViewerView {
        loop {
            let view = first_shown(setup);
            if !matches!(view.body, ViewerBody::Text(_)) || value_of(&view, VIEWER_FACT_LINES).is_some() {
                return view;
            }
        }
    }

    /// The next viewer whose body is no longer `Opening`, a text also before its lines are counted.
    pub(crate) fn first_shown(setup: &Setup) -> ViewerView {
        loop {
            let view = next_viewer(setup).expect("an open viewer");
            if view.body != ViewerBody::Opening {
                return view;
            }
        }
    }

    pub(crate) fn shown(setup: &Setup) -> Option<ViewerView> {
        setup.engine.snapshot().unwrap().viewer
    }

    /// Every viewer published until the engine has shut down and each of its threads has ended: nothing comes later.
    pub(crate) fn published_to_the_end(setup: &Setup) -> Vec<Option<ViewerView>> {
        setup.engine.shutdown();
        let viewers = setup.events.try_iter().filter_map(|event| match event {
            Event::ViewerChanged { viewer } => Some(viewer),
            _ => None,
        });
        viewers.collect()
    }

    pub(crate) fn failed(reason: CoreKey) -> ViewerBody {
        ViewerBody::Failed { reason: core_text(reason) }
    }

    pub(crate) fn info() -> ViewerBody {
        ViewerBody::Info { preview: None, quick_look: true }
    }

    /// The info of what is on a phone: the Quick Look panel reads none of it.
    pub(crate) fn info_of_a_phone() -> ViewerBody {
        ViewerBody::Info { preview: None, quick_look: false }
    }

    pub(crate) fn fact(label: CoreKey, value: TextArg) -> FactView {
        FactView { label: core_text(label), value: core_text(VIEWER_FACT_VALUE).with("value", value) }
    }

    /// The kind the info tells.
    pub(crate) fn kind_of(view: &ViewerView) -> Option<Text> {
        let label = core_text(VIEWER_FACT_KIND);
        view.facts.iter().find(|fact| fact.label == label).map(|fact| fact.value.clone())
    }

    /// The value of the fact `label`, which stands at most once.
    pub(crate) fn value_of(view: &ViewerView, label: CoreKey) -> Option<Text> {
        let label = core_text(label);
        let mut values = view.facts.iter().filter(|fact| fact.label == label).map(|fact| fact.value.clone());
        let value = values.next();
        assert_eq!(values.next(), None, "{label:?} stands twice");
        value
    }

    /// The value a fact has when it is `arg` as it is.
    pub(crate) fn plain(arg: TextArg) -> Text {
        core_text(VIEWER_FACT_VALUE).with("value", arg)
    }

    pub(crate) fn a_path(path: &Path) -> Text {
        plain(TextArg::Path(path.to_string_lossy().into_owned()))
    }

    pub(crate) fn link_note(name: &str) -> Text {
        core_text(VIEWER_NOTE_LINK).with("name", TextArg::Text(name.to_owned()))
    }

    pub(crate) fn paths_read(setup: &Setup) -> Vec<PathBuf> {
        setup.content.reads().into_iter().map(|read| read.path).collect()
    }

    /// Opens the root of a phone that lists `source` and reads `files`.
    pub(crate) fn open_phone(setup: &Setup, source: FakeFolderSource, files: MemoryZoneFiles) -> Arc<MemoryZoneFiles> {
        let files = Arc::new(files);
        let (phone, _) = connect_phone_over(setup, source);
        setup.zones.set_files(&phone_key(), Arc::clone(&files) as _);
        open_zone(setup, phone);
        files
    }

    pub(crate) fn phone_source(tree: &[Node<'_>]) -> FakeFolderSource {
        FakeFolderSource::new(&root(), tree).unwrap()
    }

    pub(crate) fn stick_root() -> &'static Path {
        Path::new("/Volumes/STICK")
    }

    pub(crate) fn stick_key() -> ZoneKey {
        ZoneKey::new("/Volumes/STICK")
    }

    /// Plugs in a removable volume read through `source`; its zone once the engine has it.
    pub(crate) fn plug(setup: &Setup, source: Arc<dyn FolderSource>) -> ZoneId {
        plug_as(VolumeKind::Removable, setup, source)
    }

    /// `plug` for a volume of another kind.
    pub(crate) fn plug_as(kind: VolumeKind, setup: &Setup, source: Arc<dyn FolderSource>) -> ZoneId {
        let acts = kind.acts().to_vec();
        let volume = VolumeInfo { kind, read_only: false, device: "disk4".to_owned(), acts, uuid: None };
        let info = ZoneInfo {
            key: stick_key(),
            kind: ZoneKind::Volume,
            volume: Some(volume),
            ..startup_disk(stick_root(), "STICK")
        };
        setup.zones.add(info, source);
        let zones = zones_where(&setup.events, |zones| zones.iter().any(|zone| zone.name == "STICK"));
        zones.iter().find(|zone| zone.name == "STICK").unwrap().id
    }

    pub(crate) fn stick_source(tree: &[Node<'_>]) -> FakeFolderSource {
        FakeFolderSource::new(stick_root(), tree).unwrap()
    }

    /// Opens the root of `zone` in the left panel and waits until it is listed.
    pub(crate) fn open_zone(setup: &Setup, zone: ZoneId) {
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.zone == zone && view.listing == ListingState::Ready)
        });
    }

    /// Opens the folder `docs` of the stick, read through `source`.
    pub(crate) fn open_docs_of_the_stick(setup: &Setup, source: FakeFolderSource) {
        setup.content.folder(&stick_root().join("docs"));
        let zone = plug(setup, Arc::new(source));
        open_zone(setup, zone);
        open_file(setup, "docs");
    }

    /// Four entries of the left panel.
    pub(crate) const HUNG: [&str; 4] = ["a.txt", "b.txt", "docs", "link"];

    /// `content` with each of `names` in `home` held at a gate of its own.
    pub(crate) fn holding(content: FakeContent, names: &[&str]) -> (FakeContent, Vec<Arc<Gate>>) {
        names.iter().fold((content, Vec::new()), |(content, mut gates), name| {
            let (content, gate) = content.held_at(&root().join("home").join(name));
            gates.push(gate);
            (content, gates)
        })
    }

    pub(crate) fn open_gates(gates: &[Arc<Gate>]) {
        for gate in gates {
            gate.open();
        }
    }

    /// What is said of a file that waited for its place in vain.
    pub(crate) fn busy() -> ViewerBody {
        ViewerBody::Failed { reason: CommandError::ViewerBusy.text() }
    }

    /// `settled`, of a file that waited for its place, which may have been said by then.
    pub(crate) fn settled_after_a_wait(setup: &Setup) -> ViewerView {
        std::iter::repeat_with(|| settled(setup)).find(|view| view.body != busy()).unwrap()
    }

    /// Four viewers closed while their disk does not answer, the cursor on a file that does.
    pub(crate) fn listed_with_four_hung() -> (Setup, Vec<Arc<Gate>>) {
        let (content, gates) = holding(FakeContent::new(), &HUNG);
        let setup = listed_over(content);
        for (name, gate) in HUNG.iter().zip(&gates) {
            open_file(&setup, name);
            assert!(gate.wait_until_reached());
            close(&setup).unwrap();
            while next_viewer(&setup).is_some() {}
        }
        cursor_on(&setup, PanelId::Left, "c.txt");
        (setup, gates)
    }

    /// `a.txt` gets three bytes more right before its first read.
    pub(crate) fn growing_once() -> FakeContent {
        let grown = AtomicBool::new(false);
        FakeContent::new().before_reads(move |content| {
            if !grown.swap(true, Ordering::SeqCst) {
                content.grow(&root().join("home/a.txt"), b" 12");
            }
        })
    }

    /// The first bytes of a PNG of `width` x `height`, which is all the engine reads of it.
    pub(crate) fn png(width: u32, height: u32) -> Vec<u8> {
        let header = [b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".as_slice(), &width.to_be_bytes(), &height.to_be_bytes()];
        [header.concat(), vec![8, 6, 0, 0, 0]].concat()
    }

    /// An engine whose `home/a.txt` holds `bytes`, opened and looked at.
    pub(crate) fn opened(bytes: &[u8]) -> (Setup, ViewerView) {
        let setup = listed();
        setup.content.put(&root().join("home/a.txt"), bytes);
        open_file(&setup, "a.txt");
        let view = settled(&setup);
        (setup, view)
    }

    /// The first bytes of a HEIC.
    pub(crate) const HEIC: &[u8] = b"\0\0\0\x18ftypheic";

    /// `opened` whose pictures `previews` decodes.
    pub(crate) fn opened_with(previews: &Arc<FakePreviews>, bytes: &[u8]) -> (Setup, ViewerView) {
        let setup = listed_with(FakeContent::new(), Arc::clone(previews) as _);
        setup.content.put(&root().join("home/a.txt"), bytes);
        open_file(&setup, "a.txt");
        let view = settled(&setup);
        (setup, view)
    }

    /// A HEIC opened, whose decoder waits at the gate; the view that says so.
    pub(crate) fn opened_and_held(width: u32, height: u32) -> (Setup, Arc<FakePreviews>, Arc<Gate>, ViewerView) {
        let (previews, gate) = FakePreviews::of(width, height).held();
        let previews = Arc::new(previews);
        let setup = listed_with(FakeContent::new(), Arc::clone(&previews) as _);
        setup.content.put(&root().join("home/a.txt"), HEIC);
        open_file(&setup, "a.txt");
        assert!(gate.wait_until_reached());
        let view = std::iter::repeat_with(|| next_viewer(&setup).unwrap())
            .find(|view| !view.modes.is_empty() && kind_of(view).is_some());
        (setup, previews, gate, view.unwrap())
    }

    /// The media type and the start of what the channel gives for the address of a picture that was decoded.
    pub(crate) fn assert_serves_a_png(setup: &Setup, address: &str) {
        assert!(address.ends_with("/p/0"), "{address}");
        let Served::Found { bytes, media, page } = served(setup, address) else { unreachable!("nothing is served") };
        assert_eq!((media, page, bytes.starts_with(b"\x89PNG")), ("image/png", false, true));
    }

    pub(crate) fn scaled_note(width: u32, height: u32) -> Text {
        core_text(VIEWER_NOTE_SCALED)
            .with("width", TextArg::Text(width.to_string()))
            .with("height", TextArg::Text(height.to_string()))
    }

    /// It has the modes of a picture and says that it cannot be drawn.
    pub(crate) fn assert_not_drawn(view: &ViewerView) {
        assert_eq!(view.modes, [ViewerMode::Image, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info]);
        assert_eq!((view.mode, &view.body), (ViewerMode::Image, &failed(VIEWER_FAILED_PICTURE)));
    }

    /// The address and the size of the picture drawn.
    pub(crate) fn image_of(view: &ViewerView) -> (String, Option<u32>, Option<u32>) {
        let ViewerBody::Image { address, width, height, .. } = &view.body else { unreachable!("no picture: {view:?}") };
        (address.clone(), *width, *height)
    }

    /// What the channel gives for the address of a picture.
    pub(crate) fn served(setup: &Setup, address: &str) -> Served {
        setup.engine.serve(address.strip_prefix("view://localhost").unwrap())
    }

    pub(crate) fn found(bytes: Vec<u8>, media: &'static str) -> Served {
        Served::Found { bytes, media, page: false }
    }

    pub(crate) fn dimensions(width: u32, height: u32) -> Text {
        core_text(VIEWER_FACT_DIMENSIONS_VALUE)
            .with("width", TextArg::Text(width.to_string()))
            .with("height", TextArg::Text(height.to_string()))
    }

    /// It has `modes` and is on its info.
    pub(crate) fn assert_on_info(view: &ViewerView, modes: &[ViewerMode]) {
        assert_eq!((view.modes.as_slice(), view.mode, &view.body), (modes, ViewerMode::Info, &info()));
    }

    /// The body of `a_text` before its lines are counted.
    pub(crate) fn an_uncounted_text(text: &str) -> ViewerBody {
        let ViewerBody::Text(mut body) = a_text(text) else { unreachable!("a text") };
        body.rows.iter_mut().for_each(|row| row.line = None);
        body.endings = LineEndings::None;
        ViewerBody::Text(body)
    }

    /// The body of a short UTF-8 file that holds `text`, its lines counted.
    /// `body`, a text, of a file that was read `read` times.
    pub(crate) fn read_times(read: u32, body: ViewerBody) -> ViewerBody {
        let ViewerBody::Text(body) = body else { unreachable!("no text: {body:?}") };
        ViewerBody::Text(TextBody { read, ..body })
    }

    pub(crate) fn a_text(text: &str) -> ViewerBody {
        let mut end = 0;
        let rows = (1..).zip(text.split_inclusive('\n')).map(|(number, line)| {
            let offset = end;
            end += u64::try_from(line.len()).unwrap();
            TextRow {
                offset,
                end,
                text: line.trim_end_matches('\n').to_owned(),
                line: Some(number),
                marks: vec![],
                start: None,
            }
        });
        ViewerBody::Text(TextBody {
            rows: rows.collect(),
            size: end,
            anchor: 0,
            encoding: "UTF-8".to_owned(),
            guessed: false,
            endings: if text.contains('\n') { LineEndings::Lf } else { LineEndings::None },
            encodings: ENCODINGS.iter().map(|name| (*name).to_owned()).collect(),
            answers: 0,
            gone: 0,
            read: 1,
            language: None,
            whole: false,
        })
    }

    /// `home/link` leads to a text on the stick, which is plugged in.
    pub(crate) fn link_to_the_stick(setup: &Setup) -> ZoneId {
        let note = stick_root().join("note.txt");
        setup.content.put(&note, b"abc");
        setup.content.link(&root().join("home/link"), &note);
        plug(setup, Arc::new(stick_source(&[Node::File("note.txt", 3)])))
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_png_of_100_001_by_100_001_pixels_is_failed_and_keeps_its_size() {
        let previews = Arc::new(FakePreviews::refusing(PreviewError::TooLarge));

        let (_, view) = opened_with(&previews, &png(100_001, 100_001));

        assert_not_drawn(&view);
        assert_eq!(value_of(&view, VIEWER_FACT_DIMENSIONS), Some(dimensions(100_001, 100_001)));
    }

    #[test]
    fn a_picture_above_the_limit_never_reaches_the_decoder() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        for start in [&png(4, 3), HEIC] {
            let mut bytes = start.to_vec();
            bytes.resize(128 * 1024 * 1024 + 1, 0);

            let (_, view) = opened_with(&previews, &bytes);

            assert_on_info(&view, &[ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info]);
        }
        assert_eq!(previews.asked(), []);
    }

    #[test]
    fn an_svg_never_reaches_the_decoder() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let small = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec();
        let mut large = small.clone();
        large.resize(128 * 1024 * 1024 + 1, b' ');

        let (_, drawn) = opened_with(&previews, &small);
        let (_, view) = opened_with(&previews, &large);

        assert_eq!(drawn.mode, ViewerMode::Image);
        assert_on_info(&view, &[ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info]);
        assert_eq!(previews.asked(), []);
    }

    #[test]
    fn a_truncated_picture_is_failed_by_the_decoder() {
        for bytes in [&b"\x89PNG\r\n\x1a\n"[..], b"\xff\xd8\xff", b"GIF89a", &png(0, 7)] {
            let previews = Arc::new(FakePreviews::refusing(PreviewError::Unreadable));

            let (_, view) = opened_with(&previews, bytes);

            assert_not_drawn(&view);
            assert_eq!(previews.asked(), [(bytes.len(), 8_192)]);
        }
    }

    #[test]
    fn a_picture_macos_cannot_read_is_failed_and_keeps_its_info() {
        let previews = Arc::new(FakePreviews::refusing(PreviewError::Unreadable));
        let (setup, view) = opened_with(&previews, HEIC);
        assert_not_drawn(&view);
        assert_eq!((view.facts.len(), kind_of(&view)), (8, Some(core_text(VIEWER_KIND_PICTURE))));

        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();

        assert_eq!(shown(&setup).map(|shown| (shown.body, shown.facts)), Some((info(), view.facts.clone())));
        set_mode(&setup, view.viewer, ViewerMode::Image).unwrap();
        assert_eq!(shown(&setup), Some(view));
        assert_eq!(previews.asked().len(), 1, "it is not asked again");
    }

    #[test]
    fn a_panic_of_the_decoder_is_failed() {
        let previews = Arc::new(FakePreviews::panicking());
        let (setup, view) = opened_with(&previews, HEIC);
        assert_not_drawn(&view);

        open_file(&setup, "b.txt");

        assert_eq!(settled(&setup).body, a_text("second"));
    }

    #[test]
    fn a_picture_that_changes_each_time_it_is_read_is_failed_changing_and_not_decoded() {
        let path = root().join("home/a.txt");
        let content = {
            let path = path.clone();
            FakeContent::new().before_reads(move |content| content.replace(&path, HEIC))
        };
        let previews = Arc::new(FakePreviews::of(1, 1));
        let setup = listed_with(content, Arc::clone(&previews) as _);

        open_file(&setup, "a.txt");

        assert_eq!(settled(&setup).body, failed(VIEWER_FAILED_CHANGING));
        assert_eq!((previews.asked(), paths_read(&setup).len()), (Vec::new(), 2));
    }

    #[test]
    fn a_picture_whose_bytes_cannot_be_read_says_why_and_is_not_decoded() {
        let path = root().join("home/a.txt");
        let content = {
            let path = path.clone();
            FakeContent::new().before_reads(move |content| {
                if content.reads().len() == 2 {
                    content.fail_reads(&path, ContentError::PermissionDenied);
                }
            })
        };
        let previews = Arc::new(FakePreviews::of(1, 1));
        let setup = listed_with(content, Arc::clone(&previews) as _);
        setup.content.put(&path, HEIC);

        open_file(&setup, "a.txt");

        let view = settled(&setup);
        assert_eq!((view.mode, view.body, view.facts.len()), (ViewerMode::Image, failed(VIEWER_FAILED_PERMISSION), 8));
        assert_eq!(previews.asked(), []);
    }

    #[test]
    fn closing_during_a_decode_is_at_once_and_its_answer_is_dropped() {
        let (setup, _, gate, _) = opened_and_held(4, 3);

        close(&setup).unwrap();

        assert_eq!(next_viewer(&setup), None);
        assert_eq!(shown(&setup), None);
        gate.open();
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn the_next_file_does_not_wait_for_a_decoder() {
        let (setup, _, gate, _) = opened_and_held(4, 3);

        open_file(&setup, "b.txt");

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.body), ("b.txt", &a_text("second")));
        gate.open();
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_picture_from_before_a_reload_is_not_shown() {
        let (setup, previews, gate, view) = opened_and_held(4, 3);

        reload(&setup, view.viewer).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().facts, []);
        setup.content.put(&root().join("home/a.txt"), b"a text now");
        gate.open();

        assert_eq!(settled(&setup).body, read_times(2, a_text("a text now")));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(previews.asked().len(), 1);
    }

    #[test]
    fn image_of_a_text_is_refused_unknown_viewer() {
        let (setup, view) = opened(b"hello");

        assert_eq!(set_mode(&setup, view.viewer, ViewerMode::Image), Err(CommandError::UnknownViewer));

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(shown(&setup), Some(view));
    }

    #[test]
    fn open_on_the_parent_row_is_refused_nothing_to_view() {
        let setup = listed();
        cursor_on(&setup, PanelId::Left, "..");
        next_event(&setup.events, |event| matches!(event, Event::PanelChanged { .. }));

        assert_eq!(open(&setup), Err(CommandError::NothingToView));

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(shown(&setup), None);
    }

    #[test]
    fn open_in_an_empty_root_is_refused_nothing_to_view() {
        let setup = listed();
        let zone = plug(&setup, Arc::new(stick_source(&[])));
        open_zone(&setup, zone);

        assert_eq!(open(&setup), Err(CommandError::NothingToView));
    }

    #[test]
    fn a_refused_open_leaves_what_is_shown() {
        let setup = listed();
        open_file(&setup, "a.txt");
        let first = settled(&setup);
        cursor_on(&setup, PanelId::Left, "..");

        assert_eq!(open(&setup), Err(CommandError::NothingToView));

        assert_eq!(shown(&setup), Some(first));
    }

    #[test]
    fn open_in_a_zone_that_is_leaving_is_refused() {
        let setup = listed();
        let zone = plug(&setup, Arc::new(stick_source(&[Node::File("photo.jpg", 9)])));
        open_zone(&setup, zone);
        let acts = setup.zones.hold_acts();
        setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

        assert_eq!(open(&setup), Err(CommandError::Source(SourceError::Leaving)));

        assert_eq!(shown(&setup), None);
        acts.open();
    }

    #[test]
    fn close_without_a_viewer_is_ok_and_says_nothing() {
        let setup = listed();

        assert_eq!(close(&setup), Ok(()));

        assert_no_event_before_the_barrier(&setup);
    }

    #[test]
    fn a_file_that_is_gone_is_failed_gone() {
        let setup = listed();
        setup.content.fail(&root().join("home/a.txt"), ContentError::NotFound);

        open_file(&setup, "a.txt");

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.body, view.facts.len()), ("a.txt", &failed(VIEWER_FAILED_GONE), 0));
    }

    #[test]
    fn a_file_without_permission_keeps_its_facts_and_says_so() {
        let setup = listed();
        setup.content.fail_reads(&root().join("home/a.txt"), ContentError::PermissionDenied);

        open_file(&setup, "a.txt");

        let view = settled(&setup);
        assert_eq!(view.body, failed(VIEWER_FAILED_PERMISSION));
        assert_eq!(view.facts.first(), Some(&fact(VIEWER_FACT_NAME, TextArg::Text("a.txt".to_owned()))));
        assert_eq!((view.facts.len(), kind_of(&view)), (7, None));
    }

    #[test]
    fn a_phones_file_is_never_taken_for_the_disks_file_at_the_same_path() {
        let setup = listed();
        let (phone, _) = connect_phone(&setup, &[Node::File("a.txt", 5)]);
        setup.content.put(&root().join("a.txt"), b"of the disk");
        open_zone(&setup, phone);

        open_file(&setup, "a.txt");

        let view = settled(&setup);
        assert_eq!((kind_of(&view), &view.body), (None, &failed(VIEWER_FAILED_UNREADABLE)));
        assert_eq!(setup.content.reads(), []);
    }

    #[test]
    fn a_panic_of_the_disk_is_failed_and_the_next_open_works() {
        let setup = listed_over(FakeContent::new().panicking_at(&root().join("home/a.txt")));
        open_file(&setup, "a.txt");
        assert_eq!(settled(&setup).body, failed(VIEWER_FAILED_UNREADABLE));

        open_file(&setup, "b.txt");

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.body), ("b.txt", &a_text("second")));
    }

    #[test]
    fn a_disk_that_does_not_answer_leaves_the_engine_usable_and_closes_at_once() {
        let (content, gate) = FakeContent::new().held();
        let setup = listed_over(content);
        open_file(&setup, "a.txt");
        assert!(gate.wait_until_reached());
        assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening);

        setup.engine.activate_panel(PanelId::Right).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::ActivePanelChanged { panel: PanelId::Right }));
        close(&setup).unwrap();
        assert_eq!(next_viewer(&setup), None);
        assert_eq!(shown(&setup), None);

        gate.open();
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_file_opened_over_another_never_shows_the_first_ones_answer() {
        let (content, gate) = FakeContent::new().held();
        let setup = listed_over(content);
        open_file(&setup, "a.txt");
        assert!(gate.wait_until_reached());
        let first = next_viewer(&setup).unwrap();

        open_file(&setup, "b.txt");
        let second = next_viewer(&setup).unwrap();
        assert_ne!(second.viewer, first.viewer);
        gate.open();

        let view = settled(&setup);
        assert_eq!((view.viewer, view.name.as_str(), &view.body), (second.viewer, "b.txt", &a_text("second")));
        let size = fact(VIEWER_FACT_SIZE, TextArg::Size(ByteSize::new(6)));
        assert!(view.facts.contains(&size), "{:?}", view.facts);
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_zone_that_goes_away_closes_its_viewer() {
        let setup = listed();
        setup.content.put(&stick_root().join("note.txt"), b"abc");
        let zone = plug(&setup, Arc::new(stick_source(&[Node::File("note.txt", 3)])));
        open_zone(&setup, zone);
        open_file(&setup, "note.txt");
        assert_eq!(settled(&setup).body, a_text("abc"));

        setup.zones.remove(&stick_key());

        assert_eq!(next_viewer(&setup), None);
        assert_eq!(shown(&setup), None);
    }

    #[test]
    fn a_zone_that_goes_away_leaves_the_viewer_of_another() {
        let setup = listed();
        plug(&setup, Arc::new(stick_source(&[])));
        open_file(&setup, "a.txt");
        let view = settled(&setup);

        setup.zones.remove(&stick_key());
        zones_where(&setup.events, |zones| !zones.iter().any(|zone| zone.name == "STICK"));

        assert_eq!(shown(&setup), Some(view));
    }

    #[test]
    fn shutdown_ends_a_viewer_that_waits() {
        let setup = listed();
        open_file(&setup, "a.txt");
        settled(&setup);

        let Setup { engine, events, .. } = setup;
        drop(engine);

        // The bus goes with the last thread that holds the engine: none is left.
        let ended = loop {
            if let Err(end) = events.try_recv() {
                break end;
            }
        };
        assert_eq!(ended, TryRecvError::Disconnected);
    }

    #[test]
    fn nothing_opens_after_shutdown() {
        let setup = listed();
        cursor_on(&setup, PanelId::Left, "a.txt");
        setup.engine.shutdown();

        assert_eq!(open(&setup), Ok(()));

        assert_eq!(shown(&setup), None);
    }

    #[test]
    fn a_mode_the_file_does_not_have_is_refused_unknown_viewer() {
        let setup = listed();
        open_file(&setup, "docs");
        settled(&setup);
        let view = next_viewer(&setup).unwrap();

        assert_eq!(set_mode(&setup, view.viewer, ViewerMode::Text), Err(CommandError::UnknownViewer));

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(shown(&setup), Some(view));
    }

    #[test]
    fn a_request_for_a_closed_viewer_is_refused_unknown_viewer() {
        let setup = listed();
        open_file(&setup, "a.txt");
        let first = settled(&setup).viewer;
        open_file(&setup, "b.txt");
        let second = settled(&setup);

        assert_eq!(reload(&setup, first), Err(CommandError::UnknownViewer), "another file is shown");
        assert_eq!(set_mode(&setup, first, ViewerMode::Info), Err(CommandError::UnknownViewer));
        assert_eq!(shown(&setup).as_ref(), Some(&second));

        close(&setup).unwrap();
        assert_eq!(reload(&setup, second.viewer), Err(CommandError::UnknownViewer));
        assert_eq!(set_mode(&setup, second.viewer, ViewerMode::Info), Err(CommandError::UnknownViewer));
    }

    #[test]
    fn a_file_that_waits_for_a_busy_disk_takes_the_place_of_what_is_shown() {
        let (content, gates) = holding(FakeContent::new(), &HUNG);
        let setup = listed_over(content);
        for (name, gate) in HUNG.iter().zip(&gates) {
            open_file(&setup, name);
            assert!(gate.wait_until_reached());
        }
        // Three are away and the fourth, on a dead disk too, goes for this one.
        open_file(&setup, "c.txt");
        while next_viewer(&setup).unwrap().name != "c.txt" {}
        let view = settled(&setup);

        open(&setup).unwrap();

        let next = next_viewer(&setup).unwrap();
        assert_eq!((next.name.as_str(), next.body), ("c.txt", ViewerBody::Opening));
        assert_ne!(next.viewer, view.viewer);
        open_gates(&gates);
        assert_eq!(settled_after_a_wait(&setup).body, a_text("c"));
    }

    #[test]
    fn one_that_comes_back_shows_the_file_that_waits() {
        let (setup, gates) = listed_with_four_hung();
        open(&setup).unwrap();

        gates[0].open();

        assert_eq!(settled_after_a_wait(&setup).body, a_text("c"));
        open_gates(&gates);
    }

    #[test]
    fn a_file_that_changes_twice_in_a_row_is_failed_changing() {
        let path = root().join("home/a.txt");
        let content = {
            let path = path.clone();
            FakeContent::new().before_reads(move |content| content.replace(&path, b"other"))
        };
        let setup = listed_over(content);

        open_file(&setup, "a.txt");

        let view = settled(&setup);
        assert_eq!((&view.body, &view.notes), (&failed(VIEWER_FAILED_CHANGING), &Vec::new()));
        assert_eq!(value_of(&view, VIEWER_FACT_NAME), Some(plain(TextArg::Text("a.txt".to_owned()))));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(paths_read(&setup), [path.clone(), path]);
    }

    #[test]
    fn a_file_that_became_a_link_is_not_followed() {
        let setup = listed();
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;
        let read = paths_read(&setup);
        setup.content.link(&root().join("home/a.txt"), Path::new("b.txt"));

        reload(&setup, viewer).unwrap();

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.body), ("a.txt", &failed(VIEWER_FAILED_GONE)));
        assert_eq!(kind_of(&view), Some(core_text(VIEWER_KIND_LINK)));
        assert_eq!(value_of(&view, VIEWER_FACT_LINK), Some(a_path(Path::new("b.txt"))));
        assert_eq!(paths_read(&setup), read);
    }

    #[test]
    fn a_file_that_became_a_link_while_it_was_read_is_not_followed() {
        let path = root().join("home/a.txt");
        let content = FakeContent::new().before_reads(move |content| content.link(&path, Path::new("b.txt")));
        let setup = listed_over(content);

        open_file(&setup, "a.txt");

        let view = settled(&setup);
        assert_eq!((kind_of(&view), &view.body), (None, &failed(VIEWER_FAILED_UNREADABLE)));
        assert_eq!(paths_read(&setup), [root().join("home/a.txt")]);
    }

    #[test]
    fn a_link_to_nothing_shows_the_link_and_says_so() {
        let setup = listed();
        setup.content.link(&root().join("home/link"), Path::new("missing.txt"));

        open_file(&setup, "link");

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.body), ("link", &failed(VIEWER_FAILED_GONE)));
        assert_eq!((kind_of(&view), &view.notes), (Some(core_text(VIEWER_KIND_LINK)), &Vec::new()));
        assert_eq!(value_of(&view, VIEWER_FACT_LINK), Some(a_path(Path::new("missing.txt"))));
        assert_eq!(value_of(&view, VIEWER_FACT_NAME), Some(plain(TextArg::Text("link".to_owned()))));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(setup.content.reads(), []);
    }

    #[test]
    fn a_link_out_of_every_zone_is_gone_and_not_read() {
        let setup = listed();
        setup.content.put(Path::new("/elsewhere/secret.txt"), b"secret");
        setup.content.link(&root().join("home/link"), Path::new("/elsewhere/secret.txt"));

        open_file(&setup, "link");

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.body), ("link", &failed(VIEWER_FAILED_GONE)));
        assert_eq!(setup.content.reads(), []);
    }

    #[test]
    fn a_link_into_a_zone_that_is_leaving_is_gone_and_not_read() {
        let setup = listed();
        let zone = link_to_the_stick(&setup);
        let acts = setup.zones.hold_acts();
        setup.engine.act_on_zone(zone, ZoneAct::Eject).unwrap();

        open_file(&setup, "link");

        assert_eq!(settled(&setup).body, failed(VIEWER_FAILED_GONE));
        assert_eq!(setup.content.reads(), []);
        acts.open();
    }

    #[test]
    fn the_viewer_of_a_link_closes_with_the_zone_it_leads_to() {
        let setup = listed();
        link_to_the_stick(&setup);
        open_file(&setup, "link");
        assert_eq!(settled(&setup).body, a_text("abc"));

        setup.zones.remove(&stick_key());

        assert_eq!(next_viewer(&setup), None);
    }

    #[test]
    fn a_phones_file_above_the_limit_is_not_read_and_says_so() {
        let setup = listed();
        let size = 64 * 1024 * 1024 + 1;
        let bytes = vec![0; usize::try_from(size).unwrap()];
        let files = MemoryZoneFiles::new(&[("/disk/film.mov", &bytes)]);
        let files = open_phone(&setup, phone_source(&[Node::File("film.mov", size)]), files);

        open_file(&setup, "film.mov");

        let view = settled(&setup);
        let limit = TextArg::Size(ByteSize::new(64 * 1024 * 1024));
        let reason = core_text(VIEWER_FAILED_PHONE_TOO_LARGE).with("limit", limit);
        assert_eq!(view.body, ViewerBody::Failed { reason });
        assert_eq!(value_of(&view, VIEWER_FACT_SIZE), Some(plain(TextArg::Size(ByteSize::new(size)))));
        assert_eq!(files.reads(), Vec::<PathBuf>::new());
    }

    #[test]
    fn closing_stops_the_read_of_a_phones_file() {
        let setup = listed();
        let (files, gate) = MemoryZoneFiles::new(&[("/disk/photo.jpg", b"\xff\xd8\xff")]).held();
        open_phone(&setup, phone_source(&[Node::File("photo.jpg", 3)]), files);
        open_file(&setup, "photo.jpg");
        assert!(gate.wait_until_reached());

        close(&setup).unwrap();

        // The gate stays closed: only the session's token lets the read go.
        assert!(gate.wait_until_left());
        while next_viewer(&setup).is_some() {}
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_folder_of_a_network_volume_is_not_counted() {
        let setup = listed();
        let source = Arc::new(stick_source(&[Node::File("docs/a.txt", 5)]));
        setup.content.folder(&stick_root().join("docs"));
        let zone = plug_as(VolumeKind::Network, &setup, Arc::clone(&source) as _);
        open_zone(&setup, zone);
        let listings = source.listings();

        open_file(&setup, "docs");

        let view = settled(&setup);
        assert_eq!((kind_of(&view), &view.body), (Some(core_text(VIEWER_KIND_FOLDER)), &info()));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(source.listings(), listings);
    }

    #[test]
    fn a_folder_that_cannot_be_listed_says_so_and_is_not_called_empty() {
        let setup = listed();
        let source = stick_source(&[Node::File("docs/a.txt", 5)]).with_denied(&["docs"]);
        open_docs_of_the_stick(&setup, source);
        assert_eq!(settled(&setup).notes, []);

        let view = next_viewer(&setup).unwrap();

        assert_eq!((&view.body, &view.notes), (&info(), &vec![core_text(BREAKDOWN_UNREADABLE)]));
        assert_eq!((value_of(&view, VIEWER_FACT_HOLDS), value_of(&view, VIEWER_FACT_SIZE)), (None, None));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_folder_read_in_part_says_so_once() {
        let setup = listed();
        let tree = [Node::File("docs/a.txt", 5), Node::File("docs/in/b.txt", 7)];
        open_docs_of_the_stick(&setup, stick_source(&tree).with_denied(&["docs/in"]));
        let viewer = settled(&setup).viewer;

        let counted = next_viewer(&setup).unwrap();

        let tally = Tally { files: 1, folders: 1, bytes: ByteSize::new(5), unreadable: 1, ..Tally::default() };
        assert_eq!(counted.notes, [tally.text()]);
        assert_eq!(value_of(&counted, VIEWER_FACT_SIZE), Some(plain(TextArg::Size(ByteSize::new(5)))));
        reload(&setup, viewer).unwrap();
        assert_eq!(settled(&setup).notes, []);
        assert_eq!(next_viewer(&setup), Some(counted));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn closing_stops_the_walk_of_a_folder() {
        let setup = listed();
        let (source, gate) = stick_source(&[Node::File("docs/a.txt", 5)]).with_held("docs");
        open_docs_of_the_stick(&setup, source);
        assert!(gate.wait_until_reached());

        close(&setup).unwrap();

        // The gate stays closed: only the token lets the walk go.
        assert!(gate.wait_until_left());
        while next_viewer(&setup).is_some() {}
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn a_reload_does_not_wait_for_the_walk_of_a_folder() {
        let setup = listed();
        let (source, gate) = stick_source(&[Node::File("docs/a.txt", 5)]).with_held("docs");
        open_docs_of_the_stick(&setup, source);
        let before = settled(&setup);
        assert!(gate.wait_until_reached());

        reload(&setup, before.viewer).unwrap();

        // The gate stays closed: the new look comes all the same.
        assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening);
        assert_eq!(next_viewer(&setup), Some(before));
        gate.open();
        let counted = next_viewer(&setup).unwrap();
        assert_eq!(value_of(&counted, VIEWER_FACT_SIZE), Some(plain(TextArg::Size(ByteSize::new(5)))));
        assert_eq!((&counted.body, &counted.notes), (&info(), &Vec::new()));
        assert_eq!(published_to_the_end(&setup), [], "the first walk says nothing");
    }

    #[test]
    fn a_reload_does_not_wait_for_the_read_of_a_phones_file() {
        let setup = listed();
        let (files, gate) = MemoryZoneFiles::new(&[("/disk/photo.jpg", b"\xff\xd8\xff")]).held();
        let files = open_phone(&setup, phone_source(&[Node::File("photo.jpg", 3)]), files);
        open_file(&setup, "photo.jpg");
        next_viewer(&setup);
        let before = next_viewer(&setup).unwrap();
        assert!(gate.wait_until_reached());

        reload(&setup, before.viewer).unwrap();

        // The gate stays closed: the new look comes all the same.
        assert_eq!(next_viewer(&setup).unwrap().facts, []);
        assert_eq!(next_viewer(&setup), Some(before));
        gate.open();
        let view = settled(&setup);
        assert_eq!(kind_of(&view), Some(core_text(VIEWER_KIND_PICTURE)));
        assert_not_drawn(&view);
        assert_eq!(published_to_the_end(&setup), [], "the first read says nothing");
        let opened = files.calls().into_iter().filter(|call| matches!(call, ZoneCall::Open(_)));
        assert_eq!(opened.count(), 2);
    }

    #[test]
    fn an_answer_from_before_a_reload_is_not_published() {
        let (content, gate) = FakeContent::new().held();
        let setup = listed_over(content);
        open_file(&setup, "a.txt");
        assert!(gate.wait_until_reached());
        let viewer = next_viewer(&setup).unwrap().viewer;

        reload(&setup, viewer).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening);
        gate.open();

        let looked_at = next_viewer(&setup).unwrap();
        assert_eq!((looked_at.facts.len(), &looked_at.body), (7, &ViewerBody::Opening));
        assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening, "the facts came once");
        assert_eq!(next_viewer(&setup).unwrap().body, an_uncounted_text("hello"));
        assert_eq!(next_viewer(&setup).unwrap().body, a_text("hello"));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(setup.content.reads().len(), 3, "what it is, its rows, then its lines");
    }

    #[test]
    fn a_link_reloaded_before_it_was_looked_at_is_still_followed() {
        let (content, gate) = FakeContent::new().held();
        let setup = listed_over(content);
        open_file(&setup, "link");
        assert!(gate.wait_until_reached());
        let viewer = next_viewer(&setup).unwrap().viewer;

        reload(&setup, viewer).unwrap();
        gate.open();

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.body, view.notes), ("a.txt", &a_text("hello"), vec![link_note("link")]));
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_picture_opens_drawn_with_its_address_and_size() {
        let (_, view) = opened(&png(640, 480));

        assert_eq!(
            (view.modes.as_slice(), view.mode),
            (&[ViewerMode::Image, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info][..], ViewerMode::Image)
        );
        let (address, width, height) = image_of(&view);
        let token = address.strip_prefix("view://localhost/").and_then(|rest| rest.strip_suffix("/f/a.txt"));
        assert!(token.is_some_and(|token| token.len() == 32), "{address}");
        assert_eq!((width, height), (Some(640), Some(480)));
        assert_eq!(value_of(&view, VIEWER_FACT_DIMENSIONS), Some(dimensions(640, 480)));
        let labels: Vec<Text> = view.facts.iter().map(|fact| fact.label.clone()).collect();
        let after = labels.iter().position(|label| *label == core_text(VIEWER_FACT_SIZE)).map(|size| size + 1);
        assert_eq!(after.and_then(|at| labels.get(at)), Some(&core_text(VIEWER_FACT_DIMENSIONS)));
    }

    #[test]
    fn a_heic_is_decoded_and_served() {
        let previews = Arc::new(FakePreviews::of(1, 1));

        let (setup, view) = opened_with(&previews, HEIC);

        assert_eq!(
            (view.modes.as_slice(), view.mode),
            (&[ViewerMode::Image, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info][..], ViewerMode::Image)
        );
        let (address, width, height) = image_of(&view);
        assert_eq!((width, height, &view.notes), (Some(1), Some(1), &Vec::new()));
        assert_eq!(value_of(&view, VIEWER_FACT_DIMENSIONS), Some(dimensions(1, 1)));
        assert_serves_a_png(&setup, &address);
        assert_eq!(previews.asked(), [(HEIC.len(), 8_192)]);
    }

    #[test]
    fn the_facts_are_shown_before_the_picture_is_ready() {
        let (setup, _, gate, view) = opened_and_held(4, 3);

        assert_eq!(
            (view.modes, view.mode),
            (vec![ViewerMode::Image, ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info], ViewerMode::Image)
        );
        assert_eq!((view.facts.len(), view.body), (8, ViewerBody::Opening));
        gate.open();
        assert!(matches!(settled(&setup).body, ViewerBody::Image { .. }));
    }

    #[test]
    fn a_long_picture_is_given_to_the_decoder_whole() {
        let previews = Arc::new(FakePreviews::of(1, 1));
        let mut bytes = HEIC.to_vec();
        bytes.resize(2 * 1024 * 1024 + 5, 0);

        let (setup, _) = opened_with(&previews, &bytes);

        assert_eq!(previews.asked(), [(bytes.len(), 8_192)]);
        let block = 1024 * 1024;
        let blocks: Vec<_> = setup.content.reads().into_iter().map(|read| (read.offset, read.len)).collect();
        assert_eq!(blocks, [(0, 64 * 1024), (0, block), (block, block), (2 * block, 5)]);
    }

    #[test]
    fn a_picture_replaced_before_it_was_read_whole_is_looked_at_again() {
        for (now, body) in [(HEIC, None), (&b"a text now"[..], Some(read_times(2, a_text("a text now"))))] {
            let path = root().join("home/a.txt");
            let content = {
                let path = path.clone();
                FakeContent::new().before_reads(move |content| {
                    if content.reads().len() == 2 {
                        content.replace(&path, now);
                    }
                })
            };
            let previews = Arc::new(FakePreviews::of(1, 1));
            let setup = listed_with(content, Arc::clone(&previews) as _);
            setup.content.put(&path, HEIC);

            open_file(&setup, "a.txt");

            let view = settled(&setup);
            assert_eq!(view.notes, [core_text(VIEWER_NOTE_CHANGED)]);
            match body {
                Some(body) => assert_eq!(
                    (view.body, view.modes),
                    (body, vec![ViewerMode::Text, ViewerMode::Hex, ViewerMode::Info])
                ),
                None => assert_serves_a_png(&setup, &image_of(&view).0),
            }
            assert_eq!(previews.asked().len(), usize::from(now == HEIC));
        }
    }

    #[test]
    fn a_png_of_too_many_pixels_goes_through_the_decoder() {
        let previews = Arc::new(FakePreviews::of(10_001, 10_000));

        let (setup, view) = opened_with(&previews, &png(10_001, 10_000));

        let (address, width, height) = image_of(&view);
        assert_eq!((width, height), (Some(10_001), Some(10_000)));
        assert_serves_a_png(&setup, &address);
        assert_eq!(previews.asked().len(), 1);
    }

    #[test]
    fn a_scaled_picture_says_its_real_size() {
        let previews = Arc::new(FakePreviews::of(12_000, 9_000));

        let (_, view) = opened_with(&previews, HEIC);

        let (_, width, height) = image_of(&view);
        assert_eq!((width, height), (Some(12_000), Some(9_000)));
        assert_eq!(value_of(&view, VIEWER_FACT_DIMENSIONS), Some(dimensions(12_000, 9_000)));
        assert_eq!(view.notes, [scaled_note(12_000, 9_000)]);
    }

    #[test]
    fn info_and_back_decodes_once() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, view) = opened_with(&previews, HEIC);

        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        set_mode(&setup, view.viewer, ViewerMode::Image).unwrap();

        assert_eq!(shown(&setup), Some(view.clone()));
        assert_serves_a_png(&setup, &image_of(&view).0);
        assert_eq!(published_to_the_end(&setup).len(), 2);
        assert_eq!(previews.asked().len(), 1);
    }

    #[test]
    fn info_and_back_during_a_decode_decodes_once() {
        let (setup, previews, gate, view) = opened_and_held(4, 3);
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().body, info());
        set_mode(&setup, view.viewer, ViewerMode::Image).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().body, ViewerBody::Opening);

        gate.open();

        assert!(matches!(settled(&setup).body, ViewerBody::Image { .. }));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(previews.asked().len(), 1);
    }

    #[test]
    fn a_picture_decoded_while_the_info_is_shown_is_kept_for_its_mode() {
        let (setup, previews, gate, view) = opened_and_held(4, 3);
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        next_viewer(&setup);

        gate.open();

        let told = next_viewer(&setup).unwrap();
        assert_eq!((told.mode, &told.body, &told.notes), (ViewerMode::Info, &info(), &Vec::new()));
        assert_eq!(value_of(&told, VIEWER_FACT_DIMENSIONS), Some(dimensions(4, 3)));
        set_mode(&setup, view.viewer, ViewerMode::Image).unwrap();
        assert!(matches!(shown(&setup).unwrap().body, ViewerBody::Image { .. }));
        assert_eq!(previews.asked().len(), 1);
    }

    #[test]
    fn the_note_of_a_scaled_picture_goes_with_its_mode() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let setup = listed_with(FakeContent::new(), previews);
        setup.content.put(&root().join("home/a.txt"), HEIC);
        open_file(&setup, "link");
        let view = settled(&setup);
        assert_eq!(view.notes, [link_note("link"), scaled_note(4, 3)]);

        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        assert_eq!(shown(&setup).unwrap().notes, [link_note("link")]);

        set_mode(&setup, view.viewer, ViewerMode::Image).unwrap();
        assert_eq!(shown(&setup).unwrap().notes, view.notes);
    }

    #[test]
    fn a_reload_decodes_the_picture_again() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let (setup, view) = opened_with(&previews, HEIC);
        let (old, ..) = image_of(&view);

        reload(&setup, view.viewer).unwrap();
        assert_eq!(next_viewer(&setup).unwrap().notes, []);
        let again = settled(&setup);

        assert_eq!((served(&setup, &old), again.notes.as_slice()), (Served::NotFound, &[scaled_note(4, 3)][..]));
        assert_serves_a_png(&setup, &image_of(&again).0);
        assert_eq!(previews.asked().len(), 2);
    }

    #[test]
    fn a_png_above_the_limit_is_asked_for_once_more_with_half_the_side() {
        /// Its first PNG is larger than the channel gives; whether the second is too.
        struct Heavy(bool);

        impl Previews for Heavy {
            fn picture(&self, _: &[u8], side: u32) -> Result<Picture, PreviewError> {
                let mut bytes = png(side, side);
                if self.0 || side > 4_096 {
                    bytes.resize(128 * 1024 * 1024 + 1, 0);
                }
                Ok(Picture { png: bytes, width: 9_000, height: 9_000 })
            }

            fn thumbnail(&self, _: &Path, _: u32, _: &CancelToken) -> Result<Picture, PreviewError> {
                unreachable!("a picture has none")
            }
        }

        for (always, notes) in [(false, vec![scaled_note(9_000, 9_000)]), (true, Vec::new())] {
            let setup = listed_with(FakeContent::new(), Arc::new(Heavy(always)));
            setup.content.put(&root().join("home/a.txt"), HEIC);
            open_file(&setup, "a.txt");

            let view = settled(&setup);

            assert_eq!(view.notes, notes);
            if always {
                assert_not_drawn(&view);
            } else {
                assert_eq!(served(&setup, &image_of(&view).0), found(png(4_096, 4_096), "image/png"));
            }
        }
    }

    #[test]
    fn a_phones_heic_is_decoded_from_memory() {
        let previews = Arc::new(FakePreviews::of(4, 3));
        let setup = listed_with(FakeContent::new(), Arc::clone(&previews) as _);
        let source = phone_source(&[Node::File("photo.heic", 12)]);
        let files = open_phone(&setup, source, MemoryZoneFiles::new(&[("/disk/photo.heic", HEIC)]));
        open_file(&setup, "photo.heic");
        let view = settled(&setup);

        assert_serves_a_png(&setup, &image_of(&view).0);

        assert_eq!((previews.asked(), setup.content.reads()), (vec![(HEIC.len(), 8_192)], Vec::new()));
        let opened = files.calls().into_iter().filter(|call| matches!(call, ZoneCall::Open(_)));
        assert_eq!(opened.count(), 1);
    }

    #[test]
    fn its_address_is_served() {
        let bytes = png(2, 2);
        let (setup, view) = opened(&bytes);

        assert_eq!(served(&setup, &image_of(&view).0), found(bytes, "image/png"));
    }

    #[test]
    fn a_jpeg_whose_size_lies_behind_its_first_64_kib_is_drawn() {
        let profile = [&b"\xff\xe2\xff\xff"[..], &vec![0; 65_533]].concat();
        let frame = b"\xff\xc0\x00\x0b\x08\x00\x20\x00\x30\x01\x01\x11\x00";
        let bytes = [&b"\xff\xd8"[..], &profile, &profile, frame].concat();

        let (_, view) = opened(&bytes);

        let (_, width, height) = image_of(&view);
        assert_eq!((width, height), (Some(48), Some(32)));
    }

    #[test]
    fn a_picture_turned_by_its_exif_has_the_size_it_is_seen_with() {
        // 48 x 32 in its frame, a quarter turn in its EXIF.
        let (_, view) = opened(include_bytes!("../../../../fixtures/viewer/pictures/picture.jpg"));

        let (_, width, height) = image_of(&view);
        assert_eq!((width, height), (Some(32), Some(48)));
        assert!(view.facts.iter().any(|fact| fact.value == dimensions(32, 48)), "{:?}", view.facts);
    }

    #[test]
    fn info_and_back_keeps_the_address() {
        let (setup, view) = opened(&png(2, 2));

        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        let away = shown(&setup).unwrap();
        set_mode(&setup, view.viewer, ViewerMode::Image).unwrap();

        assert_eq!((away.mode, away.body), (ViewerMode::Info, info()));
        assert_eq!(shown(&setup), Some(view));
    }

    #[test]
    fn reload_gives_a_new_address_and_the_old_one_is_dead() {
        let (setup, view) = opened(&png(2, 2));
        let (old, ..) = image_of(&view);

        reload(&setup, view.viewer).unwrap();
        next_viewer(&setup);
        let again = settled(&setup);

        let (new, ..) = image_of(&again);
        assert_ne!(new, old);
        assert_eq!(served(&setup, &old), Served::NotFound);
        assert_eq!(served(&setup, &new), found(png(2, 2), "image/png"));
    }

    #[test]
    fn a_reload_on_the_info_stays_on_it() {
        let (setup, view) = opened(&png(2, 2));
        set_mode(&setup, view.viewer, ViewerMode::Info).unwrap();
        next_viewer(&setup);

        reload(&setup, view.viewer).unwrap();
        next_viewer(&setup);
        let again = settled(&setup);

        assert_eq!((again.modes, again.mode, again.body), (view.modes, ViewerMode::Info, info()));
    }

    #[test]
    fn a_picture_that_is_none_after_a_reload_is_on_its_info() {
        let (setup, view) = opened(&png(2, 2));
        setup.content.put(&root().join("home/a.txt"), b"a text now");

        reload(&setup, view.viewer).unwrap();
        next_viewer(&setup);

        assert_eq!(settled(&setup).body, read_times(2, a_text("a text now")));
    }

    #[test]
    fn an_svg_opens_without_a_size() {
        let bytes = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        let (setup, view) = opened(bytes);

        let (address, width, height) = image_of(&view);
        assert_eq!((width, height), (None, None));
        assert_eq!(value_of(&view, VIEWER_FACT_DIMENSIONS), None);
        assert_eq!(served(&setup, &address), found(bytes.to_vec(), "image/svg+xml"));
    }

    #[test]
    fn a_phones_picture_is_served_from_memory() {
        let setup = listed();
        let source = phone_source(&[Node::File("photo.png", 3)]);
        let bytes = png(8, 6);
        let files = open_phone(&setup, source, MemoryZoneFiles::new(&[("/disk/photo.png", &bytes)]));
        // The disk has another picture at the same path.
        setup.content.put(&root().join("photo.png"), &png(1, 1));
        open_file(&setup, "photo.png");
        let view = settled(&setup);
        let calls = files.calls().len();

        let (address, width, height) = image_of(&view);

        assert_eq!((width, height), (Some(8), Some(6)));
        assert_eq!(served(&setup, &address), found(bytes, "image/png"));
        assert_eq!((setup.content.reads(), files.calls().len()), (Vec::new(), calls));
    }

    #[test]
    fn open_says_opening_at_once_with_the_name() {
        let (content, gate) = FakeContent::new().held();
        let setup = listed_over(content);

        open_file(&setup, "a.txt");

        let view = next_viewer(&setup).unwrap();
        assert_eq!((view.panel, view.name.as_str()), (PanelId::Left, "a.txt"));
        assert_eq!((view.modes, view.mode), (vec![ViewerMode::Info], ViewerMode::Info));
        assert_eq!((view.facts, view.body, view.notes), (Vec::new(), ViewerBody::Opening, Vec::new()));
        gate.open();
    }

    #[test]
    fn the_snapshot_says_opening_before_open_returns() {
        let (content, gate) = FakeContent::new().held();
        let setup = listed_over(content);

        open_file(&setup, "a.txt");

        let view = shown(&setup).unwrap();
        assert_eq!((view.name.as_str(), view.body), ("a.txt", ViewerBody::Opening));
        gate.open();
    }

    #[test]
    fn the_info_of_a_file_names_its_facts_in_order() {
        let setup = listed();

        open_file(&setup, "a.txt");

        next_viewer(&setup).unwrap();
        let looked_at = next_viewer(&setup).unwrap();
        let told = next_viewer(&setup).unwrap();
        let text = |value: &str| TextArg::Text(value.to_owned());
        let made = TextArg::Date(Timestamp::from_secs(1));
        let mut facts = vec![
            fact(VIEWER_FACT_NAME, text("a.txt")),
            fact(VIEWER_FACT_SIZE, TextArg::Size(ByteSize::new(5))),
            fact(VIEWER_FACT_CREATED, made.clone()),
            fact(VIEWER_FACT_MODIFIED, made),
            fact(VIEWER_FACT_PERMISSIONS, text("rw-r--r-- (644)")),
            fact(VIEWER_FACT_OWNER, text("user")),
            fact(VIEWER_FACT_GROUP, text("staff")),
        ];
        assert_eq!((&looked_at.facts, looked_at.body), (&facts, ViewerBody::Opening));
        facts.insert(1, FactView { label: core_text(VIEWER_FACT_KIND), value: core_text(VIEWER_KIND_TEXT) });
        facts.push(fact(VIEWER_FACT_ENCODING, text("UTF-8")));
        assert_eq!((told.facts, told.body), (facts.clone(), ViewerBody::Opening));
        let shown = next_viewer(&setup).unwrap();
        assert_eq!((&shown.facts, shown.body), (&facts, an_uncounted_text("hello")));
        facts.push(FactView { label: core_text(VIEWER_FACT_ENDINGS), value: core_text(VIEWER_ENDINGS_NONE) });
        facts.push(fact(VIEWER_FACT_LINES, TextArg::Count(1)));
        let counted = next_viewer(&setup).unwrap();
        assert_eq!((counted.facts, counted.body), (facts, a_text("hello")));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn the_kind_comes_from_the_bytes_not_the_name() {
        let setup = listed();
        setup.content.put(&root().join("home/a.txt"), b"\x89PNG\r\n\x1a\n");

        open_file(&setup, "a.txt");

        assert_eq!(kind_of(&settled(&setup)), Some(core_text(VIEWER_KIND_PICTURE)));
    }

    #[test]
    fn the_snapshot_holds_the_viewer() {
        let setup = listed();
        open_file(&setup, "a.txt");
        let view = settled(&setup);
        assert_eq!(shown(&setup), Some(view));

        close(&setup).unwrap();

        assert_eq!(next_viewer(&setup), None);
        assert_eq!(shown(&setup), None);
    }

    #[test]
    fn the_viewer_stays_while_its_panel_goes_elsewhere() {
        let setup = listed();
        open_file(&setup, "a.txt");
        let view = settled(&setup);

        setup.engine.sort_by(PanelId::Left, SortKey::Size).unwrap();
        setup.engine.open_parent(PanelId::Left).unwrap();
        next_event(&setup.events, |event| {
            matches!(event, Event::PanelChanged { panel: PanelId::Left, view }
                if view.folder.segments.is_empty() && view.listing == ListingState::Ready)
        });

        assert_eq!(shown(&setup), Some(view));
        assert_eq!(published_to_the_end(&setup), []);
    }

    #[test]
    fn the_file_is_the_one_of_the_rows_shown_while_another_folder_is_opened() {
        let setup = listed();
        setup.content.put(&stick_root().join("a.txt"), b"of the stick");
        let (source, listing) = stick_source(&[Node::File("a.txt", 12)]).held();
        let zone = plug(&setup, Arc::new(source));
        cursor_on(&setup, PanelId::Left, "a.txt");
        setup.engine.open_zone(PanelId::Left, zone).unwrap();
        assert!(listing.wait_until_reached());

        open(&setup).unwrap();

        assert_eq!(settled(&setup).body, a_text("hello"));
        let read: Vec<_> = setup.content.reads().into_iter().map(|read| read.path).collect();
        assert!(read.iter().all(|path| *path == root().join("home/a.txt")), "{read:?}");
        // Its zone is the disk's: the stick's end is not its own.
        setup.zones.remove(&stick_key());
        listing.open();
        zones_where(&setup.events, |zones| !zones.iter().any(|zone| zone.name == "STICK"));
        assert_eq!(shown(&setup).map(|view| view.name), Some("a.txt".to_owned()));
    }

    #[test]
    fn at_most_64_kib_are_read_for_the_info() {
        let setup = listed();
        let path = root().join("home/a.txt");
        // A file that the system draws: any other one shows more than its info.
        setup.content.put(&path, &[b"%PDF-1.7".as_slice(), &vec![0; 200 * 1024]].concat());

        open_file(&setup, "a.txt");

        assert_eq!(settled(&setup).body, info());
        assert_eq!(setup.content.reads(), [ContentRead { path, offset: 0, len: 64 * 1024 }]);
    }

    #[test]
    fn the_mode_that_is_shown_changes_nothing() {
        let setup = listed();
        open_file(&setup, "a.txt");
        let view = settled(&setup);

        assert_eq!(set_mode(&setup, view.viewer, view.mode), Ok(()));

        assert_no_event_before_the_barrier(&setup);
        assert_eq!(shown(&setup), Some(view));
    }

    #[test]
    fn a_file_that_changed_is_read_again_once_with_a_note() {
        let path = root().join("home/a.txt");
        let changed = AtomicBool::new(false);
        let content = {
            let path = path.clone();
            FakeContent::new().before_reads(move |content| {
                if !changed.swap(true, Ordering::SeqCst) {
                    content.replace(&path, b"%PDF-1.7");
                }
            })
        };
        let setup = listed_over(content);

        open_file(&setup, "a.txt");

        let view = settled(&setup);
        assert_eq!((&view.body, &view.notes), (&info(), &vec![core_text(VIEWER_NOTE_CHANGED)]));
        assert_eq!(value_of(&view, VIEWER_FACT_KIND), Some(core_text(VIEWER_KIND_DRAWN)));
        assert_eq!(value_of(&view, VIEWER_FACT_SIZE), Some(plain(TextArg::Size(ByteSize::new(8)))));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(paths_read(&setup), [path.clone(), path]);
    }

    #[test]
    fn a_file_that_grew_has_a_note_and_is_not_read_again() {
        let setup = listed_over(growing_once());

        open_file(&setup, "a.txt");

        let view = settled(&setup);
        assert_eq!((&view.body, &view.notes), (&a_text("hello"), &vec![core_text(VIEWER_NOTE_GROWN)]));
        assert_eq!(value_of(&view, VIEWER_FACT_SIZE), Some(plain(TextArg::Size(ByteSize::new(5)))));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(setup.content.reads().len(), 3, "what it is, its rows, then its lines");
    }

    #[test]
    fn reload_reads_the_file_again_and_drops_the_notes() {
        let setup = listed_over(growing_once());
        open_file(&setup, "a.txt");
        let before = settled(&setup);

        reload(&setup, before.viewer).unwrap();

        let opening = next_viewer(&setup).unwrap();
        assert_eq!((opening.viewer, &opening.body), (before.viewer, &ViewerBody::Opening));
        assert_eq!((opening.facts, opening.notes), (Vec::new(), Vec::new()));
        let view = settled(&setup);
        assert_eq!(
            (view.viewer, &view.body, &view.notes),
            (before.viewer, &read_times(2, a_text("hello 12")), &Vec::new())
        );
        assert_eq!(value_of(&view, VIEWER_FACT_SIZE), Some(plain(TextArg::Size(ByteSize::new(8)))));
        assert_eq!(setup.content.reads().len(), 6);
    }

    #[test]
    fn after_a_reload_each_fact_stands_once() {
        let setup = listed();
        for name in ["a.txt", "docs"] {
            open_file(&setup, name);
            let mut before = settled(&setup);
            if name == "docs" {
                before = next_viewer(&setup).unwrap();
            }

            reload(&setup, before.viewer).unwrap();

            let mut after = settled(&setup);
            if name == "docs" {
                after = next_viewer(&setup).unwrap();
            }
            let body = if name == "docs" { before.body } else { read_times(2, before.body) };
            assert_eq!(after, ViewerView { body, ..before });
            for fact in &after.facts {
                assert_eq!(after.facts.iter().filter(|other| other.label == fact.label).count(), 1, "{fact:?}");
            }
        }
    }

    #[test]
    fn the_snapshot_says_opening_before_reload_returns() {
        let (gate, is_held) = (Arc::new(Gate::new()), Arc::new(AtomicBool::new(false)));
        let (held, holds) = (Arc::clone(&gate), Arc::clone(&is_held));
        let setup = listed_over(FakeContent::new().before_reads(move |_| {
            if holds.load(Ordering::SeqCst) {
                held.wait_or_cancel(&CancelToken::new());
            }
        }));
        open_file(&setup, "a.txt");
        let viewer = settled(&setup).viewer;

        is_held.store(true, Ordering::SeqCst);
        reload(&setup, viewer).unwrap();

        let view = shown(&setup).unwrap();
        assert_eq!((view.viewer, view.body), (viewer, ViewerBody::Opening));
        gate.open();
    }

    #[test]
    fn the_info_of_a_folder_counts_what_it_holds() {
        let setup = listed();
        setup.content.folder(&stick_root().join("docs"));
        let tree = [Node::File("docs/a.txt", 5), Node::File("docs/in/b.txt", 7), Node::File("docs/in/c.txt", 1)];
        let zone = plug(&setup, Arc::new(stick_source(&tree).with_link_to_folder("docs/out", "docs")));
        open_zone(&setup, zone);

        open_file(&setup, "docs");

        let first = settled(&setup);
        let labels = |view: &ViewerView| view.facts.iter().map(|fact| fact.label.clone()).collect::<Vec<_>>();
        let mut expected = [
            VIEWER_FACT_NAME,
            VIEWER_FACT_KIND,
            VIEWER_FACT_CREATED,
            VIEWER_FACT_MODIFIED,
            VIEWER_FACT_PERMISSIONS,
            VIEWER_FACT_OWNER,
            VIEWER_FACT_GROUP,
        ]
        .map(core_text)
        .to_vec();
        assert_eq!((labels(&first), &first.body), (expected.clone(), &info()));
        assert_eq!((&first.modes, kind_of(&first)), (&vec![ViewerMode::Info], Some(core_text(VIEWER_KIND_FOLDER))));
        let counted = next_viewer(&setup).unwrap();
        expected.extend([VIEWER_FACT_HOLDS, VIEWER_FACT_SIZE].map(core_text));
        assert_eq!(labels(&counted), expected);
        let holds = core_text(VIEWER_FACT_HOLDS_VALUE).with("count", TextArg::Count(5));
        assert_eq!(value_of(&counted, VIEWER_FACT_HOLDS), Some(holds));
        assert_eq!(value_of(&counted, VIEWER_FACT_SIZE), Some(plain(TextArg::Size(ByteSize::new(5 + 7 + 1 + 4)))));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(setup.content.reads(), []);
    }

    #[test]
    fn a_link_shows_its_target_with_a_note() {
        let setup = listed();

        open_file(&setup, "link");

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.body), ("a.txt", &a_text("hello")));
        assert_eq!(view.notes, [link_note("link")]);
        assert_eq!(value_of(&view, VIEWER_FACT_NAME), Some(plain(TextArg::Text("a.txt".to_owned()))));
        assert_eq!(value_of(&view, VIEWER_FACT_LINK), Some(a_path(&root().join("home/a.txt"))));
        assert_eq!(kind_of(&view), Some(core_text(VIEWER_KIND_TEXT)));
        assert_eq!(paths_read(&setup), vec![root().join("home/a.txt"); 3]);
    }

    #[test]
    fn a_link_to_a_folder_shows_the_folder() {
        let setup = listed();
        setup.content.link(&root().join("home/link"), Path::new("docs"));

        open_file(&setup, "link");

        let view = settled(&setup);
        assert_eq!((view.name.as_str(), &view.notes), ("docs", &vec![link_note("link")]));
        let counted = next_viewer(&setup).unwrap();
        let holds = core_text(VIEWER_FACT_HOLDS_VALUE).with("count", TextArg::Count(1));
        assert_eq!(value_of(&counted, VIEWER_FACT_HOLDS), Some(holds));
    }

    #[test]
    fn a_reload_stays_with_what_the_link_led_to() {
        let setup = listed();
        open_file(&setup, "link");
        let before = settled(&setup);
        setup.content.link(&root().join("home/link"), Path::new("b.txt"));

        reload(&setup, before.viewer).unwrap();

        assert_eq!(settled(&setup), ViewerView { body: read_times(2, before.body), ..before });
    }

    #[test]
    fn the_info_of_a_phones_file() {
        let setup = listed();
        let made = Timestamp::from_secs(7);
        let source = phone_source(&[Node::File("photo.jpg", 3)]).with_modified("photo.jpg", made);
        let files = open_phone(&setup, source, MemoryZoneFiles::new(&[("/disk/photo.jpg", b"\xff\xd8\xff")]));

        open_file(&setup, "photo.jpg");

        next_viewer(&setup).unwrap();
        let mut facts = vec![
            fact(VIEWER_FACT_NAME, TextArg::Text("photo.jpg".to_owned())),
            fact(VIEWER_FACT_SIZE, TextArg::Size(ByteSize::new(3))),
            fact(VIEWER_FACT_MODIFIED, TextArg::Date(made)),
        ];
        let looked_at = next_viewer(&setup).unwrap();
        assert_eq!((&looked_at.facts, &looked_at.body), (&facts, &ViewerBody::Opening));
        facts.insert(1, FactView { label: core_text(VIEWER_FACT_KIND), value: core_text(VIEWER_KIND_PICTURE) });
        let told = next_viewer(&setup).unwrap();
        assert_eq!((&told.facts, &told.body), (&facts, &ViewerBody::Opening));
        let answered = next_viewer(&setup).unwrap();
        assert_eq!(answered.facts, facts);
        assert_not_drawn(&answered);
        assert_eq!(published_to_the_end(&setup), []);
        let path = root().join("photo.jpg");
        assert_eq!(files.calls(), [ZoneCall::Look(path.clone()), ZoneCall::Open(path)]);
        assert_eq!(setup.content.reads(), [], "the disk is not read");
    }

    #[test]
    fn a_phones_folder_has_its_name_and_kind_alone() {
        let setup = listed();
        let source = phone_source(&[Node::File("DCIM/a.jpg", 3)]).with_modified("DCIM", Timestamp::from_secs(7));
        let files = open_phone(&setup, source, MemoryZoneFiles::new(&[]));

        open_file(&setup, "DCIM");

        let view = settled(&setup);
        let name = fact(VIEWER_FACT_NAME, TextArg::Text("DCIM".to_owned()));
        let kind = FactView { label: core_text(VIEWER_FACT_KIND), value: core_text(VIEWER_KIND_FOLDER) };
        assert_eq!((&view.facts, &view.body), (&vec![name, kind], &info_of_a_phone()));
        assert_eq!(published_to_the_end(&setup), []);
        assert_eq!(files.calls(), []);
    }
}
