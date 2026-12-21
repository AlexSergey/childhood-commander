//! Go to folder through the engine's public API: the dialog, its answer and what the listing makes of the path.

use std::path::Path;
use std::sync::Arc;

use crate::history::{back, cursor, folder, ready_in, view_of};
use crate::support::{
    Setup, engine_denying, engine_with_source, engine_with_source_and_settings, events_until, next_event, root,
    wait_both_ready, zones_where,
};
use commander_core::{
    AnswerKey, CommandError, Event, FieldAnswer, FieldId, FieldValue, FieldViewKind, GO_TO_FIELD, PanelId,
    QUESTION_GO_TO_TITLE, QuestionId, QuestionView, SHOW_HIDDEN_SETTING, SettingValue, SourceError, StoredSettings,
    Text, ZoneInfo, ZoneKey, ZoneKind, core_text,
};
use commander_testing::{FakeFolderSource, MemorySettingsStore, Node, startup_disk};

const LEFT: PanelId = PanelId::Left;

/// `docs` with a file and a folder, and a hidden folder, in the home folder.
const TREE: &[Node<'_>] =
    &[Node::File("home/docs/a.txt", 1), Node::Folder("home/docs/inner"), Node::File("home/.hidden/b.txt", 1)];

fn listed_with(store: MemorySettingsStore) -> Setup {
    let setup = engine_with_source_and_settings(FakeFolderSource::new(&root(), TREE).unwrap(), store);
    wait_both_ready(&setup);
    setup
}

fn listed() -> Setup {
    listed_with(MemorySettingsStore::new())
}

/// Asks Go to folder for the left panel and returns the dialog as shown.
fn ask(setup: &Setup) -> QuestionView {
    setup.engine.go_to_folder(LEFT).unwrap();
    asked(setup)
}

/// The next question asked.
fn asked(setup: &Setup) -> QuestionView {
    let Event::QuestionAsked { question } =
        next_event(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }))
    else {
        unreachable!("only asked questions are awaited")
    };
    *question
}

fn typed(text: &str) -> Vec<FieldAnswer> {
    vec![FieldAnswer { field: FieldId::new(GO_TO_FIELD).unwrap(), value: FieldValue::Text(text.to_owned()) }]
}

/// Asks the dialog and answers Go with `text`.
fn go(setup: &Setup, text: &str) -> Result<(), CommandError> {
    let shown = ask(setup);
    setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, typed(text))
}

/// Goes to `text` and returns the left panel once it is listed in `name`.
fn gone_to(setup: &Setup, text: &str, name: &str) -> commander_core::PanelView {
    go(setup, text).unwrap();
    ready_in(setup, LEFT, name)
}

/// Folders, files and a link to complete among, in the home folder.
const COMPLETING: &[Node<'_>] = &[
    Node::Folder("home/Docs"),
    Node::Folder("home/dev"),
    Node::Folder("home/Music"),
    Node::Folder("home/.dot"),
    Node::File("home/d.txt", 1),
    Node::File("home/dlink", 1),
];

fn completing() -> Setup {
    let source = FakeFolderSource::new(&root(), COMPLETING).unwrap().with_links(&["home/dlink"]);
    let setup = engine_with_source(source);
    wait_both_ready(&setup);
    setup
}

/// The folder and the file of `TREE` on a disk that ignores case: the names in capitals are other spellings.
fn respelled() -> Setup {
    let home = root().join("home");
    let source = FakeFolderSource::new(&root(), TREE)
        .unwrap()
        .with_real_path("home/DOCS", &home.join("docs"))
        .with_real_path("home/DOCS/INNER", &home.join("docs/inner"))
        .with_real_path("home/DOCS/A.TXT", &home.join("docs/a.txt"));
    let setup = engine_with_source(source);
    wait_both_ready(&setup);
    setup
}

/// What the core answered to a completion: the question, the text, the items and their common start.
type Completed = (QuestionId, String, Vec<String>, Option<String>);

fn completions(event: Event) -> Completed {
    let Event::FolderCompletions { question, text, items, common } = event else {
        unreachable!("only completions are awaited")
    };
    (question, text, items, common)
}

