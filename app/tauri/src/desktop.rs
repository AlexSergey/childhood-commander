//! What is asked of the Mac is asked on the app's main thread, and waited for only so long.

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::thread::{self, ThreadId};
use std::time::Duration;

use commander_core::{BuildMode, Desktop, DesktopError};
use commander_macos::MacDesktop;
use tauri::AppHandle;

/// How long the main thread may take to come to an act.
const DESKTOP_WAIT: Duration = Duration::from_secs(2);

/// What came of an act.
type Done = Result<(), DesktopError>;

/// An act sent to the main thread.
struct Asked {
    /// Of whoever is first: the main thread, which does the act, or who waits for it, which gives it up.
    is_taken: Arc<AtomicBool>,
    told: Receiver<Done>,
}

impl Asked {
    /// What came of it, if it is told within `wait`; one that was dropped is a failure at once.
    fn within(&self, wait: Duration) -> Option<Done> {
        match self.told.recv_timeout(wait) {
            Ok(done) => Some(done),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(DesktopError::Failed)),
        }
    }

    /// Gives it up, or, when it is begun, waits for what comes of it.
    fn given_up(&self) -> Done {
        let is_begun = self.is_taken.swap(true, Ordering::SeqCst);
        let done = if is_begun { self.told.recv().ok() } else { None };
        done.unwrap_or(Err(DesktopError::Failed))
    }
}

/// Something the main thread does.
type Act = Box<dyn FnOnce() + Send>;

/// The app's main thread.
trait MainThread: Send + Sync {
    /// Whether the caller is on it.
    fn is_here(&self) -> bool;
    /// Has it do `act` once it comes to it; one it will never come to is dropped.
    fn run(&self, act: Act);
}

/// Tauri's main thread, by its event loop.
struct EventLoop {
    app: AppHandle,
    thread: ThreadId,
}

impl MainThread for EventLoop {
    fn is_here(&self) -> bool {
        thread::current().id() == self.thread
    }

    fn run(&self, act: Act) {
        // An event loop that has ended drops the act: who waits for it is told by that.
        let _ended = self.app.run_on_main_thread(act);
    }
}

/// Sends each act to the main thread and waits at most `DESKTOP_WAIT` until it is begun. One that was given up by then
/// is never done later; one that is begun is waited for, as what it did is told. A close of the panel is never given
/// up.
pub(crate) struct AppDesktop {
    main: Box<dyn MainThread>,
    desktop: Arc<dyn Desktop>,
    wait: Duration,
}

impl fmt::Debug for AppDesktop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppDesktop").field("wait", &self.wait).finish_non_exhaustive()
    }
}

impl AppDesktop {
    /// The Mac's desktop for `app`; made on its main thread.
    pub(crate) fn new(app: &AppHandle) -> Self {
        let main = EventLoop { app: app.clone(), thread: thread::current().id() };
        Self { main: Box::new(main), desktop: Arc::new(MacDesktop), wait: DESKTOP_WAIT }
    }

    fn done(&self, act: impl FnOnce(&dyn Desktop) -> Done + Send + 'static) -> Done {
        if self.main.is_here() {
            return act(&*self.desktop);
        }
        let asked = self.ask(act);
        asked.within(self.wait).unwrap_or_else(|| asked.given_up())
    }

    /// Sends `act` to the main thread.
    fn ask(&self, act: impl FnOnce(&dyn Desktop) -> Done + Send + 'static) -> Asked {
        let is_taken = Arc::new(AtomicBool::new(false));
        let (tell, told) = sync_channel(1);
        let (desktop, taken) = (Arc::clone(&self.desktop), Arc::clone(&is_taken));
        self.main.run(Box::new(move || {
            if !taken.swap(true, Ordering::SeqCst) {
                // Nobody hears it only when this app is ending.
                let _heard = tell.send(act(&*desktop));
            }
        }));
        Asked { is_taken, told }
    }
}

impl Desktop for AppDesktop {
    fn copy_text(&self, text: &str) -> Result<(), DesktopError> {
        let text = text.to_owned();
        self.done(move |desktop| desktop.copy_text(&text))
    }

    fn open_address(&self, address: &str) -> Result<(), DesktopError> {
        let address = address.to_owned();
        self.done(move |desktop| desktop.open_address(&address))
    }

    /// On the caller's own thread: macOS looks at the file, whose disk may not answer.
    fn default_app(&self, path: &Path) -> Option<String> {
        self.desktop.default_app(path)
    }

    fn show_quick_look(&self, path: &Path) -> Result<(), DesktopError> {
        let path = path.to_owned();
        self.done(move |desktop| desktop.show_quick_look(&path))
    }

    /// Never given up: a main thread that does not come to it in time does it later, before whatever is sent after it.
    fn close_quick_look(&self) {
        if self.main.is_here() {
            return self.desktop.close_quick_look();
        }
        let asked = self.ask(|desktop| {
            desktop.close_quick_look();
            Ok(())
        });
        let _in_time = asked.within(self.wait);
    }
}

