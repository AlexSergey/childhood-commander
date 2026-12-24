//! The command palette: every command the user can run, matched against what they typed.

use std::cmp::Reverse;
use std::sync::Arc;

use commander_core::{
    Availability, COMMAND_USER_NAME, CommandError, Described, Dictionary, KeyBinding, KeyChord, KeyCommand, KeyContext,
    MENU_COMMANDS, MENU_USER_COMMANDS, PaletteEntry, Text, TextArg, UserCommand, core_text, shipped_locales,
};

use crate::engine::{Inner, dictionary_of};
use crate::menus::availability;
use crate::programs::user_commands_of;

/// What the palette reads under the lock.
struct Gathered {
    described: Vec<Described>,
    user: Vec<UserCommand>,
    bindings: Vec<KeyBinding>,
    at: Availability,
    recent: Vec<KeyCommand>,
}

/// A line before it is matched.
struct Candidate {
    command: KeyCommand,
    title: Text,
    applies: commander_core::Applies,
    place: Vec<Text>,
}

/// The lines of `context`'s commands for `query`; reads `State.recent`, never writes it. The user commands are the
/// panels'.
pub(crate) fn find_commands(
    inner: &Arc<Inner>,
    context: KeyContext,
    query: &str,
) -> Result<Vec<PaletteEntry>, CommandError> {
    let state = inner.state.lock()?;
    let gathered = Gathered {
        described: inner.registry.described().into_iter().filter(|command| command.at == context).collect(),
        user: match context {
            KeyContext::Panels => user_commands_of(&inner.registry, &state),
            KeyContext::Viewer => Vec::new(),
        },
        bindings: state.keys.of(context).bindings.clone(),
        at: availability(&state),
        recent: state.recent.clone(),
    };
    let locale = state.settings.locale(&shipped_locales());
    drop(state);
    let dictionary = dictionary_of(inner, &locale)?;
    Ok(lines(&gathered, &dictionary, query))
}

/// The lines whose title `query` matches, best first.
fn lines(gathered: &Gathered, dictionary: &Dictionary, query: &str) -> Vec<PaletteEntry> {
    let recent_place = |command: &KeyCommand| gathered.recent.iter().position(|recent| recent == command);
    let mut found: Vec<(u32, Option<usize>, PaletteEntry)> = candidates(gathered)
        .into_iter()
        .filter_map(|candidate| {
            let ranked = commander_core::rank(query, &dictionary.words(&candidate.title))?;
            let entry = PaletteEntry {
                chord: first_chord(&gathered.bindings, &candidate.command),
                enabled: gathered.at.allows(candidate.applies),
                place: candidate.place,
                marks: ranked.marks,
                title: candidate.title,
                command: candidate.command,
            };
            Some((ranked.score, recent_place(&entry.command), entry))
        })
        .collect();
    // Stable: lines that tie in both keep the menu order the candidates came in.
    found.sort_by_key(|(score, recent, _)| (Reverse(*score), recent.unwrap_or(usize::MAX)));
    found.into_iter().map(|(_, _, entry)| entry).collect()
}

fn first_chord(bindings: &[KeyBinding], command: &KeyCommand) -> Option<KeyChord> {
    bindings.iter().find(|binding| binding.command == *command).map(|binding| binding.chord.clone())
}

