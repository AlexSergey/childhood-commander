//! The check of a module's texts: one pure function the registry and the module harness both call.

use std::path::{Component, Path};

use crate::dictionary::{Dictionary, DictionaryError};
use crate::ids::ModuleId;
use crate::locale::Locale;
use crate::module::ModuleDescriptor;
use crate::question::{Question, QuestionBody};
use crate::text::Text;
use crate::texts::{TranslationProblem, check_translation};
use crate::view::{ModuleView, Outcome, ViewBody};

/// What may be wrong with a module's texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextProblem {
    /// A dictionary does not parse in the module's namespace.
    Dictionary {
        /// The dictionary's locale.
        locale: Locale,
        /// What is wrong with it.
        error: DictionaryError,
    },
    /// A key the module requires is missing in English.
    MissingText {
        /// The missing key.
        key: String,
    },
    /// A translation does not match English.
    Translation {
        /// The translation's locale.
        locale: Locale,
        /// What is wrong with it.
        problem: TranslationProblem,
    },
    /// A translation is for a locale the app does not ship.
    UnshippedLocale {
        /// The locale.
        locale: Locale,
    },
}

impl ModuleDescriptor {
    /// Checks the module's English dictionary (it parses in the module's namespace and holds every required key) and
    /// every translation (its locale is in `shipped`, it parses in the namespace and passes `check_translation`).
    /// Every problem, in a stable order: English first, then the translations as declared; empty when the texts are
    /// complete.
    pub fn check_texts(&self, shipped: &[Locale]) -> Vec<TextProblem> {
        let namespace = self.id().as_str();
        let mut problems = Vec::new();
        let english = match Dictionary::parse(namespace, self.locales().english()) {
            Ok(english) => Some(english),
            Err(error) => {
                problems.push(TextProblem::Dictionary { locale: Locale::english(), error });
                None
            }
        };
        if let Some(english) = &english {
            let missing = self.required_keys().into_iter().filter(|key| !english.has(key));
            problems.extend(missing.map(|key| TextProblem::MissingText { key: key.as_str().to_owned() }));
        }
        for (locale, json) in self.locales().translations() {
            if !shipped.contains(locale) {
                problems.push(TextProblem::UnshippedLocale { locale: locale.clone() });
            }
            match Dictionary::parse(namespace, json) {
                Err(error) => problems.push(TextProblem::Dictionary { locale: locale.clone(), error }),
                Ok(translation) => {
                    let found = english.iter().flat_map(|english| check_translation(english, &translation));
                    problems.extend(found.map(|problem| TextProblem::Translation { locale: locale.clone(), problem }));
                }
            }
        }
        problems
    }
}

/// Whether `text` belongs to `module`'s namespace: a module speaks only in its own keys, never in the core's or
/// another module's.
pub fn is_own_text(module: &ModuleId, text: &Text) -> bool {
    text.key().namespace() == module.as_str()
}

/// Whether `module` may ask `question`: only a form whose texts are all its own. A module never asks the core's
/// questions (a delete, a conflict, an error) nor speaks in another namespace; the engine refuses anything else.
pub fn module_may_ask(module: &ModuleId, question: &Question) -> bool {
    matches!(question.body(), QuestionBody::Form)
        && question.own_texts().into_iter().all(|text| is_own_text(module, text))
}

/// The texts of `outcome` that are outside `module`'s namespace; empty when the module speaks for itself. Only a
/// shown view carries texts.
pub fn foreign_texts<'a>(module: &ModuleId, outcome: &'a Outcome) -> Vec<&'a Text> {
    match outcome {
        Outcome::Show(view) => view_texts(view).into_iter().filter(|text| !is_own_text(module, text)).collect(),
        Outcome::Request(_) | Outcome::Navigate { .. } => Vec::new(),
    }
}

/// Whether `path` is absolute, free of `..` and inside `root`: where a module may send a panel.
pub fn is_inside(path: &Path, root: &Path) -> bool {
    path.is_absolute() && path.starts_with(root) && !path.components().any(|part| part == Component::ParentDir)
}