/// The desktop of a development build: nothing it opens could stay in a sandbox, so it opens nothing.
struct OpensNothing(Arc<dyn Desktop>);

impl Desktop for OpensNothing {
    fn copy_text(&self, text: &str) -> Result<(), DesktopError> {
        self.0.copy_text(text)
    }

    fn open_address(&self, _: &str) -> Result<(), DesktopError> {
        Err(DesktopError::Refused)
    }

    fn default_app(&self, path: &Path) -> Option<String> {
        self.0.default_app(path)
    }

    /// A panel of this app itself: no other program gets the file.
    fn show_quick_look(&self, path: &Path) -> Result<(), DesktopError> {
        self.0.show_quick_look(path)
    }

    fn close_quick_look(&self) {
        self.0.close_quick_look();
    }
}

/// `desktop` as `build` may use it: a sandbox and a dry run hand no address to another program.
pub(crate) fn desktop_for(build: &BuildMode, desktop: Arc<dyn Desktop>) -> Arc<dyn Desktop> {
    match build {
        BuildMode::Release => desktop,
        BuildMode::DryRun | BuildMode::Sandbox { .. } => Arc::new(OpensNothing(desktop)),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Mutex, PoisonError};

    use commander_testing::FakeDesktop;

    use super::*;

    /// How long a test waits for what is about to come: a guard, never a timing assumption.
    const GUARD: Duration = Duration::from_secs(10);

    /// A main thread that is whoever takes its acts.
    struct Elsewhere(Sender<Act>);

    impl MainThread for Elsewhere {
        fn is_here(&self) -> bool {
            false
        }

        fn run(&self, act: Act) {
            let _taken = self.0.send(act);
        }
    }

    /// The main thread is the caller's own: sent there, an act would be waited for by whoever is to do it.
    struct Here;

    impl MainThread for Here {
        fn is_here(&self) -> bool {
            true
        }

        fn run(&self, _: Act) {
            unreachable!("it would wait for itself");
        }
    }

    /// Begins each act at once on a thread of its own, and comes back once `desktop` holds it.
    struct Begun(Arc<commander_testing::Gate>);

    impl MainThread for Begun {
        fn is_here(&self) -> bool {
            false
        }

        fn run(&self, act: Act) {
            thread::spawn(act);
            assert!(self.0.wait_until_reached());
        }
    }

    /// Keeps the thread each text is copied on, and each address opened.
    #[derive(Default)]
    struct Threads(Mutex<Vec<ThreadId>>);

    impl Desktop for Threads {
        fn copy_text(&self, _: &str) -> Result<(), DesktopError> {
            self.0.lock().unwrap_or_else(PoisonError::into_inner).push(thread::current().id());
            Ok(())
        }

        fn open_address(&self, address: &str) -> Result<(), DesktopError> {
            self.copy_text(address)
        }

        fn default_app(&self, _: &Path) -> Option<String> {
            None
        }

        fn show_quick_look(&self, _: &Path) -> Result<(), DesktopError> {
            self.copy_text("")
        }

        fn close_quick_look(&self) {
            let _kept = self.copy_text("");
        }
    }

    fn over(desktop: &Arc<FakeDesktop>, wait: Duration) -> (AppDesktop, Receiver<Act>) {
        let (acts, taken) = channel();
        (AppDesktop { main: Box::new(Elsewhere(acts)), desktop: Arc::clone(desktop) as _, wait }, taken)
    }

    mod negative {
        use super::*;

        #[test]
        fn an_act_given_up_is_never_done() {
            let desktop = Arc::new(FakeDesktop::new());
            let (app, acts) = over(&desktop, Duration::ZERO);
            assert_eq!(app.copy_text("a"), Err(DesktopError::Failed));

            let act = acts.try_recv().unwrap();
            act();

            assert_eq!(desktop.copied(), [""; 0]);
        }

        #[test]
        fn a_panel_given_up_is_never_opened_and_a_close_is_never_given_up() {
            let desktop = Arc::new(FakeDesktop::new());
            let (app, acts) = over(&desktop, Duration::ZERO);
            assert_eq!(app.show_quick_look(Path::new("/a")), Err(DesktopError::Failed));
            app.close_quick_look();
            assert_eq!(desktop.panel(), [], "the main thread has not come to them");

            for act in acts.try_iter() {
                act();
            }

            assert_eq!(desktop.panel(), [None]);
        }

        #[test]
        fn a_main_thread_that_does_not_answer_is_a_failure() {
            let desktop = Arc::new(FakeDesktop::new());
            let (app, acts) = over(&desktop, Duration::ZERO);

            assert_eq!(app.copy_text("a"), Err(DesktopError::Failed));

            // One that has ended drops the act: nobody waits for it, however long the wait is.
            drop(acts);
            let (app, acts) = over(&desktop, Duration::MAX);
            drop(acts);
            assert_eq!(app.copy_text("a"), Err(DesktopError::Failed));
            assert_eq!(desktop.copied(), [""; 0]);
        }

        #[test]
        fn what_the_desktop_does_not_do_is_a_failure() {
            let app = AppDesktop { main: Box::new(Here), desktop: Arc::new(FakeDesktop::failing()), wait: GUARD };

            assert_eq!(app.copy_text("a"), Err(DesktopError::Failed));
        }

        #[test]
        fn a_development_build_opens_no_address() {
            for build in [BuildMode::DryRun, BuildMode::Sandbox { path: "/s".to_owned() }] {
                let desktop = Arc::new(FakeDesktop::new());

                let opened = desktop_for(&build, Arc::clone(&desktop) as _).open_address("https://ok.example");

                assert_eq!((opened, desktop.opened()), (Err(DesktopError::Refused), Vec::new()));
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_release_build_opens_an_address_and_every_build_copies() {
            let release = Arc::new(FakeDesktop::new());
            let dry_run = Arc::new(FakeDesktop::new());

            let opened = desktop_for(&BuildMode::Release, Arc::clone(&release) as _).open_address("https://ok.example");
            let copied = desktop_for(&BuildMode::DryRun, Arc::clone(&dry_run) as _).copy_text("a");

            assert_eq!((opened, release.opened()), (Ok(()), vec!["https://ok.example".to_owned()]));
            assert_eq!((copied, dry_run.copied()), (Ok(()), vec!["a".to_owned()]));
        }

        #[test]
        fn the_app_of_a_file_is_asked_without_the_main_thread_in_every_build() {
            let desktop = Arc::new(FakeDesktop::new().with_app("Preview"));
            let (app, acts) = over(&desktop, GUARD);

            let named = desktop_for(&BuildMode::DryRun, Arc::new(app)).default_app(Path::new("/a.pdf"));

            assert_eq!((named.as_deref(), acts.try_recv().is_err()), (Some("Preview"), true));
        }

        #[test]
        fn every_build_has_the_quick_look_panel() {
            let sandbox = BuildMode::Sandbox { path: "/s".to_owned() };
            for build in [BuildMode::Release, BuildMode::DryRun, sandbox] {
                let desktop = Arc::new(FakeDesktop::new());
                let given = desktop_for(&build, Arc::clone(&desktop) as _);

                assert_eq!(given.show_quick_look(Path::new("/a")), Ok(()));
                given.close_quick_look();

                assert_eq!(desktop.panel(), [Some(Path::new("/a").to_owned()), None]);
            }
        }

        #[test]
        fn a_close_is_waited_for_so_that_what_follows_finds_no_panel() {
            let desktop = Arc::new(FakeDesktop::new());
            let (app, acts) = over(&desktop, GUARD);
            let worker = thread::spawn(move || app.close_quick_look());

            let act = acts.recv_timeout(GUARD).unwrap();
            assert!(!worker.is_finished());
            act();

            worker.join().unwrap();
            assert_eq!(desktop.panel(), [None]);
        }

        #[test]
        fn an_act_is_done_on_the_main_thread() {
            let threads = Arc::new(Threads::default());
            let (acts, taken) = channel();
            let app = AppDesktop { main: Box::new(Elsewhere(acts)), desktop: Arc::clone(&threads) as _, wait: GUARD };
            let worker = thread::spawn(move || {
                let done =
                    [app.copy_text("a"), app.open_address("https://ok.example"), app.show_quick_look(Path::new("/a"))];
                app.close_quick_look();
                done
            });

            for _ in 0..4 {
                taken.recv_timeout(GUARD).unwrap()();
            }

            assert_eq!(worker.join().unwrap(), [Ok(()); 3]);
            assert_eq!(*threads.0.lock().unwrap(), [thread::current().id(); 4]);
        }

        #[test]
        fn an_act_that_is_begun_is_waited_for() {
            let (desktop, gate) = FakeDesktop::held();
            let desktop = Arc::new(desktop);
            let main = Box::new(Begun(Arc::clone(&gate)));
            let app = AppDesktop { main, desktop: Arc::clone(&desktop) as _, wait: Duration::ZERO };

            // The time to begin is over before the act goes on, so it is the wait after it that is seen.
            let asked = app.ask(|desktop| desktop.copy_text("a"));
            assert_eq!(asked.within(app.wait), None);
            assert_eq!(desktop.copied(), [""; 0]);
            gate.open();

            assert_eq!(asked.given_up(), Ok(()));
            assert_eq!(desktop.copied(), ["a"]);
        }

        #[test]
        fn the_main_thread_does_not_wait_for_itself() {
            let desktop = Arc::new(FakeDesktop::new());
            let app = AppDesktop { main: Box::new(Here), desktop: Arc::clone(&desktop) as _, wait: GUARD };

            assert_eq!(app.copy_text("a"), Ok(()));
            assert_eq!(app.show_quick_look(Path::new("/a")), Ok(()));
            app.close_quick_look();

            assert_eq!(desktop.copied(), ["a"]);
            assert_eq!(desktop.panel(), [Some(Path::new("/a").to_owned()), None]);
        }
    }
}
