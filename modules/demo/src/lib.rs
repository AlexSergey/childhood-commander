//! A made-up module that proves the path from a key to a view; for development only.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod ask;

use commander_core::{
    ActionDescriptor, ActionId, Applies, ByteSize, DescriptorError, ERROR_INTERNAL, Entry, EntryKind, KeyChord,
    ListItem, Locales, Module, ModuleContext, ModuleDescriptor, ModuleError, ModuleId, ModuleView, Outcomes,
    SourceError, Target, Text, TextArg, TextKey, ViewBody, core_text, sort_for_panel,
};

const PEEK: &str = "peek";
const ASK: &str = "ask";
const TEXTS: [&str; 20] = [
    "demo.peek.title",
    "demo.peek.item",
    "demo.peek.item-with-size",
    "demo.peek.empty",
    "demo.peek.not-a-folder",
    "demo.ask.title",
    "demo.ask.confirm",
    "demo.ask.name.label",
    "demo.ask.kind.label",
    "demo.ask.kind.folder",
    "demo.ask.kind.file",
    "demo.ask.password.label",
    "demo.ask.open.label",
    "demo.ask.result.name",
    "demo.ask.result.kind.folder",
    "demo.ask.result.kind.file",
    "demo.ask.result.password.given",
    "demo.ask.result.password.none",
    "demo.ask.result.open.on",
    "demo.ask.result.open.off",
];

/// Peeks into the folder under the cursor and asks a form of four fields.
#[derive(Debug)]
pub struct DemoModule {
    descriptor: ModuleDescriptor,
}

impl DemoModule {
    /// The id `demo`, the actions `demo.peek` (applies to an `Entry`, default key `F2`) and `demo.ask` (applies
    /// `Anywhere`, no key), no settings, its texts.
    pub fn new() -> Result<Self, DescriptorError> {
        // The ids and the chord are literals that are well formed; a refusal would be a name outside the namespace.
        let outside = |id: &str| DescriptorError::OutsideNamespace { id: id.to_owned() };
        let id = ModuleId::new("demo").map_err(|_| outside("demo"))?;
        let peek = ActionDescriptor {
            id: ActionId::new(&id, PEEK).map_err(|_| outside("demo.peek"))?,
            applies: Applies::Entry,
            default_keys: vec![KeyChord::new("F2", &[]).map_err(|_| outside("F2"))?],
            menu: None,
            context: Vec::new(),
        };
        let ask = ActionDescriptor {
            id: ActionId::new(&id, ASK).map_err(|_| outside("demo.ask"))?,
            applies: Applies::Anywhere,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        };
        let locales = Locales::new(include_str!("../locales/en.json"));
        Ok(Self { descriptor: ModuleDescriptor::new(id, vec![peek, ask], Vec::new(), &TEXTS, locales)? })
    }
}

impl Module for DemoModule {
    fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }

    fn run(
        &self,
        action: &ActionId,
        target: &Target,
        cx: &ModuleContext<'_>,
        out: &mut dyn Outcomes,
    ) -> Result<(), ModuleError> {
        match action.name() {
            PEEK => peek(target, cx, out),
            ASK => ask::ask(target, cx, out),
            _ => Err(ModuleError::Failed { reason: core_text(ERROR_INTERNAL) }),
        }
    }
}

fn peek(target: &Target, cx: &ModuleContext<'_>, out: &mut dyn Outcomes) -> Result<(), ModuleError> {
    let Some(cursor) = target.cursor.as_ref() else {
        return Err(ModuleError::Failed { reason: text("demo.peek.not-a-folder")? });
    };
    let title = text("demo.peek.title")?.with("name", TextArg::Text(cursor.name.clone()));
    if cursor.kind != EntryKind::Folder {
        out.show(ModuleView { title, body: ViewBody::Text { text: text("demo.peek.not-a-folder")? } });
        return Ok(());
    }
    let mut entries: Vec<Entry> = Vec::new();
    cx.folders.list(&cursor.location.path, cx.cancel, &mut entries).map_err(|error| match error {
        SourceError::Cancelled => ModuleError::Cancelled,
        other => ModuleError::Source(other),
    })?;
    sort_for_panel(&mut entries);
    let items = if entries.is_empty() {
        vec![ListItem { text: text("demo.peek.empty")? }]
    } else {
        entries.iter().map(item).collect::<Result<_, _>>()?
    };
    out.show(ModuleView { title, body: ViewBody::List { items } });
    Ok(())
}

