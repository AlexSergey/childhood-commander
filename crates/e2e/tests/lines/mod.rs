//! The event writer of the end-to-end tests: one line per event, in a stable order of fields, so a golden file shows
//! what the user would have seen. An entry is written by its name, never by its id; a path relative to the fixture root.

use std::collections::BTreeMap;
use std::path::Path;

use commander_core::{EntryId, EntryView, Event, ModuleView, PanelView, Text, TextArg, ViewBody};

/// The names of the entries seen so far, by id.
pub(crate) type Names = BTreeMap<EntryId, String>;

/// Remembers the names of the rows `view` carries.
pub(crate) fn remember(names: &mut Names, view: &PanelView) {
    names.extend(view.rows.entries.iter().map(|entry| (entry.id, entry.name.clone())));
}

fn edge(entry: Option<&EntryView>) -> &str {
    entry.map_or("-", |entry| entry.name.as_str())
}

/// An event as one line: its type, then its fields in a stable order. A `PanelChanged` as
/// `panel folder total rows=<first>..<end> [<first name> .. <last name>] cursor=<name>@<index> listing`.
pub(crate) fn event_line(event: &Event, names: &Names, root: &Path) -> String {
    match event {
        Event::PanelChanged { panel, view } => {
            let first = view.rows.first;
            let end = first as usize + view.rows.entries.len();
            let cursor = view.cursor.as_ref().map_or("none".to_owned(), |at| {
                format!("{}@{}", names.get(&at.entry).map_or("?", String::as_str), at.index)
            });
            format!(
                "panel-changed panel={panel:?} folder=/{} total={} rows={first}..{end} [{} .. {}] cursor={cursor} \
                 selected={} listing={:?} status={}",
                view.folder.segments.join("/"),
                view.total,
                edge(view.rows.entries.first()),
                edge(view.rows.entries.last()),
                view.selected,
                view.listing,
                text_line(&view.status, root),
            )
        }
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
        other => format!("{other:?}"),
    }
}

fn view_line(view: &ModuleView, root: &Path) -> String {
    let body = match &view.body {
        ViewBody::Text { text } => format!("text {}", text_line(text, root)),
        ViewBody::List { items } => {
            let lines: Vec<String> = items.iter().map(|item| text_line(&item.text, root)).collect();
            format!("list [{}]", lines.join(" | "))
        }
        other => format!("{other:?}"),
    };
    format!("title={} body={body}", text_line(&view.title, root))
}

fn text_line(text: &Text, root: &Path) -> String {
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
            };
            format!("{name}={value}")
        })
        .collect();
    format!("{}({})", text.key().as_str(), args.join(", "))
}
