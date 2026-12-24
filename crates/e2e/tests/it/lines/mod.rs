//! The event writer of the end-to-end tests: one line per event, in a stable order of fields, so a golden file shows
//! what the user would have seen. An entry is written by its name, never by its id; a path relative to the fixture root.

use std::collections::BTreeMap;
use std::path::Path;

use commander_core::{
    AnswerKey, CancelShown, EntryId, EntryView, Event, FavouritesView, FieldViewKind, FilterView, ModuleView,
    OperationOutcome, OperationProgress, OutcomeDisplay, PanelView, PickerItemKind, PickerView, PlaceState,
    QuestionBody, QuestionView, Sort, Text, TextArg, ViewBody, ViewerBody, ViewerView, ZoneId, ZoneView,
};
use serde::Serialize;

/// What stands for the sandbox's own path in a golden: a program question holds absolute paths.
pub(crate) const SANDBOX_PATH: &str = "/sandbox";

/// The names of the entries seen so far, by id.
pub(crate) type Names = BTreeMap<EntryId, String>;

/// The names of the zones off the startup disk seen so far, by id.
pub(crate) type ZoneNames = BTreeMap<ZoneId, String>;

/// Remembers the names of the rows `view` carries.
pub(crate) fn remember(names: &mut Names, view: &PanelView) {
    names.extend(view.rows.entries.iter().map(|entry| (entry.id, entry.name.clone())));
}

fn edge(entry: Option<&EntryView>) -> &str {
    entry.map_or("-", |entry| entry.name.as_str())
}

/// ` filter=<quick>|<mask>|<left out>`, each text as given or `-`; nothing for an open filter that leaves nothing out.
fn filter_line(filter: &FilterView) -> String {
    if *filter == FilterView::default() {
        return String::new();
    }
    let text = |text: &Option<String>| text.clone().unwrap_or_else(|| "-".to_owned());
    format!(" filter={}|{}|{}", text(&filter.quick), text(&filter.mask), filter.left_out)
}

/// An event as one line: its type, then its fields in a stable order. A `PanelChanged` as
/// `panel folder total rows=<first>..<end> [<first name> .. <last name>] cursor=<name>@<index> listing`.
pub(crate) fn event_line(event: &Event, names: &Names, root: &Path) -> String {
    event_line_in(event, names, &ZoneNames::new(), root)
}