fn item(entry: &Entry) -> Result<ListItem, ModuleError> {
    let name = TextArg::Text(entry.name.clone());
    let line = match entry.kind {
        EntryKind::File => text("demo.peek.item-with-size")?.with("size", TextArg::Size(ByteSize::new(entry.size))),
        _ => text("demo.peek.item")?,
    };
    Ok(ListItem { text: line.with("name", name) })
}

/// One of the module's own texts; the keys are constants of this module, so a malformed one is an internal failure.
fn text(key: &str) -> Result<Text, ModuleError> {
    TextKey::new(key).map(Text::new).map_err(|_| ModuleError::Failed { reason: core_text(ERROR_INTERNAL) })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::{AnswerKey, FieldAnswer, FieldId, FieldValue, Outcome};
    use commander_testing::{
        FakeFolderSource, HarnessError, ModuleHarness, Node, ScriptedReply, check_module, check_outcome_texts,
    };

    use super::*;

    fn root() -> PathBuf {
        PathBuf::from("/fixture")
    }

    fn module() -> DemoModule {
        DemoModule::new().unwrap()
    }

    fn source(nodes: &[Node<'_>]) -> FakeFolderSource {
        FakeFolderSource::new(&root(), nodes).unwrap()
    }

    fn key(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    fn shown(outcomes: &[Outcome]) -> &ModuleView {
        let [Outcome::Show(view)] = outcomes else { unreachable!("the peek shows exactly one view: {outcomes:?}") };
        view
    }

    fn items(view: &ModuleView) -> &[ListItem] {
        let ViewBody::List { items } = &view.body else { unreachable!("the peek shows a list: {view:?}") };
        items
    }

    fn name(name: &str) -> TextArg {
        TextArg::Text(name.to_owned())
    }

    mod negative {
        use super::*;

        #[test]
        fn a_file_under_the_cursor_shows_not_a_folder() {
            let module = module();
            let harness = ModuleHarness::new(&module, source(&[Node::File("a.txt", 3)]), &root());
            let run = harness.cursor("a.txt").run("peek").unwrap();
            assert!(run.result.is_ok());
            let view = shown(&run.outcomes);
            assert_eq!(view.title, key("demo.peek.title").with("name", name("a.txt")));
            assert_eq!(view.body, ViewBody::Text { text: key("demo.peek.not-a-folder") });
        }

        #[test]
        fn a_link_under_the_cursor_is_not_followed() {
            let module = module();
            let links = source(&[Node::Folder("real"), Node::File("real/x.txt", 1)]).with_links(&["shortcut"]);
            let run = ModuleHarness::new(&module, links, &root()).cursor("shortcut").run("peek").unwrap();
            let view = shown(&run.outcomes);
            assert_eq!(view.title, key("demo.peek.title").with("name", name("shortcut")));
            assert_eq!(view.body, ViewBody::Text { text: key("demo.peek.not-a-folder") });
        }

        #[test]
        fn an_unreadable_folder_passes_the_source_failure_through() {
            let module = module();
            let nodes = [Node::Folder("docs"), Node::File("docs/a.txt", 1)];
            let run = ModuleHarness::new(&module, source(&nodes), &root())
                .cursor("docs")
                .listing_fails(SourceError::Gone)
                .run("peek")
                .unwrap();
            assert!(matches!(run.result, Err(ModuleError::Source(SourceError::Gone))), "{:?}", run.result);
            assert_eq!(run.outcomes, []);
        }

        #[test]
        fn a_cancelled_peek_ends_cancelled() {
            let module = module();
            let nodes = [Node::Folder("docs"), Node::File("docs/a.txt", 1)];
            let run =
                ModuleHarness::new(&module, source(&nodes), &root()).cursor("docs").cancelled().run("peek").unwrap();
            assert!(matches!(run.result, Err(ModuleError::Cancelled)), "{:?}", run.result);
            assert_eq!(run.outcomes, []);
        }

        #[test]
        fn no_entry_under_the_cursor_fails_with_its_own_text() {
            let module = module();
            let harness = ModuleHarness::new(&module, source(&[Node::File("a.txt", 1)]), &root());
            // The engine never starts an action on an entry without a cursor; the module still fails cleanly.
            assert!(matches!(harness.run("peek"), Err(HarnessError::NotApplicable { .. })));
            let run = harness.run_unchecked("peek").unwrap();
            let Err(ModuleError::Failed { reason }) = &run.result else { unreachable!("expected a failure: {run:?}") };
            assert_eq!(*reason, key("demo.peek.not-a-folder"));
            assert_eq!(run.outcomes, []);
        }

        #[test]
        fn peek_requests_no_operation() {
            let module = module();
            let nodes = [Node::Folder("docs"), Node::File("docs/a.txt", 1), Node::File("b.txt", 2)];
            for cursor in ["docs", "b.txt"] {
                let run = ModuleHarness::new(&module, source(&nodes), &root()).cursor(cursor).run("peek").unwrap();
                assert!(
                    run.outcomes.iter().all(|outcome| matches!(outcome, Outcome::Show(_))),
                    "only views are shown: {:?}",
                    run.outcomes
                );
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_module_keeps_its_contract() {
            assert_eq!(check_module(&module()), []);
        }

        fn declared(module: &DemoModule, id: &str) -> ActionDescriptor {
            let found = module.descriptor().actions().iter().find(|action| String::from(action.id.clone()) == id);
            found.cloned().unwrap_or_else(|| unreachable!("`{id}` is declared"))
        }

        #[test]
        fn the_peek_is_declared_on_f2_for_an_entry() {
            let module = module();
            let action = declared(&module, "demo.peek");
            assert_eq!(action.applies, Applies::Entry);
            assert_eq!(action.default_keys, [KeyChord::new("F2", &[]).unwrap()]);
            assert_eq!(module.descriptor().settings(), []);
        }

        #[test]
        fn the_ask_is_declared_anywhere_without_a_key() {
            let module = module();
            assert_eq!(module.descriptor().actions().len(), 2);
            let action = declared(&module, "demo.ask");
            assert_eq!(action.applies, Applies::Anywhere);
            assert_eq!(action.default_keys, []);
        }

        #[test]
        fn peeks_into_the_folder_under_the_cursor() {
            let module = module();
            let nodes = [
                Node::Folder("docs"),
                Node::File("docs/b.txt", 20),
                Node::File("docs/a.txt", 10),
                Node::Folder("docs/sub"),
            ];
            let run = ModuleHarness::new(&module, source(&nodes), &root()).cursor("docs").run("peek").unwrap();
            let view = shown(&run.outcomes);
            assert_eq!(view.title, key("demo.peek.title").with("name", name("docs")));
            assert_eq!(
                items(view),
                [
                    ListItem { text: key("demo.peek.item").with("name", name("sub")) },
                    ListItem {
                        text: key("demo.peek.item-with-size")
                            .with("name", name("a.txt"))
                            .with("size", TextArg::Size(ByteSize::new(10)))
                    },
                    ListItem {
                        text: key("demo.peek.item-with-size")
                            .with("name", name("b.txt"))
                            .with("size", TextArg::Size(ByteSize::new(20)))
                    },
                ]
            );
        }

        #[test]
        fn a_link_inside_the_folder_is_shown_without_a_size() {
            let module = module();
            let nodes = [Node::Folder("docs")];
            let links = source(&nodes).with_links(&["docs/alias"]);
            let run = ModuleHarness::new(&module, links, &root()).cursor("docs").run("peek").unwrap();
            assert_eq!(
                items(shown(&run.outcomes)),
                [ListItem { text: key("demo.peek.item").with("name", name("alias")) }]
            );
        }

        #[test]
        fn an_empty_folder_shows_empty() {
            let module = module();
            let run = ModuleHarness::new(&module, source(&[Node::Folder("void")]), &root())
                .cursor("void")
                .run("peek")
                .unwrap();
            assert_eq!(items(shown(&run.outcomes)), [ListItem { text: key("demo.peek.empty") }]);
        }

        #[test]
        fn every_shown_text_is_its_own() {
            let module = module();
            let nodes = [Node::Folder("docs"), Node::File("docs/a.txt", 1), Node::File("b.txt", 2)];
            for cursor in ["docs", "b.txt"] {
                let run = ModuleHarness::new(&module, source(&nodes), &root()).cursor(cursor).run("peek").unwrap();
                assert_eq!(check_outcome_texts(&module, &run), []);
            }
            let values = [("name", FieldValue::Text("new".to_owned())), ("open", FieldValue::Check(true))]
                .map(|(field, value)| FieldAnswer { field: FieldId::new(field).unwrap(), value })
                .to_vec();
            let reply = ScriptedReply::Answer { answer: AnswerKey::Confirm, for_all: false, values };
            let run = ModuleHarness::new(&module, source(&nodes), &root()).answering(vec![reply]).run("ask").unwrap();
            assert_eq!(check_outcome_texts(&module, &run), []);
        }
    }
}