/// Every text of a view, nested ones included (the texts of a list argument too).
fn view_texts(view: &ModuleView) -> Vec<&Text> {
    let mut texts = vec![&view.title];
    match &view.body {
        ViewBody::Text { text } => texts.push(text),
        ViewBody::List { items } => texts.extend(items.iter().map(|item| &item.text)),
        ViewBody::Progress(progress) => texts.push(&progress.label),
    }
    texts.into_iter().flat_map(Text::with_nested).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form::{Field, FieldId, FieldKind, Selection, TextRule, form_question};
    use crate::ids::ActionId;
    use crate::module::{ActionDescriptor, Applies, Locales};
    use crate::operation::DeleteMode;
    use crate::question::delete_question;
    use crate::text::{TextArg, TextKey};
    use crate::view::ListItem;

    fn ru() -> Locale {
        Locale::parse("ru").unwrap()
    }

    fn shipped() -> Vec<Locale> {
        vec![Locale::english(), ru()]
    }

    fn peek() -> Vec<ActionDescriptor> {
        let id = ActionId::parse("demo.peek").unwrap();
        vec![ActionDescriptor {
            id,
            applies: Applies::Entry,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        }]
    }

    fn demo(actions: Vec<ActionDescriptor>, locales: Locales) -> ModuleDescriptor {
        ModuleDescriptor::new(ModuleId::new("demo").unwrap(), actions, vec![], &[], locales).unwrap()
    }

    const COMPLETE: &str = r#"{"demo.action.peek.name": "Peek", "demo.action.peek.description": "Look at {name}"}"#;

    fn shown(key: &str) -> Outcome {
        let text = Text::new(TextKey::new(key).unwrap());
        Outcome::Show(ModuleView { title: text.clone(), body: ViewBody::List { items: vec![ListItem { text }] } })
    }

    fn text(key: &str) -> Text {
        Text::new(TextKey::new(key).unwrap())
    }

    /// A form titled `title` with one text field labelled `label`.
    fn form(title: &str, label: &str) -> Question {
        let kind = FieldKind::Text {
            value: String::new(),
            placeholder: None,
            select: Selection::End,
            rule: TextRule::Required,
            suggestions: Vec::new(),
        };
        let field = Field { id: FieldId::new("name").unwrap(), label: text(label), hint: None, kind };
        form_question(text(title), None, vec![field], text("demo.form.confirm")).unwrap()
    }

    mod negative {
        use super::*;

        #[test]
        fn a_module_may_not_ask_the_cores_question_or_a_form_in_other_texts() {
            let module = ModuleId::new("demo").unwrap();
            let names = vec!["a.txt".to_owned()];
            for mode in [DeleteMode::Trash, DeleteMode::Permanent] {
                assert!(!module_may_ask(&module, &delete_question(mode, 1, None, names.clone())), "{mode:?}");
            }
            for (title, label) in [("other.form.title", "demo.form.label"), ("demo.form.title", "core.error.internal")]
            {
                assert!(!module_may_ask(&module, &form(title, label)), "{title} {label}");
            }
        }

        #[test]
        fn a_shown_text_of_another_module_or_of_the_core_is_foreign() {
            let module = ModuleId::new("demo").unwrap();
            for key in ["other.view.title", "core.error.internal"] {
                let outcome = shown(key);
                assert_eq!(foreign_texts(&module, &outcome).len(), 2, "{key}");
            }
        }

        #[test]
        fn a_core_text_in_a_list_argument_is_foreign() {
            let module = ModuleId::new("demo").unwrap();
            let title = text("demo.view.title").with("lost", TextArg::List(vec![text("core.metadata.tags")]));
            let outcome = Outcome::Show(ModuleView { title, body: ViewBody::Text { text: text("demo.view.body") } });

            let foreign = foreign_texts(&module, &outcome);

            assert_eq!(foreign, vec![&text("core.metadata.tags")]);
        }

        #[test]
        fn a_path_outside_the_root_or_with_parent_steps_is_not_inside() {
            let root = Path::new("/zone");
            assert!(!is_inside(Path::new("/other/a"), root));
            assert!(!is_inside(Path::new("/zone/../etc"), root));
            assert!(!is_inside(Path::new("zone/a"), root));
        }

        #[test]
        fn check_texts_reports_a_dictionary_outside_the_namespace() {
            let descriptor = demo(vec![], Locales::new(r#"{"other.view.title": "x"}"#));
            let error = DictionaryError::OutsideNamespace { key: "other.view.title".to_owned() };
            assert_eq!(
                descriptor.check_texts(&shipped()),
                [TextProblem::Dictionary { locale: Locale::english(), error }]
            );
        }

        #[test]
        fn check_texts_reports_a_missing_action_name() {
            let english = r#"{"demo.action.peek.description": "Look"}"#;
            let problems = demo(peek(), Locales::new(english)).check_texts(&shipped());
            assert_eq!(problems, [TextProblem::MissingText { key: "demo.action.peek.name".to_owned() }]);
        }

        #[test]
        fn check_texts_reports_a_translation_with_an_unknown_key() {
            let translation = r#"{"demo.action.peek.name": "Смотр", "demo.action.gone.name": "x"}"#;
            let problems = demo(peek(), Locales::new(COMPLETE).with(ru(), translation)).check_texts(&shipped());
            let problem = TranslationProblem::UnknownKey { key: "demo.action.gone.name".to_owned() };
            assert_eq!(problems, [TextProblem::Translation { locale: ru(), problem }]);
        }

        #[test]
        fn check_texts_reports_a_translation_that_changes_placeholders() {
            let translation = r#"{"demo.action.peek.description": "Смотреть"}"#;
            let problems = demo(peek(), Locales::new(COMPLETE).with(ru(), translation)).check_texts(&shipped());
            let problem = TranslationProblem::Placeholders { key: "demo.action.peek.description".to_owned() };
            assert_eq!(problems, [TextProblem::Translation { locale: ru(), problem }]);
        }

        #[test]
        fn check_texts_reports_an_unshipped_locale() {
            let problems = demo(peek(), Locales::new(COMPLETE).with(ru(), "{}")).check_texts(&[Locale::english()]);
            assert_eq!(problems, [TextProblem::UnshippedLocale { locale: ru() }]);
        }

        #[test]
        fn check_texts_reports_a_translation_that_does_not_parse() {
            let problems = demo(peek(), Locales::new(COMPLETE).with(ru(), "[]")).check_texts(&shipped());
            assert!(matches!(problems.as_slice(), [TextProblem::Dictionary { locale, .. }] if *locale == ru()));
        }

        #[test]
        fn check_texts_lists_english_problems_before_translation_problems() {
            let locales = Locales::new("{}").with(ru(), r#"{"demo.action.peek.name": "x"}"#);
            let problems = demo(peek(), locales).check_texts(&[Locale::english()]);
            assert_eq!(problems.len(), 4);
            assert!(matches!(&problems[0], TextProblem::MissingText { key } if key == "demo.action.peek.name"));
            assert!(matches!(&problems[1], TextProblem::MissingText { .. }));
            assert!(matches!(&problems[2], TextProblem::UnshippedLocale { .. }));
            assert!(matches!(&problems[3], TextProblem::Translation { .. }));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn own_texts_are_not_foreign_and_a_path_inside_the_root_is_inside() {
            let module = ModuleId::new("demo").unwrap();
            assert_eq!(foreign_texts(&module, &shown("demo.view.title")), Vec::<&Text>::new());
            assert!(is_inside(Path::new("/zone/a/b"), Path::new("/zone")));
        }

        #[test]
        fn a_module_may_ask_a_form_in_its_own_texts() {
            let module = ModuleId::new("demo").unwrap();
            assert!(module_may_ask(&module, &form("demo.form.title", "demo.form.label")));
        }

        #[test]
        fn complete_texts_have_no_problems() {
            let translation = r#"{"demo.action.peek.description": "Смотреть на {name}"}"#;
            let descriptor = demo(peek(), Locales::new(COMPLETE).with(ru(), translation));
            assert_eq!(descriptor.check_texts(&shipped()), []);
        }
    }
}
