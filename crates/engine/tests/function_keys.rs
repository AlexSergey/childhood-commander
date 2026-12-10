//! The function-key preference through the engine's public API: read at the start and on activation, carried by the
//! snapshot, and explained once at `hello` when F1–F12 control the Mac while the keymap binds one of them.

#[cfg(test)]
#[expect(dead_code, reason = "a shared test module; this crate uses part of it")]
mod support;

use std::sync::Arc;

use commander_core::{Event, FunctionKeys, ModuleId, ModuleView, SettingValue, ViewBody};
use commander_testing::{FixedKeyboard, MemorySettingsStore, Node};
use support::{KeyOwner, Setup, assert_no_event_before_the_barrier, engine_with_keyboard, next_event, wait_both_ready};

const TREE: &[Node<'_>] = &[Node::Folder("home")];

fn english() -> Vec<String> {
    vec!["en".to_owned()]
}

/// An engine with `owner` registered, its function keys read from the returned keyboard, both panels ready.
fn started(owner: KeyOwner, keys: FunctionKeys) -> (Setup, Arc<FixedKeyboard>) {
    let keyboard = Arc::new(FixedKeyboard::new(keys));
    let setup = engine_with_keyboard(TREE, vec![Box::new(owner)], MemorySettingsStore::new(), Arc::clone(&keyboard));
    wait_both_ready(&setup);
    (setup, keyboard)
}

fn notice_saved(setup: &Setup) -> bool {
    setup
        .store
        .saved()
        .last()
        .is_some_and(|stored| stored.values.get("keys.notice") == Some(&SettingValue::Toggle(true)))
}

#[cfg(test)]
mod negative {
    use super::*;

    #[test]
    fn standard_keys_show_no_notice() {
        let (setup, _keyboard) = started(KeyOwner::new(), FunctionKeys::Standard);
        setup.engine.hello(&english()).unwrap();
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn media_keys_without_a_function_key_bound_show_no_notice() {
        let (setup, _keyboard) = started(KeyOwner::without_function_keys(), FunctionKeys::Media);
        setup.engine.hello(&english()).unwrap();
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.store.saved(), []);
    }

    #[test]
    fn the_notice_is_shown_once() {
        let (setup, _keyboard) = started(KeyOwner::new(), FunctionKeys::Media);
        setup.engine.hello(&english()).unwrap();
        next_event(&setup.events, |event| matches!(event, Event::ModuleShows { .. }));
        next_event(&setup.events, |event| matches!(event, Event::SettingChanged { .. }));
        assert!(notice_saved(&setup));

        setup.engine.hello(&english()).unwrap();
        assert_no_event_before_the_barrier(&setup);
        assert_eq!(setup.store.saved().len(), 1);
    }

    #[test]
    fn app_activated_with_the_same_preference_sends_nothing() {
        let (setup, _keyboard) = started(KeyOwner::new(), FunctionKeys::Standard);
        setup.engine.app_activated();
        assert_no_event_before_the_barrier(&setup);
    }
}

#[cfg(test)]
mod positive {
    use super::*;

    #[test]
    fn media_keys_show_the_notice_at_hello() {
        let (setup, _keyboard) = started(KeyOwner::new(), FunctionKeys::Media);
        let snapshot = setup.engine.hello(&english()).unwrap();
        assert_eq!(snapshot.function_keys, FunctionKeys::Media);

        let Event::ModuleShows { view, module, content } =
            next_event(&setup.events, |event| matches!(event, Event::ModuleShows { .. }))
        else {
            unreachable!("only a module's view is awaited")
        };
        assert_eq!(module, ModuleId::new("keys").unwrap());
        let ModuleView { title, body: ViewBody::Text { text } } = content else { unreachable!("the notice is a text") };
        assert_eq!(title.key().as_str(), "core.keys.function-keys.title");
        assert_eq!(text.key().as_str(), "core.keys.function-keys.text");
        let Event::SettingChanged { key, value } =
            next_event(&setup.events, |event| matches!(event, Event::SettingChanged { .. }))
        else {
            unreachable!("only a setting's change is awaited")
        };
        assert_eq!((key.as_str(), value), ("keys.notice", SettingValue::Toggle(true)));
        assert!(notice_saved(&setup));
        assert_eq!(setup.engine.close_view(view), Ok(()));
    }

    #[test]
    fn app_activated_sends_the_new_preference() {
        let (setup, keyboard) = started(KeyOwner::new(), FunctionKeys::Standard);
        keyboard.set(FunctionKeys::Media);
        setup.engine.app_activated();
        let changed = next_event(&setup.events, |event| matches!(event, Event::FunctionKeysChanged { .. }));
        assert_eq!(changed, Event::FunctionKeysChanged { function_keys: FunctionKeys::Media });
        assert_eq!(setup.engine.snapshot().unwrap().function_keys, FunctionKeys::Media);
    }

    #[test]
    fn the_snapshot_carries_the_preference() {
        let (standard, _keyboard) = started(KeyOwner::new(), FunctionKeys::Standard);
        assert_eq!(standard.engine.snapshot().unwrap().function_keys, FunctionKeys::Standard);
        let (media, _keyboard) = started(KeyOwner::without_function_keys(), FunctionKeys::Media);
        assert_eq!(media.engine.snapshot().unwrap().function_keys, FunctionKeys::Media);
    }
}
