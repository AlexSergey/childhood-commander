//! The action runner: one action at a time, on its own thread, its outcomes turned into events and navigations.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use commander_core::{
    ActionId, CancelToken, CommandError, CoreKey, ERROR_INTERNAL, Event, KeyCommand, Location, MODULE_FAILED,
    ModuleContext, ModuleError, ModuleId, Outcome, PANEL_ZONE_GONE, PanelId, Text, ViewId, core_text, foreign_texts,
    is_inside, is_own_text, shipped_locales,
};

use crate::engine::{Inner, PANELS};
use crate::listing::{Arrival, prepare_listing, spawn_listing};
use crate::operations::{self, Launch, Requester};
use crate::questions::{Asker, EngineQuestions};

/// The name of every action thread.
const THREAD_NAME: &str = "commander-action";

/// How a run ended.
enum Ended {
    Done { module: ModuleId, outcomes: Vec<Outcome> },
    Cancelled,
    Failed(Text),
}

/// Resolves the target from the panel, registers the run and starts the module on a thread; returns once it has
/// started. After shutdown nothing starts.
pub(crate) fn start_action(inner: &Arc<Inner>, action: &ActionId, panel: PanelId) -> Result<(), CommandError> {
    let (_, descriptor) = inner
        .registry
        .action(action)
        .ok_or_else(|| CommandError::UnknownAction { action: String::from(action.clone()) })?;
    let mut state = inner.state.lock()?;
    if state.shut_down {
        return Ok(());
    }
    let other = state.panels.get(panel.other()).location().clone();
    let target = state.panels.get(panel).target(panel, &other);
    if !target.applies(descriptor.applies) {
        return Err(CommandError::NotApplicable { action: action.clone() });
    }
    if state.action.is_some() {
        return Err(CommandError::ActionRunning);
    }
    let zone = target.folder.zone;
    let key = state.zones.info(zone).ok_or(CommandError::UnknownZone { zone })?.key.clone();
    if let Some(error) = state.zones.closed(zone) {
        return Err(CommandError::Source(error));
    }
    let settings = state.settings.module(action.module());
    let started: BTreeMap<PanelId, Location> =
        PANELS.map(|shown| (shown, state.panels.get(shown).location().clone())).into();
    let locale = state.settings.locale(&shipped_locales());
    let cancel = CancelToken::new();
    state.action = Some(cancel.clone());
    state.remember_run(KeyCommand::RunAction { action: action.clone() });
    drop(state);

    // The source is asked for outside the lock, as the listings do.
    let Some(source) = inner.ports.zones.source(&key) else {
        end_run(inner);
        return Err(CommandError::UnknownZone { zone });
    };
    let worker = Arc::clone(inner);
    let id = action.clone();
    let spawned = inner.workers.spawn(THREAD_NAME, move || {
        let Some((module, _)) = worker.registry.action(&id) else {
            // The registry never changes after start, so this cannot happen; the run still ends.
            end_run(&worker);
            return;
        };
        let questions = EngineQuestions::new(Arc::downgrade(&worker), Asker::Action(id.clone()), cancel.clone());
        // A module that panics, even in `descriptor`, fails alone: the run ends as failed and the engine goes on.
        let ran = catch_unwind(AssertUnwindSafe(|| {
            let descriptor = module.descriptor();
            let mut outcomes = Vec::new();
            let cx = ModuleContext::new(&*worker.ports.clock, &*source, &settings, &cancel, &questions, &locale);
            let ran = module.run(&id, &target, &cx, &mut outcomes);
            (descriptor.id().clone(), ran.map(|()| outcomes))
        }));
        let ended = match ran {
            Ok((module, Ok(outcomes))) if outcomes.iter().all(|outcome| foreign_texts(&module, outcome).is_empty()) => {
                Ended::Done { module, outcomes }
            }
            Ok((module, Err(ModuleError::Failed { reason }))) if is_own_text(&module, &reason) => Ended::Failed(reason),
            Ok((_, Err(ModuleError::Source(error)))) => Ended::Failed(Text::new(error.text())),
            Ok((_, Err(ModuleError::Cancelled))) => Ended::Cancelled,
            // A panic, or a text outside the module's own namespace.
            Ok(_) | Err(_) => Ended::Failed(core_text(MODULE_FAILED)),
        };
        finish(&worker, &id, panel, started, ended);
    });
    spawned.map_err(|_| {
        end_run(inner);
        CommandError::Internal
    })
}

