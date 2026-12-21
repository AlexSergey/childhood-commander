//! The debug journal through the engine: the user's switch, the Help menu's check that follows it, and a page read.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use commander_core::{
    CommandError, Event, Journal, JournalRead, KeyCommand, MenuBar, MenuItem, OperationKind, PanelId, Trace, TraceAct,
    TraceResult, TraceStep,
};
use commander_engine::{Engine, EngineConfig, Registry};
use commander_testing::{FakeFolderSource, FakeZones, Node, RecordingTrace, startup_disk};

use crate::support::{applications, home, next_event, ports, root};

const TREE: &[Node<'_>] = &[Node::Folder("home")];

const FIRST_PAGE: JournalRead = JournalRead { run: None, from: 0, limit: 200 };

/// An engine over `support::ports` whose journal is `trace`, with its events.
fn engine_with(trace: &Arc<RecordingTrace>) -> (Engine, Receiver<Event>) {
    let source = Arc::new(FakeFolderSource::new(&root(), TREE).unwrap());
    let zones = Arc::new(FakeZones::new().with(startup_disk(&root(), "Disk"), source as _));
    let ports = commander_engine::Ports { journal: Arc::clone(trace) as Arc<dyn Journal>, ..ports(&zones) };
    let engine =
        Engine::new(Registry::new().unwrap(), ports, EngineConfig { home: home(), applications: applications() })
            .unwrap();
    let events = engine.subscribe();
    (engine, events)
}

/// The check of "Write a debug journal of operations" in `menu`.
fn journal_check(menu: &MenuBar) -> Option<bool> {
    menu.menus.iter().flat_map(|menu| &menu.items).find_map(|item| match item {
        MenuItem::Command { command: KeyCommand::ToggleDebugJournal, checked, .. } => *checked,
        _ => None,
    })
}

/// The journal's check in a `MenuChanged`, when `event` is one.
fn journal_check_of(event: &Event) -> Option<bool> {
    let Event::MenuChanged { menu } = event else { return None };
    journal_check(menu)
}

fn shown_check(engine: &Engine) -> Option<bool> {
    journal_check(&engine.snapshot().unwrap().menu)
}

fn step(name: &str) -> TraceStep {
    TraceStep::new(TraceAct::Look("same"), vec![PathBuf::from(name)], TraceResult::Same { same: true })
}

mod negative {
    use super::*;

    #[test]
    fn the_journal_is_off_at_every_start() {
        let trace = Arc::new(RecordingTrace::new(false));
        let (engine, _events) = engine_with(&trace);

        assert_eq!(shown_check(&engine), Some(false));
        assert!(!trace.is_on());
    }

    #[test]
    fn a_journal_that_cannot_be_made_is_refused() {
        let trace = Arc::new(RecordingTrace::new(false).refusing("permission-denied"));
        let (engine, events) = engine_with(&trace);

        let refused = engine.set_debug_journal(true);

        assert_eq!(refused, Err(CommandError::JournalUnreadable { detail: "permission-denied".to_owned() }));
        assert!(!trace.is_on());
        engine.activate_panel(PanelId::Right).unwrap();
        let before = crate::support::events_until(&events, |event| {
            matches!(event, Event::ActivePanelChanged { panel: PanelId::Right })
        });
        assert!(before.iter().all(|event| journal_check_of(event) != Some(true)), "{before:?}");
        assert_eq!(shown_check(&engine), Some(false));
    }

    #[test]
    fn a_run_not_kept_is_refused() {
        let trace = Arc::new(RecordingTrace::new(true));
        let (engine, _events) = engine_with(&trace);
        trace.begin(OperationKind::Copy, 1).unwrap();

        let read = engine.journal(JournalRead { run: Some(7), ..FIRST_PAGE });

        assert_eq!(read, Err(CommandError::JournalUnreadable { detail: "run 7 is not kept".to_owned() }));
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_help_menu_checks_the_journal_while_on() {
        let trace = Arc::new(RecordingTrace::new(false));
        let (engine, events) = engine_with(&trace);

        engine.set_debug_journal(true).unwrap();
        next_event(&events, |event| journal_check_of(event) == Some(true));
        assert!(trace.is_on());
        assert_eq!(shown_check(&engine), Some(true));

        engine.set_debug_journal(false).unwrap();
        next_event(&events, |event| journal_check_of(event) == Some(false));
        assert!(!trace.is_on());
        assert_eq!(shown_check(&engine), Some(false));
    }

    #[test]
    fn the_journal_is_read_through_the_engine() {
        let trace = Arc::new(RecordingTrace::new(false));
        let (engine, _events) = engine_with(&trace);
        engine.set_debug_journal(true).unwrap();
        let run = trace.begin(OperationKind::Copy, 2).unwrap();
        trace.step(run, step("/disk/home/a.txt"));
        trace.step(run, step("/disk/home/b.txt"));

        let page = engine.journal(FIRST_PAGE).unwrap();

        assert_eq!(page, trace.read(FIRST_PAGE).unwrap());
        assert_eq!((page.on, page.runs, page.run, page.lines.len(), page.next), (true, vec![1], Some(1), 2, None));
    }
}