/// As `event_line`; a panel in one of `zones` says it: `panel-changed panel=Right zone=<name> folder=..`.
pub(crate) fn event_line_in(event: &Event, names: &Names, zones: &ZoneNames, root: &Path) -> String {
    match event {
        Event::PanelChanged { panel, view } => {
            let first = view.rows.first;
            let end = first as usize + view.rows.entries.len();
            let cursor = view.cursor.as_ref().map_or("none".to_owned(), |at| {
                format!("{}@{}", names.get(&at.entry).map_or("?", String::as_str), at.index)
            });
            let sort =
                if view.sort == Sort::default() { String::new() } else { format!(" sort={}", view.sort.stored()) };
            let zone = zones.get(&view.zone).map_or(String::new(), |name| format!(" zone={name}"));
            let filter = filter_line(&view.filter);
            format!(
                "panel-changed panel={panel:?}{zone} folder=/{} total={} rows={first}..{end} [{} .. {}] cursor={cursor} \
                 selected={}{sort}{filter} listing={:?} status={}",
                view.folder.segments.join("/"),
                view.total,
                edge(view.rows.entries.first()),
                edge(view.rows.entries.last()),
                view.selected,
                view.listing,
                text_line(&view.status, root),
            )
        }
        Event::ZonesChanged { zones } => zones_line(zones, root),
        Event::OpenFailed { panel, reason } => {
            format!("open-failed panel={panel:?} reason={}", text_line(reason, root))
        }
        Event::ModuleShows { view, module, content } => {
            format!("module-shows view={} module={} {}", view.get(), module.as_str(), view_line(content, root))
        }
        Event::ViewClosed { view } => format!("view-closed view={}", view.get()),
        Event::ActivePanelChanged { panel } => format!("active-panel-changed panel={panel:?}"),
        Event::ActionFailed { action, reason } => format!(
            "action-failed action={}.{} reason={}",
            action.module().as_str(),
            action.name(),
            text_line(reason, root)
        ),
        Event::ProgramFailed { command, reason } => {
            format!("program-failed command={} reason={}", command.get(), text_line(reason, root))
        }
        Event::QuestionAsked { question } => question_line(question, root),
        Event::QuestionClosed { question } => format!("question-closed id={}", question.get()),
        Event::OperationStarted { operation, kind, title } => {
            format!("operation-started id={} kind={} title={}", operation.get(), kebab(kind), text_line(title, root))
        }
        Event::OperationProgress { operation, progress } => progress_line(operation.get(), progress),
        Event::OperationFinished { operation, outcome, summary, display } => {
            finished_line(operation.get(), outcome, summary, *display, root)
        }
        Event::ZoneActFailed { zone, reason } => {
            let zone = zones.get(zone).cloned().unwrap_or_else(|| zone.get().to_string());
            format!("zone-act-failed zone={zone} reason={}", text_line(reason, root))
        }
        Event::LinkedChanged { linked, reason } => {
            let reason = reason.as_ref().map_or_else(|| "none".to_owned(), |reason| text_line(reason, root));
            format!("linked-changed linked={linked} reason={reason}")
        }
        Event::FavouritesChanged { favourites, removed } => favourites_line(favourites, removed.as_ref(), root),
        Event::PickerChanged { picker: None } => "picker-changed closed".to_owned(),
        Event::PickerChanged { picker: Some(picker) } => picker_line(picker, root),
        Event::ViewerChanged { viewer: None } => "viewer-changed closed".to_owned(),
        Event::ViewerChanged { viewer: Some(viewer) } => viewer_line("viewer-changed", viewer),
        Event::QuickViewChanged { quick_view: None } => "quick-view-changed off".to_owned(),
        Event::QuickViewChanged { quick_view: Some(viewer) } => viewer_line("quick-view-changed", viewer),
        Event::KeymapChanged { keymap, actions, .. } => {
            format!("keymap-changed bindings={} actions={}", keymap.len(), actions.len())
        }
        other => format!("{other:?}").replace(&*root.to_string_lossy(), SANDBOX_PATH),
    }
}

/// `favourites-changed tabs=[<name>(<kind>)[:greyed], ..] read-only=<bool> removed=<text_line, or none>`, so no
/// golden records the event's `Debug` form.
fn favourites_line(favourites: &FavouritesView, removed: Option<&Text>, root: &Path) -> String {
    let tabs: Vec<String> = favourites
        .tabs
        .iter()
        .map(|tab| {
            let greyed = if tab.available { "" } else { ":greyed" };
            format!("{}({}){greyed}", tab.name, kebab(&tab.kind))
        })
        .collect();
    let removed = removed.map_or_else(|| "none".to_owned(), |removed| text_line(removed, root));
    format!("favourites-changed tabs=[{}] read-only={} removed={removed}", tabs.join(", "), favourites.read_only)
}

/// `picker-changed list=<kind> panel=<Left|Right> typed="<typed>" items=[<item>, ..]`, an item written
/// `<name>[(group)][(<letter>)][:missing|:zone-absent][*]`: its `name` is its label's `name` argument (a zone's, a
/// folder's or a favourite's name), a place's key's last segment; `(group)` marks a group of favourites, `*` the current
/// one; the sandbox's own path is written `SANDBOX_PATH`.
fn picker_line(picker: &PickerView, root: &Path) -> String {
    let items: Vec<String> = picker
        .items
        .iter()
        .map(|item| {
            let name = match item.label.args().get("name") {
                Some(TextArg::Text(name)) => name.clone(),
                _ => item.label.key().as_str().rsplit('.').next().unwrap_or_default().to_owned(),
            };
            let group = if item.kind == PickerItemKind::Group { "(group)" } else { "" };
            let letter = item.letter.map_or(String::new(), |letter| format!("({letter})"));
            let state = match item.state {
                PlaceState::Here => "",
                PlaceState::Missing => ":missing",
                PlaceState::ZoneAbsent => ":zone-absent",
            };
            let current = if item.current { "*" } else { "" };
            format!("{}{group}{letter}{state}{current}", name.replace(&*root.to_string_lossy(), SANDBOX_PATH))
        })
        .collect();
    format!(
        "picker-changed list={} panel={:?} typed=\"{}\" items=[{}]",
        kebab(&picker.kind),
        picker.panel,
        picker.typed,
        items.join(", ")
    )
}