/// Frees the action slot of a run that did not start.
fn end_run(inner: &Inner) {
    inner.state.lock_lenient().action = None;
}

/// Frees the action slot and turns the run's end into events and navigations, unless the engine is shut down.
fn finish(
    inner: &Arc<Inner>,
    action: &ActionId,
    panel: PanelId,
    mut started: BTreeMap<PanelId, Location>,
    ended: Ended,
) {
    let mut guard = inner.state.lock_lenient();
    let state = &mut *guard;
    state.action = None;
    if state.shut_down {
        return;
    }
    let failed = |key: CoreKey| Event::ActionFailed { action: action.clone(), reason: core_text(key) };
    let mut listings = Vec::new();
    let mut launches: Vec<Launch> = Vec::new();
    match ended {
        Ended::Cancelled => {}
        Ended::Failed(reason) => state.queue(Event::ActionFailed { action: action.clone(), reason }),
        Ended::Done { module, outcomes } => {
            for outcome in outcomes {
                match outcome {
                    Outcome::Show(content) => match state.view_ids.next() {
                        Ok(number) => {
                            let view = ViewId::new(number);
                            state.views.insert(view);
                            state.queue(Event::ModuleShows { view, module: module.clone(), content });
                        }
                        Err(_) => state.queue(failed(ERROR_INTERNAL)),
                    },
                    Outcome::Navigate { panel, to } => {
                        // The user moved the panel since the action started: their move wins.
                        if started.get(&panel) != Some(state.panels.get(panel).location()) {
                            continue;
                        }
                        let Some(info) = state.zones.info(to.zone) else {
                            state.queue(failed(PANEL_ZONE_GONE));
                            continue;
                        };
                        if !is_inside(&to.path, &info.root) {
                            state.queue(failed(MODULE_FAILED));
                            continue;
                        }
                        match prepare_listing(state, panel, &to, Arrival::Opened) {
                            Ok((key, cancel)) => {
                                started.insert(panel, to.clone());
                                listings.push((panel, to.path, key, cancel));
                            }
                            Err(_) => state.queue(failed(PANEL_ZONE_GONE)),
                        }
                    }
                    Outcome::Request(operation) => {
                        launches.extend(operations::request(
                            state,
                            &Requester::Action(action.clone()),
                            panel,
                            operation,
                        ));
                    }
                }
            }
        }
    }
    drop(guard);
    inner.send_events();
    for (panel, path, key, cancel) in listings {
        // A listing that cannot start shows its panel failed.
        let _ = spawn_listing(inner, panel, path, &key, &cancel);
    }
    for accepted in launches {
        operations::launch(inner, accepted);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    use commander_core::{
        Applies, CommandError, CursorMove, Entry, EntryKind, Event, ListItem, ListingState, Locales, Location,
        ModuleDescriptor, ModuleId, ModuleView, PanelId, ProgressView, SelectRequest, SettingDescriptor, SettingKey,
        SettingKind, SettingValue, TextKey, ViewBody, ViewId, ZoneId, ZoneInfo, ZoneKey, ZoneKind, ZoneState,
    };
    use commander_testing::{FakeFolderSource, Node};

    use super::*;
    use crate::testing::{Setup, TestModule, applying, descriptor, engine_on, next_event};

    const GUARD: Duration = Duration::from_secs(10);

    const TREE: &[Node<'_>] =
        &[Node::Folder("home/docs"), Node::File("home/docs/inner.txt", 3), Node::File("home/a.txt", 5)];

    fn action(id: &str) -> ActionId {
        ActionId::parse(id).unwrap()
    }

    fn peek_module(run: TestModule) -> Vec<Box<dyn commander_core::Module>> {
        vec![Box::new(run)]
    }

    fn peek() -> ModuleDescriptor {
        descriptor("demo", &[("demo.peek", None)])
    }

    fn view(title: &str) -> ModuleView {
        let text = Text::new(TextKey::new("demo.view.body").unwrap());
        ModuleView { title: Text::new(TextKey::new(title).unwrap()), body: ViewBody::Text { text } }
    }

    fn is_ready(event: &Event) -> bool {
        matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready)
    }

    /// An engine with `modules` whose panels are both listed.
    fn ready_engine(tree: &[Node<'_>], modules: Vec<Box<dyn commander_core::Module>>) -> Setup {
        let setup = engine_on(tree, modules);
        // The panels' listings end in either order: count them instead of waiting for one panel first.
        for _ in 0..2 {
            next_event(&setup.events, is_ready);
        }
        setup
    }

    fn next_shown(events: &Receiver<Event>) -> (ViewId, ModuleId, ModuleView) {
        let Event::ModuleShows { view, module, content } =
            next_event(events, |event| matches!(event, Event::ModuleShows { .. }))
        else {
            unreachable!("only shown views are awaited")
        };
        (view, module, content)
    }

    fn next_failure(events: &Receiver<Event>) -> (ActionId, Text) {
        let Event::ActionFailed { action, reason } =
            next_event(events, |event| matches!(event, Event::ActionFailed { .. }))
        else {
            unreachable!("only failures are awaited")
        };
        (action, reason)
    }

    fn startup_location(setup: &Setup) -> Location {
        let left = setup.engine.snapshot().unwrap().left;
        Location { zone: left.zone, path: crate::testing::home() }
    }

    mod negative {
        use super::*;

        #[test]
        fn an_unknown_action_is_refused() {
            let setup = ready_engine(TREE, peek_module(TestModule::new(peek())));
            assert_eq!(
                setup.engine.run_action(&action("demo.nope"), PanelId::Left),
                Err(CommandError::UnknownAction { action: "demo.nope".to_owned() })
            );
        }

        #[test]
        fn an_entry_action_without_a_cursor_is_not_applicable() {
            let module = TestModule::new(applying(&peek(), Applies::Entry));
            let setup = ready_engine(&[Node::Folder("home")], peek_module(module));
            assert_eq!(
                setup.engine.run_action(&action("demo.peek"), PanelId::Left),
                Err(CommandError::NotApplicable { action: action("demo.peek") })
            );
        }

        #[test]
        fn a_second_action_while_one_runs_is_refused() {
            let (module, gate) = TestModule::held(peek());
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            assert_eq!(setup.engine.run_action(&action("demo.peek"), PanelId::Right), Err(CommandError::ActionRunning));
            gate.open();
        }

        #[test]
        fn a_failing_module_reports_its_reason() {
            let reason = Text::new(TextKey::new("demo.view.body").unwrap());
            let failing = reason.clone();
            let module =
                TestModule::with_run(peek(), move |_, _, _, _| Err(ModuleError::Failed { reason: failing.clone() }));
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            assert_eq!(next_failure(&setup.events), (action("demo.peek"), reason));
        }

        #[test]
        fn a_source_failure_is_worded_by_the_core() {
            let module =
                TestModule::with_run(peek(), |_, _, _, _| Err(ModuleError::Source(commander_core::SourceError::Gone)));
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            assert_eq!(
                next_failure(&setup.events),
                (action("demo.peek"), Text::new(commander_core::SourceError::Gone.text()))
            );
        }

        #[test]
        fn a_panicking_module_fails_alone_and_the_engine_goes_on() {
            let boom = TestModule::panicking(descriptor("boom", &[("boom.go", None)]));
            let calm = TestModule::scripted(peek(), vec![Outcome::Show(view("demo.view.title"))]);
            let setup = ready_engine(TREE, vec![Box::new(boom), Box::new(calm)]);

            setup.engine.run_action(&action("boom.go"), PanelId::Left).unwrap();
            assert_eq!(next_failure(&setup.events), (action("boom.go"), core_text(MODULE_FAILED)));

            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            assert_eq!(next_shown(&setup.events).1, ModuleId::new("demo").unwrap());
        }

        #[test]
        fn a_navigation_to_a_zone_that_is_gone_is_reported() {
            let to = Location { zone: ZoneId::new(99), path: "/gone".into() };
            let navigate = Outcome::Navigate { panel: PanelId::Left, to };
            let setup = ready_engine(TREE, peek_module(TestModule::scripted(peek(), vec![navigate])));
            let before = setup.engine.snapshot().unwrap().left;
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            assert_eq!(next_failure(&setup.events), (action("demo.peek"), core_text(PANEL_ZONE_GONE)));
            assert_eq!(setup.engine.snapshot().unwrap().left, before);
        }

        #[test]
        fn a_navigation_outside_the_zone_root_or_not_absolute_or_with_parent_steps_is_refused() {
            for path in ["/Users/x", "docs", "/disk/home/../../etc", "/dis"] {
                let path = std::path::PathBuf::from(path);
                let module = TestModule::with_run(peek(), move |_, target, _, out| {
                    out.navigate(PanelId::Right, Location { zone: target.folder.zone, path: path.clone() });
                    Ok(())
                });
                let setup = ready_engine(TREE, peek_module(module));
                let before = setup.engine.snapshot().unwrap().right;
                setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
                assert_eq!(next_failure(&setup.events), (action("demo.peek"), core_text(MODULE_FAILED)));
                assert_eq!(setup.engine.snapshot().unwrap().right, before);
            }
        }

        #[test]
        fn a_stale_navigation_does_not_override_the_users_move() {
            let gate = Arc::new(commander_testing::Gate::new());
            let held = Arc::clone(&gate);
            let module = TestModule::with_run(peek(), move |_, target, cx, out| {
                held.wait_or_cancel(cx.cancel);
                out.navigate(PanelId::Right, Location { zone: target.folder.zone, path: "/disk".into() });
                Ok(())
            });
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            let docs =
                setup.engine.snapshot().unwrap().right.rows.entries.iter().find(|e| e.name == "docs").unwrap().id;
            setup.engine.open_entry(PanelId::Right, docs).unwrap();
            next_event(&setup.events, |e| {
                matches!(e, Event::PanelChanged { panel: PanelId::Right, view }
                    if view.listing == ListingState::Ready && view.folder.segments.ends_with(&["docs".to_owned()]))
            });

            gate.open();
            assert!(setup.engine.wait_idle(GUARD));
            assert_eq!(setup.engine.snapshot().unwrap().right.folder.segments, ["home", "docs"]);
            assert!(!setup.events.try_iter().any(|event| matches!(event, Event::ActionFailed { .. })));
        }

        #[test]
        fn a_failure_reason_outside_the_module_namespace_is_replaced() {
            let reason = Text::new(TextKey::new("core.error.internal").unwrap());
            let module =
                TestModule::with_run(peek(), move |_, _, _, _| Err(ModuleError::Failed { reason: reason.clone() }));
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            assert_eq!(next_failure(&setup.events), (action("demo.peek"), core_text(MODULE_FAILED)));
        }

        #[test]
        fn a_view_with_a_text_outside_the_module_namespace_shows_nothing() {
            let own = || Text::new(TextKey::new("demo.view.body").unwrap());
            let foreign = || Text::new(TextKey::new("other.view.body").unwrap());
            let titled = |body| ModuleView { title: own(), body };
            let views = [
                ModuleView { title: foreign(), body: ViewBody::Text { text: own() } },
                titled(ViewBody::List { items: vec![ListItem { text: own() }, ListItem { text: foreign() }] }),
                titled(ViewBody::Progress(ProgressView { label: foreign(), done: 1, total: None })),
            ];
            for bad in views {
                let outcomes = vec![Outcome::Show(view("demo.view.title")), Outcome::Show(bad)];
                let setup = ready_engine(TREE, peek_module(TestModule::scripted(peek(), outcomes)));
                setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
                let mut seen = Vec::new();
                loop {
                    let event = setup.events.recv_timeout(GUARD).unwrap();
                    let failed = matches!(event, Event::ActionFailed { .. });
                    seen.push(event);
                    if failed {
                        break;
                    }
                }
                assert!(!seen.iter().any(|event| matches!(event, Event::ModuleShows { .. })));
                assert!(
                    matches!(seen.last(), Some(Event::ActionFailed { reason, .. }) if *reason == core_text(MODULE_FAILED))
                );
            }
        }

        #[test]
        fn closing_an_unknown_view_is_refused() {
            let setup = ready_engine(TREE, Vec::new());
            assert_eq!(
                setup.engine.close_view(ViewId::new(7)),
                Err(CommandError::UnknownView { view: ViewId::new(7) })
            );
        }

        #[test]
        fn closing_a_view_twice_is_refused() {
            let module = TestModule::scripted(peek(), vec![Outcome::Show(view("demo.view.title"))]);
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            let (shown, _, _) = next_shown(&setup.events);
            setup.engine.close_view(shown).unwrap();
            assert_eq!(setup.engine.close_view(shown), Err(CommandError::UnknownView { view: shown }));
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_shown_view_is_published_with_a_fresh_id() {
            let outcomes = vec![Outcome::Show(view("demo.view.first")), Outcome::Show(view("demo.view.second"))];
            let setup = ready_engine(TREE, peek_module(TestModule::scripted(peek(), outcomes)));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            let first = next_shown(&setup.events);
            let second = next_shown(&setup.events);
            assert_eq!((first.0, first.2), (ViewId::new(1), view("demo.view.first")));
            assert_eq!((second.0, second.2), (ViewId::new(2), view("demo.view.second")));
            assert_eq!(first.1, ModuleId::new("demo").unwrap());
        }

        #[test]
        fn the_module_gets_the_cursor_and_the_selection() {
            let (sent, received) = channel();
            let sent = Mutex::new(sent);
            let module = TestModule::with_run(peek(), move |_, target, _, _| {
                sent.lock().unwrap().send(target.clone()).unwrap();
                Ok(())
            });
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.move_cursor(PanelId::Left, CursorMove::Next).unwrap();
            let left = setup.engine.snapshot().unwrap().left;
            let file = left.rows.entries.iter().find(|entry| entry.name == "a.txt").unwrap().id;
            setup.engine.select(PanelId::Left, SelectRequest::Toggle { entry: file }).unwrap();

            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            let target = received.recv_timeout(GUARD).unwrap();
            assert_eq!(target.panel, PanelId::Left);
            assert_eq!(target.folder, startup_location(&setup));
            let cursor = target.cursor.unwrap();
            assert_eq!(
                (cursor.name.as_str(), cursor.kind, cursor.id),
                ("docs", EntryKind::Folder, left.cursor.unwrap().entry)
            );
            let selected: Vec<_> = target.selected.iter().map(|entry| (entry.id, entry.name.as_str())).collect();
            assert_eq!(selected, [(file, "a.txt")]);
        }

        #[test]
        fn the_module_gets_the_settings_defaults() {
            let key = SettingKey::new("demo.flag").unwrap();
            let flag = SettingDescriptor::new(key, SettingKind::Toggle, SettingValue::Toggle(true)).unwrap();
            let json = r#"{"demo.action.peek.name": "n", "demo.action.peek.description": "d", "demo.flag.label": "l", "demo.flag.description": "f", "demo.module.name": "m", "demo.module.description": "e"}"#;
            let declared = peek().actions().to_vec();
            let descriptor =
                ModuleDescriptor::new(ModuleId::new("demo").unwrap(), declared, vec![flag], &[], Locales::new(json))
                    .unwrap();
            let (sent, received) = channel();
            let sent = Mutex::new(sent);
            let module = TestModule::with_run(descriptor, move |_, _, cx, _| {
                sent.lock().unwrap().send(cx.settings.toggle("demo.flag")).unwrap();
                Ok(())
            });
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            assert_eq!(received.recv_timeout(GUARD).unwrap(), Some(true));
        }

        #[test]
        fn the_module_reads_through_the_panel_zone_source() {
            let (sent, received) = channel::<Vec<String>>();
            let sent = Mutex::new(sent);
            let module = TestModule::with_run(peek(), move |_, target, cx, _| {
                let mut entries: Vec<Entry> = Vec::new();
                cx.folders.list(&target.folder.path, cx.cancel, &mut entries).unwrap();
                sent.lock().unwrap().send(entries.into_iter().map(|entry| entry.name).collect()).unwrap();
                Ok(())
            });
            let setup = ready_engine(TREE, peek_module(module));
            let stick = ZoneInfo {
                key: ZoneKey::new("/Volumes/Stick"),
                kind: ZoneKind::Volume,
                name: "Stick".to_owned(),
                root: "/Volumes/Stick".into(),
                space: None,
                state: ZoneState::Ready,
                parts: None,
                epoch: 0,
                volume: None,
            };
            let source = FakeFolderSource::new(Path::new("/Volumes/Stick"), &[Node::File("photo.jpg", 9)]).unwrap();
            setup.zones.add(stick, Arc::new(source));
            let Event::ZonesChanged { zones } = next_event(&setup.events, |e| matches!(e, Event::ZonesChanged { .. }))
            else {
                unreachable!("only zones are awaited")
            };
            let zone = zones.into_iter().find(|zone| zone.kind == ZoneKind::Volume).unwrap().id;
            setup.engine.open_zone(PanelId::Right, zone).unwrap();
            next_event(&setup.events, |e| {
                matches!(e, Event::PanelChanged { panel: PanelId::Right, view }
                    if view.zone == zone && view.listing == ListingState::Ready)
            });

            setup.engine.run_action(&action("demo.peek"), PanelId::Right).unwrap();
            assert_eq!(received.recv_timeout(GUARD).unwrap(), ["photo.jpg"]);
        }

        #[test]
        fn a_navigation_opens_the_location_in_the_panel() {
            let module = TestModule::with_run(peek(), |_, target, _, out| {
                let to = Location { zone: target.folder.zone, path: target.folder.path.join("docs") };
                out.navigate(PanelId::Right, to);
                Ok(())
            });
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            let shown = next_event(&setup.events, |e| {
                matches!(e, Event::PanelChanged { panel: PanelId::Right, view }
                    if view.listing == ListingState::Ready && view.folder.segments.ends_with(&["docs".to_owned()]))
            });
            let Event::PanelChanged { view, .. } = shown else { unreachable!("only panel changes are awaited") };
            assert_eq!(
                view.rows.entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(),
                ["..", "inner.txt"]
            );
        }

        #[test]
        fn closing_a_view_publishes_view_closed() {
            let module = TestModule::scripted(peek(), vec![Outcome::Show(view("demo.view.title"))]);
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            let (shown, _, _) = next_shown(&setup.events);
            setup.engine.close_view(shown).unwrap();
            let closed = next_event(&setup.events, |event| matches!(event, Event::ViewClosed { .. }));
            assert_eq!(closed, Event::ViewClosed { view: shown });
        }

        #[test]
        fn an_action_can_run_again_after_the_first_ends() {
            let module = TestModule::scripted(peek(), vec![Outcome::Show(view("demo.view.title"))]);
            let setup = ready_engine(TREE, peek_module(module));
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            let first = next_shown(&setup.events).0;
            // The slot is freed before the view is published, so the second run is never refused.
            setup.engine.run_action(&action("demo.peek"), PanelId::Left).unwrap();
            assert_ne!(next_shown(&setup.events).0, first);
        }
    }
}