/// Asks `text` of the shown dialog and waits for the answer.
fn complete(setup: &Setup, question: QuestionId, text: &str) -> Completed {
    setup.engine.complete_folder(question, text.to_owned()).unwrap();
    completions(next_event(&setup.events, |event| matches!(event, Event::FolderCompletions { .. })))
}

fn field_of(shown: &QuestionView) -> (String, Vec<String>) {
    let FieldViewKind::Text { value, suggestions, .. } = &shown.fields[0].kind else {
        unreachable!("the folder is a text")
    };
    (value.clone(), suggestions.clone())
}

fn names(view: &commander_core::PanelView) -> Vec<&str> {
    view.rows.entries.iter().map(|entry| entry.name.as_str()).collect()
}

mod negative {
    use super::*;

    #[test]
    fn a_path_outside_every_zone_stays_in_the_dialog() {
        let setup = listed();
        let before = view_of(&setup, LEFT);
        let shown = ask(&setup);

        let refused = setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, typed("/etc")).unwrap_err();

        let CommandError::InvalidFields { problems } = refused else { unreachable!("{refused:?}") };
        let problems: Vec<(&str, &str)> =
            problems.iter().map(|problem| (problem.field.as_str(), problem.text.key().as_str())).collect();
        assert_eq!(problems, [(GO_TO_FIELD, "core.field.problem.go-to.outside-zones")]);
        assert_eq!(setup.engine.snapshot().unwrap().question.map(|question| question.id), Some(shown.id));
        assert_eq!(view_of(&setup, LEFT), before);
    }

    #[test]
    fn a_missing_path_asks_again_with_its_problem() {
        let setup = listed();
        go(&setup, "~/nope").unwrap();

        let seen = events_until(&setup.events, |event| matches!(event, Event::QuestionAsked { .. }));

        assert!(!seen.iter().any(|event| matches!(event, Event::OpenFailed { .. })), "{seen:?}");
        let Some(Event::QuestionAsked { question }) = seen.last() else { unreachable!("the last is the question") };
        assert_eq!(question.title, core_text(QUESTION_GO_TO_TITLE));
        assert_eq!(field_of(question).0, "~/nope");
        let problems: Vec<(&str, &str)> =
            question.problems.iter().map(|problem| (problem.field.as_str(), problem.text.key().as_str())).collect();
        assert_eq!(problems, [(GO_TO_FIELD, "core.field.problem.go-to.missing")]);
        let view = view_of(&setup, LEFT);
        assert_eq!((folder(&view), view.listing), ("home", commander_core::ListingState::Ready));
    }

    #[test]
    fn a_denied_folder_fails_as_an_open() {
        let setup = engine_denying(TREE, &["home/docs/inner"]);
        wait_both_ready(&setup);
        go(&setup, "~/docs/inner").unwrap();

        let Event::OpenFailed { panel, reason } =
            next_event(&setup.events, |event| matches!(event, Event::OpenFailed { .. }))
        else {
            unreachable!("only a failed open is awaited")
        };

        assert_eq!((panel, reason), (LEFT, Text::new(SourceError::PermissionDenied.text())));
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
        assert_eq!(folder(&view_of(&setup, LEFT)), "home");
    }

    #[test]
    fn a_real_path_outside_every_zone_opens_as_typed() {
        let source = FakeFolderSource::new(&root(), TREE).unwrap().with_real_path("home/docs", Path::new("/etc"));
        let setup = engine_with_source(source);
        wait_both_ready(&setup);

        let view = gone_to(&setup, "~/docs", "docs");

        assert_eq!(names(&view), ["..", "inner", "a.txt"]);
    }

    #[test]
    fn a_completion_overtaken_is_not_sent() {
        let source = FakeFolderSource::new(&root(), COMPLETING).unwrap();
        let (source, gate) = source.with_held("home/Docs");
        let setup = engine_with_source(source);
        wait_both_ready(&setup);
        let shown = ask(&setup);

        setup.engine.complete_folder(shown.id, "~/Docs/x".to_owned()).unwrap();
        setup.engine.complete_folder(shown.id, "~/M".to_owned()).unwrap();
        // The second text is answered while the first listing is still held; then the gate opens and the engine's
        // workers are joined, so nothing is left to come.
        let second = next_event(&setup.events, |event| matches!(event, Event::FolderCompletions { .. }));
        gate.open();
        setup.engine.shutdown();
        let mut seen = vec![second];
        seen.extend(setup.events.try_iter());
        let answers: Vec<Completed> = seen
            .into_iter()
            .filter(|event| matches!(event, Event::FolderCompletions { .. }))
            .map(completions)
            .collect();
        assert_eq!(answers, [(shown.id, "~/M".to_owned(), vec!["~/Music/".to_owned()], Some("~/Music/".to_owned()))]);
    }

    #[test]
    fn a_completion_for_a_question_not_shown_is_refused() {
        let setup = completing();
        let shown = ask(&setup);
        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, typed("~")).unwrap();

        let refused = setup.engine.complete_folder(shown.id, "~/d".to_owned());

        assert_eq!(refused, Err(CommandError::UnknownQuestion { question: shown.id }));
        assert_eq!(
            setup.engine.complete_folder(QuestionId::new(999), "~/d".to_owned()),
            Err(CommandError::UnknownQuestion { question: QuestionId::new(999) })
        );
    }

    #[test]
    fn a_text_outside_every_zone_completes_nothing() {
        let setup = completing();
        let shown = ask(&setup);

        assert_eq!(complete(&setup, shown.id, "/etc/x"), (shown.id, "/etc/x".to_owned(), Vec::new(), None));
        assert_eq!(complete(&setup, shown.id, "~root/x"), (shown.id, "~root/x".to_owned(), Vec::new(), None));
    }

    #[test]
    fn files_and_links_are_never_completions() {
        let setup = completing();
        let shown = ask(&setup);

        assert_eq!(complete(&setup, shown.id, "~/dl"), (shown.id, "~/dl".to_owned(), Vec::new(), None));
        assert_eq!(complete(&setup, shown.id, "~/d.t").2, Vec::<String>::new());
    }

    #[test]
    fn a_folder_that_is_not_there_completes_nothing() {
        let setup = completing();
        let shown = ask(&setup);

        assert_eq!(complete(&setup, shown.id, "~/nope/x"), (shown.id, "~/nope/x".to_owned(), Vec::new(), None));
    }

    #[test]
    fn cancel_changes_nothing() {
        let setup = listed();
        let before = view_of(&setup, LEFT);
        let shown = ask(&setup);

        setup.engine.answer_question(shown.id, AnswerKey::Cancel, false, typed("~/docs")).unwrap();

        setup.engine.activate_panel(PanelId::Right).unwrap();
        let mut seen = events_until(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));
        seen.retain(|event| !matches!(event, Event::MenuChanged { .. }));
        assert_eq!(
            seen,
            [Event::QuestionClosed { question: shown.id }, Event::ActivePanelChanged { panel: PanelId::Right }]
        );
        assert_eq!(view_of(&setup, LEFT), before);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_file_opens_its_folder_with_the_cursor_on_it() {
        let setup = listed();

        let view = gone_to(&setup, "~/docs/a.txt", "docs");

        assert_eq!(cursor(&view), "a.txt");
        assert_eq!(setup.engine.snapshot().unwrap().question, None);
    }

    #[test]
    fn a_folder_opens_and_is_in_the_history() {
        let setup = listed();

        let view = gone_to(&setup, "~/docs/inner", "inner");
        assert_eq!(view.folder.segments.last().map(String::as_str), Some("inner"));

        let view = back(&setup, "home");
        assert_eq!(folder(&view), "home");
    }

    #[test]
    fn a_folder_typed_in_another_spelling_is_one_with_the_folder() {
        let setup = respelled();
        gone_to(&setup, "~/docs", "docs");

        let view = gone_to(&setup, "~/DOCS/INNER", "inner");
        assert_eq!(view.folder.segments, ["home", "docs", "inner"], "as the disk writes it");
        gone_to(&setup, "~/DOCS", "docs");

        let shown = ask(&setup);
        let recent = ["~/docs", "~/docs/inner", "~"].map(str::to_owned).to_vec();
        assert_eq!(field_of(&shown), ("~/docs".to_owned(), recent), "each folder once");
    }

    #[test]
    fn a_file_typed_in_another_spelling_gets_the_cursor() {
        let setup = respelled();

        let view = gone_to(&setup, "~/DOCS/A.TXT", "docs");

        assert_eq!(cursor(&view), "a.txt");
        assert_eq!(view.folder.segments, ["home", "docs"]);
    }

    #[test]
    fn a_link_to_a_volume_opens_on_that_volume() {
        let stick = Path::new("/Volumes/STICK");
        let photos = stick.join("Photos");
        let source = FakeFolderSource::new(&root(), TREE).unwrap().with_real_path("home/stick", &photos);
        let setup = engine_with_source(source);
        wait_both_ready(&setup);
        let on_stick = FakeFolderSource::new(stick, &[Node::Folder("Photos/2024/May")]).unwrap();
        let info =
            ZoneInfo { key: ZoneKey::new("/Volumes/STICK"), kind: ZoneKind::Volume, ..startup_disk(stick, "STICK") };
        setup.zones.add(info, Arc::new(on_stick));
        let zones = zones_where(&setup.events, |zones| zones.len() == 2);
        let zone = zones.iter().find(|zone| zone.name == "STICK").unwrap().id;

        let shown = ask(&setup);
        assert_eq!(complete(&setup, shown.id, "~/stick/2").2, ["~/stick/2024/"], "what was typed stays as typed");
        setup.engine.answer_question(shown.id, AnswerKey::Confirm, false, typed("~/stick/2024")).unwrap();
        let view = ready_in(&setup, LEFT, "2024");

        assert_eq!((view.zone, names(&view)), (zone, vec!["..", "May"]));
    }

    #[test]
    fn tilde_and_a_relative_path_open_their_folders() {
        let setup = listed();

        gone_to(&setup, "docs", "docs");
        gone_to(&setup, "./inner/", "inner");
        gone_to(&setup, "../..", "home");
        gone_to(&setup, "/disk/home/docs", "docs");
        let view = gone_to(&setup, "~", "home");

        assert_eq!(names(&view), ["..", ".hidden", "docs"]);
    }

    #[test]
    fn a_hidden_folder_typed_shows_its_contents() {
        let values = [(SHOW_HIDDEN_SETTING.to_owned(), SettingValue::Toggle(false))];
        let setup = listed_with(MemorySettingsStore::with(StoredSettings { values: values.into() }));

        let view = gone_to(&setup, "~/.hidden", ".hidden");

        assert_eq!(names(&view), ["..", "b.txt"]);
    }

    #[test]
    fn completions_are_folders_starting_with_the_rest() {
        let setup = completing();
        let shown = ask(&setup);

        let (question, text, items, common) = complete(&setup, shown.id, "~/d");

        assert_eq!((question, text.as_str()), (shown.id, "~/d"));
        assert_eq!(items, ["~/dev/", "~/Docs/"]);
        assert_eq!(common, None);
        assert_eq!(
            complete(&setup, shown.id, "~/DO"),
            (shown.id, "~/DO".to_owned(), vec!["~/Docs/".to_owned()], Some("~/Docs/".to_owned()))
        );
        assert_eq!(complete(&setup, shown.id, "~/.").2, ["~/.dot/"]);
        assert_eq!(complete(&setup, shown.id, "~/").2, ["~/dev/", "~/Docs/", "~/Music/"]);
    }

    #[test]
    fn a_relative_text_completes_from_the_panels_folder() {
        let setup = completing();
        let shown = ask(&setup);

        let (_, _, items, common) = complete(&setup, shown.id, "mu");

        assert_eq!((items, common), (vec!["Music/".to_owned()], Some("Music/".to_owned())));
        assert_eq!(complete(&setup, shown.id, "../h").2, ["../home/"]);
    }

    #[test]
    fn the_recent_folders_are_the_suggestions() {
        let setup = listed();
        let first = ask(&setup);
        assert_eq!(field_of(&first), ("~".to_owned(), Vec::new()));
        setup.engine.answer_question(first.id, AnswerKey::Confirm, false, typed("~/docs")).unwrap();
        ready_in(&setup, LEFT, "docs");

        let shown = ask(&setup);

        assert_eq!(field_of(&shown), ("~/docs".to_owned(), vec!["~/docs".to_owned(), "~".to_owned()]));
    }
}