/// Menu order: the commands with a menu place by menu, group, order and title key; those without one as the registry
/// lists them; then the user commands in the user's order.
fn candidates(gathered: &Gathered) -> Vec<Candidate> {
    let mut placed: Vec<&Described> = gathered.described.iter().filter(|command| command.menu.is_some()).collect();
    placed.sort_by_key(|command| (command.menu, command.title.key().as_str()));
    let unplaced = gathered.described.iter().filter(|command| command.menu.is_none());
    let described = |command: &Described| Candidate {
        command: command.command.clone(),
        title: command.title.clone(),
        applies: command.applies,
        place: command.menu.map(|place| vec![place.menu.title()]).unwrap_or_default(),
    };
    let user = gathered.user.iter().map(|command| {
        let named = |name: &str| core_text(COMMAND_USER_NAME).with("name", TextArg::Text(name.to_owned()));
        let mut place = vec![core_text(MENU_COMMANDS), core_text(MENU_USER_COMMANDS)];
        place.extend(command.group.as_deref().map(named));
        Candidate {
            command: KeyCommand::RunUserCommand { command: command.id },
            title: named(&command.name),
            applies: command.applies(),
            place,
        }
    });
    placed.into_iter().map(described).chain(unplaced.map(described)).chain(user).collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use commander_core::{
        ActionDescriptor, ActionId, Applies, Arg, FolderArg, ListingState, Locale, Locales, MenuId, MenuPlace,
        ModuleDescriptor, ModuleId, Output, PanelId, Placeholder, SettingValue, StoredSettings, UserCommandId,
        core_dictionary, encode_commands, encode_trusted,
    };
    use commander_testing::{MemorySettingsStore, Node};

    use super::*;
    use crate::Registry;
    use crate::testing::{Setup, TestModule, commands_provider, engine_with_settings, next_event};

    /// `demo.peek` (an entry's action, File menu, F13) and `demo.plain` (anywhere, no menu place).
    fn demo() -> ModuleDescriptor {
        let english = r#"{
            "demo.action.peek.name": "Peek", "demo.action.peek.description": "Look",
            "demo.action.plain.name": "Plain", "demo.action.plain.description": "Nothing"
        }"#;
        let peek = ActionDescriptor {
            id: ActionId::parse("demo.peek").unwrap(),
            applies: Applies::Entry,
            default_keys: vec![KeyChord::new("F13", &[]).unwrap()],
            menu: Some(MenuPlace::new(MenuId::File, 1, 0)),
            context: Vec::new(),
        };
        let plain = ActionDescriptor {
            id: ActionId::parse("demo.plain").unwrap(),
            applies: Applies::Anywhere,
            default_keys: Vec::new(),
            menu: None,
            context: Vec::new(),
        };
        let locales = Locales::new(english);
        ModuleDescriptor::new(ModuleId::new("demo").unwrap(), vec![peek, plain], vec![], &[], locales).unwrap()
    }

    fn user_command(id: u32, name: &str, group: Option<&str>, args: Vec<Arg>) -> UserCommand {
        UserCommand {
            id: UserCommandId::new(id),
            name: name.to_owned(),
            program: PathBuf::from("/disk/home/bin/show.sh"),
            args,
            folder: FolderArg::ActiveFolder,
            output: Output::Hidden,
            group: group.map(str::to_owned),
        }
    }

    /// An engine with `demo`, the commands provider and these user commands (none trusted), both panels listed.
    fn ready_with(commands: &[UserCommand]) -> Setup {
        let trusted: Vec<_> = commands.iter().map(UserCommand::definition).collect();
        let values = [
            ("commands.list".to_owned(), SettingValue::Structured(encode_commands(commands).unwrap())),
            ("commands.trusted".to_owned(), SettingValue::Structured(encode_trusted(&trusted).unwrap())),
        ];
        let store = MemorySettingsStore::with(StoredSettings { values: values.into() });
        let modules: Vec<Box<dyn commander_core::Module>> =
            vec![Box::new(TestModule::new(demo())), Box::new(TestModule::new(commands_provider("commands")))];
        let setup = engine_with_settings(&[Node::Folder("home")], modules, store);
        for _ in 0..2 {
            next_event(
                &setup.events,
                |event| matches!(event, commander_core::Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
            );
        }
        setup
    }

    fn commands_of(entries: &[PaletteEntry]) -> Vec<KeyCommand> {
        entries.iter().map(|entry| entry.command.clone()).collect()
    }

    fn peek() -> KeyCommand {
        KeyCommand::RunAction { action: ActionId::parse("demo.peek").unwrap() }
    }

    fn plain() -> KeyCommand {
        KeyCommand::RunAction { action: ActionId::parse("demo.plain").unwrap() }
    }

    fn entry_of<'a>(entries: &'a [PaletteEntry], command: &KeyCommand) -> &'a PaletteEntry {
        entries.iter().find(|entry| entry.command == *command).unwrap()
    }

    fn position(entries: &[PaletteEntry], command: &KeyCommand) -> usize {
        entries.iter().position(|entry| entry.command == *command).unwrap()
    }

    mod negative {
        use super::*;

        #[test]
        fn an_unmatched_query_lists_nothing() {
            let setup = ready_with(&[]);
            assert_eq!(setup.engine.find_commands("zzzzqqq").unwrap(), Vec::new());
        }

        #[test]
        fn an_entry_action_is_listed_disabled_without_a_cursor() {
            let setup = ready_with(&[]);
            let entries = setup.engine.find_commands("peek").unwrap();
            assert!(!entry_of(&entries, &peek()).enabled);
            let entries = setup.engine.find_commands("plain").unwrap();
            assert!(entry_of(&entries, &plain()).enabled);
        }

        #[test]
        fn a_refused_action_is_not_remembered() {
            let setup = ready_with(&[]);
            let unknown = ActionId::parse("demo.unknown").unwrap();
            assert!(setup.engine.run_action(&unknown, PanelId::Left).is_err());
            assert_eq!(setup.engine.inner().state.lock_lenient().recent, []);
            let all = setup.engine.find_commands("").unwrap();
            assert!(position(&all, &plain()) > position(&all, &peek()));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_empty_query_lists_the_recent_first_then_menu_order() {
            let setup = ready_with(&[]);
            let before = setup.engine.find_commands("").unwrap();
            assert!(position(&before, &plain()) > position(&before, &peek()));
            setup.engine.run_action(&ActionId::parse("demo.plain").unwrap(), PanelId::Left).unwrap();
            assert!(setup.engine.wait_idle(std::time::Duration::from_secs(10)));
            let after = setup.engine.find_commands("").unwrap();
            assert_eq!(after[0].command, plain());
            let rest: Vec<KeyCommand> =
                commands_of(&before).into_iter().filter(|command| *command != plain()).collect();
            assert_eq!(commands_of(&after)[1..], rest[..]);
        }

        #[test]
        fn a_tie_puts_the_recently_run_first() {
            let registry = Registry::new().unwrap();
            let run = |id: u32| KeyCommand::RunUserCommand { command: UserCommandId::new(id) };
            let mut gathered = Gathered {
                described: Vec::new(),
                user: vec![user_command(1, "Zeta a", None, Vec::new()), user_command(2, "Zeta b", None, Vec::new())],
                bindings: Vec::new(),
                at: Availability::default(),
                recent: Vec::new(),
            };
            let dictionary = crate::dictionary::merged(None, None, registry.english()).unwrap();
            assert_eq!(commands_of(&lines(&gathered, &dictionary, "zeta")), vec![run(1), run(2)]);
            gathered.recent = vec![run(2)];
            assert_eq!(commands_of(&lines(&gathered, &dictionary, "zeta")), vec![run(2), run(1)]);
        }

        #[test]
        fn a_line_carries_its_first_chord_and_its_menu_place() {
            let setup = ready_with(&[]);
            let entries = setup.engine.find_commands("peek").unwrap();
            let line = entry_of(&entries, &peek());
            assert_eq!(line.chord, Some(KeyChord::new("F13", &[]).unwrap()));
            assert_eq!(line.place, vec![MenuId::File.title()]);
            assert_eq!(line.marks, vec![(0, 4)]);
        }

        #[test]
        fn a_command_without_a_place_has_an_empty_place() {
            let setup = ready_with(&[]);
            let entries = setup.engine.find_commands("plain").unwrap();
            assert_eq!(entry_of(&entries, &plain()).place, Vec::<Text>::new());
        }

        #[test]
        fn a_user_command_is_listed_by_its_name_under_commands_user_commands_and_its_group() {
            let setup = ready_with(&[
                user_command(1, "Zeta tool", None, Vec::new()),
                user_command(2, "Zeta grouped", Some("Tools"), Vec::new()),
            ]);
            let entries = setup.engine.find_commands("zeta").unwrap();
            let top = entry_of(&entries, &KeyCommand::RunUserCommand { command: UserCommandId::new(1) });
            let named = |name: &str| core_text(COMMAND_USER_NAME).with("name", TextArg::Text(name.to_owned()));
            assert_eq!(top.title, named("Zeta tool"));
            assert_eq!(top.place, vec![core_text(MENU_COMMANDS), core_text(MENU_USER_COMMANDS)]);
            let grouped = entry_of(&entries, &KeyCommand::RunUserCommand { command: UserCommandId::new(2) });
            assert_eq!(grouped.place, vec![core_text(MENU_COMMANDS), core_text(MENU_USER_COMMANDS), named("Tools")]);
            assert_eq!(top.marks, vec![(0, 4)]);
        }

        #[test]
        fn a_user_command_run_comes_first_in_the_empty_query() {
            let cursor = Arg::Placeholder { placeholder: Placeholder::ActiveFolder };
            let setup = ready_with(&[user_command(1, "Show", None, vec![cursor])]);
            let id = UserCommandId::new(1);
            setup.engine.run_user_command(id, PanelId::Left).unwrap();
            assert!(setup.engine.wait_idle(std::time::Duration::from_secs(10)));
            let entries = setup.engine.find_commands("").unwrap();
            assert_eq!(entries[0].command, KeyCommand::RunUserCommand { command: id });
        }

        #[test]
        fn the_title_is_matched_in_the_current_locale() {
            let ru = Locale::parse("ru").unwrap();
            let translation = r#"{"demo.action.peek.name": "Смотреть", "demo.action.plain.name": "Просто"}"#;
            let locales = Locales::new(
                r#"{
                "demo.action.peek.name": "Peek", "demo.action.peek.description": "Look",
                "demo.action.plain.name": "Plain", "demo.action.plain.description": "Nothing"
            }"#,
            )
            .with(ru.clone(), translation);
            let descriptor = {
                let plain = demo();
                ModuleDescriptor::new(plain.id().clone(), plain.actions().to_vec(), vec![], &[], locales).unwrap()
            };
            let mut registry = Registry::with_shipped(vec![Locale::english(), ru.clone()]).unwrap();
            registry.register(Box::new(TestModule::new(descriptor))).unwrap();
            let gathered = Gathered {
                described: registry.described(),
                user: Vec::new(),
                bindings: Vec::new(),
                at: Availability { cursor: true, selection: false },
                recent: Vec::new(),
            };
            let core = core_dictionary(&ru).unwrap();
            let dictionary = crate::dictionary::merged(core, registry.translation(&ru), registry.english()).unwrap();
            assert_eq!(commands_of(&lines(&gathered, &dictionary, "смот")), vec![peek()]);
            assert_eq!(lines(&gathered, &dictionary, "смот")[0].marks, vec![(0, 4)]);
            let english = crate::dictionary::merged(None, None, registry.english()).unwrap();
            assert_eq!(lines(&gathered, &english, "смот"), Vec::new());
        }
    }
}