/// `<event> name=<name> mode=<mode> body=<kind> notes=[<key>, ..]`: never the body or a fact, so no golden holds
/// what is in a file.
fn viewer_line(event: &str, viewer: &ViewerView) -> String {
    let body = match viewer.body {
        ViewerBody::Opening => "opening",
        ViewerBody::Failed { .. } => "failed",
        ViewerBody::Info { .. } => "info",
        ViewerBody::Image { .. } => "image",
        ViewerBody::Text(_) => "text",
        ViewerBody::Hex(_) => "hex",
        ViewerBody::Table(_) => "table",
        ViewerBody::Tree(_) => "tree",
        ViewerBody::Markdown { .. } => "markdown",
        ViewerBody::Html { .. } => "html",
    };
    let notes: Vec<&str> = viewer.notes.iter().map(|note| note.key().as_str()).collect();
    format!("{event} name={} mode={} body={body} notes=[{}]", viewer.name, kebab(&viewer.mode), notes.join(", "))
}

/// `zones-changed [<name>[:<notice's key>], ..]`; a sandbox's startup disk has its path for a name, written
/// `SANDBOX_PATH`.
fn zones_line(zones: &[ZoneView], root: &Path) -> String {
    let names: Vec<String> = zones
        .iter()
        .map(|zone| {
            let notice = zone.notice.as_ref().map_or(String::new(), |notice| format!(":{}", notice.key().as_str()));
            format!("{}{notice}", zone.name.replace(&*root.to_string_lossy(), SANDBOX_PATH))
        })
        .collect();
    format!("zones-changed [{}]", names.join(", "))
}

/// A shown question: `question-asked id kind title fields=[<id>:<kind> ..] answers=[<key>[*] ..]`, the default marked;
/// a Cancel drawn as no button is `cancel(close-only)`.
fn question_line(question: &QuestionView, root: &Path) -> String {
    let kind = match question.body {
        QuestionBody::Delete { .. } => "delete",
        QuestionBody::Transfer { .. } => "transfer",
        QuestionBody::Error { .. } => "error",
        QuestionBody::Conflict { .. } => "conflict",
        QuestionBody::Protected { .. } => "protected",
        QuestionBody::Program { .. } => "program",
        QuestionBody::Form => "form",
        QuestionBody::Notes { .. } => "notes",
        QuestionBody::Address { .. } => "address",
    };
    let body = program_line(&question.body, root);
    let fields: Vec<String> = question
        .fields
        .iter()
        .map(|field| {
            let kind = match field.kind {
                FieldViewKind::Text { .. } => "text",
                FieldViewKind::Choice { .. } => "choice",
                FieldViewKind::Secret => "secret",
                FieldViewKind::Check { .. } => "check",
            };
            format!("{}:{kind}", field.id.as_str())
        })
        .collect();
    let answers: Vec<String> = question
        .answers
        .iter()
        .map(|answer| {
            let mark = if answer.key == question.default { "*" } else { "" };
            let close_only = answer.key == AnswerKey::Cancel && question.cancel == CancelShown::CloseOnly;
            let shown = if close_only { "(close-only)" } else { "" };
            format!("{}{mark}{shown}", answer_word(answer.key))
        })
        .collect();
    format!(
        "question-asked id={} kind={kind} title={}{body} fields=[{}] answers=[{}]",
        question.id.get(),
        text_line(&question.title, root),
        fields.join(" "),
        answers.join(" ")
    )
}

/// The program question's body: ` program="<program>" args=<a> | <b> folder="<folder>"`, the sandbox's root written
/// `SANDBOX_PATH` and a line break in an argument `\n`; nothing for any other question.
fn program_line(body: &QuestionBody, root: &Path) -> String {
    let QuestionBody::Program { program, args, folder, .. } = body else { return String::new() };
    let written = |text: &str| text.replace(&*root.to_string_lossy(), SANDBOX_PATH).replace('\n', "\\n");
    let args: Vec<String> = args.iter().map(|arg| written(arg)).collect();
    format!(" program=\"{}\" args={} folder=\"{}\"", written(program), args.join(" | "), written(folder))
}

/// An answer's kebab name, the case file's.
fn answer_word(key: AnswerKey) -> String {
    kebab(&key)
}

/// A unit enum's kebab name, as the wire writes it.
pub(crate) fn kebab(value: &impl Serialize) -> String {
    serde_json::to_value(value).ok().and_then(|word| word.as_str().map(str::to_owned)).unwrap_or_default()
}

/// `operation-progress id phase items=<done>/<total or ?>`: the bytes and the time left are left out, so a golden does
/// not depend on the disk's speed.
fn progress_line(id: u32, progress: &OperationProgress) -> String {
    let total = progress.items_total.map_or("?".to_owned(), |total| total.to_string());
    format!("operation-progress id={id} phase={} items={}/{total}", kebab(&progress.phase), progress.items_done)
}

/// `operation-finished id outcome display summary lines=[<kind>:<text> ..]`, then ` reason=<text>` for a failed or refused one.
fn finished_line(id: u32, outcome: &OperationOutcome, summary: &Text, display: OutcomeDisplay, root: &Path) -> String {
    let (word, report, reason) = match outcome {
        OperationOutcome::Done { report } => ("done", Some(report), None),
        OperationOutcome::Cancelled { report } => ("cancelled", Some(report), None),
        OperationOutcome::Failed { reason, report } => ("failed", Some(report), Some(reason)),
        OperationOutcome::Refused { reason } => ("refused", None, Some(reason)),
    };
    let lines: Vec<String> = report
        .map(|report| report.lines.iter().map(|line| format!("{}:{}", kebab(&line.kind), text_line(&line.text, root))))
        .into_iter()
        .flatten()
        .collect();
    let reason = reason.map_or(String::new(), |reason| format!(" reason={}", text_line(reason, root)));
    format!(
        "operation-finished id={id} outcome={word} display={} summary={} lines=[{}]{reason}",
        kebab(&display),
        text_line(summary, root),
        lines.join(" ")
    )
}

fn view_line(view: &ModuleView, root: &Path) -> String {
    let body = match &view.body {
        ViewBody::Text { text } => format!("text {}", text_line(text, root)),
        ViewBody::List { items } => {
            let lines: Vec<String> = items.iter().map(|item| text_line(&item.text, root)).collect();
            format!("list [{}]", lines.join(" | "))
        }
        ViewBody::Progress(progress) => format!("{progress:?}"),
    };
    format!("title={} body={body}", text_line(&view.title, root))
}

pub(crate) fn text_line(text: &Text, root: &Path) -> String {
    let args: Vec<String> = text
        .args()
        .iter()
        .map(|(name, arg)| {
            let value = match arg {
                TextArg::Count(count) => count.to_string(),
                TextArg::Size(size) => format!("{}B", size.get()),
                TextArg::Date(date) => format!("@{}", date.secs()),
                TextArg::Path(path) => {
                    Path::new(path).strip_prefix(root).unwrap_or(Path::new(path)).display().to_string()
                }
                TextArg::Text(text) => text.clone(),
                TextArg::List(texts) => {
                    format!("[{}]", texts.iter().map(|text| text_line(text, root)).collect::<Vec<_>>().join(", "))
                }
            };
            format!("{name}={value}")
        })
        .collect();
    format!("{}({})", text.key().as_str(), args.join(", "))
}
