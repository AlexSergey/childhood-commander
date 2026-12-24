//! The system's Quick Look panel. It takes what it shows from a controller, which it looks for along the responder
//! chain; ours stands there after the app's main window. All of it is the main thread's, which `MainThreadMarker`
//! proves. Nothing here panics where the system calls it.

use std::cell::{Cell, OnceCell};
use std::mem::ManuallyDrop;
use std::path::Path;
use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSApplication, NSResponder};
use objc2_foundation::{NSInteger, NSURL};
use objc2_quick_look_ui::{QLPreviewItem, QLPreviewPanel, QLPreviewPanelDataSource};

use super::file_url;

define_class!(
    // SAFETY: `NSResponder` asks nothing of a subclass beyond its initialiser, which `Controller::new` calls, and the
    // class has no `Drop` of its own.
    #[unsafe(super(NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<Option<Retained<NSURL>>>]
    #[name = "CommanderQuickLookController"]
    struct Controller;

    /// What the panel asks of whoever may control it (`QLPreviewPanelController`).
    impl Controller {
        #[unsafe(method(acceptsPreviewPanelControl:))]
        fn accepts(&self, _: Option<&QLPreviewPanel>) -> bool {
            true
        }

        #[unsafe(method(beginPreviewPanelControl:))]
        fn begin(&self, panel: Option<&QLPreviewPanel>) {
            if let Some(panel) = panel {
                // SAFETY: the panel does not keep its source alive, and need not: `controller` never frees this object.
                unsafe { panel.setDataSource(Some(ProtocolObject::from_ref(self))) };
            }
        }

        #[unsafe(method(endPreviewPanelControl:))]
        fn end(&self, panel: Option<&QLPreviewPanel>) {
            if let Some(panel) = panel {
                // SAFETY: a panel may be without a source, and this one's was ours until now.
                unsafe { panel.setDataSource(None) };
            }
        }
    }

    // SAFETY: it adds nothing to what `NSResponder` is.
    unsafe impl NSObjectProtocol for Controller {}

    // SAFETY: both methods have the types of the protocol.
    unsafe impl QLPreviewPanelDataSource for Controller {
        #[unsafe(method(numberOfPreviewItemsInPreviewPanel:))]
        fn count(&self, _: Option<&QLPreviewPanel>) -> NSInteger {
            NSInteger::from(self.url().is_some())
        }

        #[unsafe(method_id(previewPanel:previewItemAtIndex:))]
        fn item(&self, _: Option<&QLPreviewPanel>, index: NSInteger) -> Option<Retained<ProtocolObject<dyn QLPreviewItem>>> {
            self.url().filter(|_| index == 0).map(ProtocolObject::from_retained)
        }
    }
);

impl Controller {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Cell::new(None));
        // SAFETY: the designated initialiser of `NSResponder`, of an object just allocated whose ivars are set.
        unsafe { msg_send![super(this), init] }
    }

    /// The file it has the panel show.
    fn url(&self) -> Option<Retained<NSURL>> {
        let url = self.ivars().take();
        self.ivars().set(url.clone());
        url
    }

    /// Whether the panel takes what it shows from this one.
    fn controls(&self, panel: &QLPreviewPanel) -> bool {
        controller_of(panel).is_some_and(|controller| ptr::addr_eq(Retained::as_ptr(&controller), self))
    }
}

thread_local! {
    /// The main thread's one controller, never freed: neither the panel nor the responder chain keeps it alive.
    static CONTROLLER: OnceCell<ManuallyDrop<Retained<Controller>>> = const { OnceCell::new() };
}

fn controller(mtm: MainThreadMarker) -> Retained<Controller> {
    CONTROLLER.with(|made| Retained::clone(made.get_or_init(|| ManuallyDrop::new(Controller::new(mtm)))))
}

/// Opens the panel on `path`, or shows `path` in the open one; whether it takes that from us. Off the main thread, and
/// without a main window, nothing is opened.
pub(crate) fn show(path: &Path) -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let Some(window) = NSApplication::sharedApplication(mtm).mainWindow() else { return false };
    let Some(url) = file_url(path) else { return false };
    // SAFETY: called on the main thread; it makes the panel when there is none.
    let Some(panel) = (unsafe { QLPreviewPanel::sharedPreviewPanel(mtm) }) else { return false };
    let ours = controller(mtm);
    place(&window, &ours);
    ours.ivars().set(Some(url));
    let was_open = panel.isVisible();
    if !was_open {
        panel.makeKeyAndOrderFront(None);
    }
    // SAFETY: on the main thread, as the panel is; the chain changed without a word to the panel, which is what it is
    // for.
    unsafe { panel.updateController() };
    let answer = Answer::of(ours.controls(&panel), was_open);
    match answer {
        Answer::Ours => reload(&panel),
        Answer::Empty => {
            ours.ivars().set(None);
            panel.orderOut(None);
        }
        Answer::Others => ours.ivars().set(None),
    }
    answer == Answer::Ours
}

/// What became of a panel that was asked to take its file from us.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Answer {
    /// It does. It is told to ask for the file: a panel that kept our control while it was hidden does not by itself.
    Ours,
    /// It does not, and we brought it: it is taken away again.
    Empty,
    /// It does not, and was open before: it stays.
    Others,
}

impl Answer {
    fn of(is_ours: bool, was_open: bool) -> Self {
        match (is_ours, was_open) {
            (true, _) => Self::Ours,
            (false, false) => Self::Empty,
            (false, true) => Self::Others,
        }
    }
}

/// Closes the panel when it is open and shows what is ours, and lets go of the file. It never makes one.
pub(crate) fn close() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    // SAFETY: called on the main thread; it only says whether there is a panel.
    if !unsafe { QLPreviewPanel::sharedPreviewPanelExists(mtm) } {
        return;
    }
    // SAFETY: called on the main thread; the panel is there, so none is made.
    let Some(panel) = (unsafe { QLPreviewPanel::sharedPreviewPanel(mtm) }) else { return };
    let ours = controller(mtm);
    ours.ivars().set(None);
    if panel.isVisible() && (ours.controls(&panel) || controller_of(&panel).is_none()) {
        leave_full_screen(&panel);
        panel.orderOut(None);
    }
    // Asked anew: a panel taken away may have no controller by now.
    if ours.controls(&panel) {
        reload(&panel);
    }
}

/// Puts `ours` after `window` in the responder chain, before what is there; nothing when the chain has it already.
fn place(window: &NSResponder, ours: &NSResponder) {
    let is_there = std::iter::successors(next_of(window), |responder| next_of(responder))
        .any(|responder| ptr::eq(Retained::as_ptr(&responder), ours));
    if is_there {
        return;
    }
    follow(ours, next_of(window).as_deref());
    follow(window, Some(ours));
}

fn next_of(responder: &NSResponder) -> Option<Retained<NSResponder>> {
    // SAFETY: on the main thread, as every responder is; who is next is alive for as long as it stands in the chain.
    unsafe { responder.nextResponder() }
}

/// Has `next` stand after `responder`.
fn follow(responder: &NSResponder, next: Option<&NSResponder>) {
    // SAFETY: the chain keeps nobody alive: `next` is our controller, never freed, or what stood after the window,
    // which whoever put it there keeps for the window's sake.
    unsafe { responder.setNextResponder(next) };
}

fn controller_of(panel: &QLPreviewPanel) -> Option<Retained<objc2::runtime::AnyObject>> {
    // SAFETY: on the main thread, as the panel is; it takes nothing.
    unsafe { panel.currentController() }
}

/// Has `panel` ask for what it shows again; only while it has a controller.
fn reload(panel: &QLPreviewPanel) {
    // SAFETY: on the main thread, as the panel is; its source is ours and answers at once.
    unsafe { panel.reloadData() };
}

fn leave_full_screen(panel: &QLPreviewPanel) {
    // SAFETY: on the main thread, as the panel is; it takes nothing.
    if unsafe { panel.isInFullScreenMode() } {
        // SAFETY: as above; it may be given no options.
        unsafe { panel.exitFullScreenModeWithOptions(None) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// For objects of the test alone, on no window and in no panel.
    fn marker() -> MainThreadMarker {
        // SAFETY: what is made with it is used by this thread alone, and nothing of the screen is asked for.
        unsafe { MainThreadMarker::new_unchecked() }
    }

    /// The controller as the panel holds it.
    fn source(controller: &Controller) -> &ProtocolObject<dyn QLPreviewPanelDataSource> {
        ProtocolObject::from_ref(controller)
    }

    fn count_of(controller: &Controller) -> NSInteger {
        // SAFETY: the method takes no panel here, and needs none.
        unsafe { source(controller).numberOfPreviewItemsInPreviewPanel(None) }
    }

    fn item_of(controller: &Controller, index: NSInteger) -> Option<Retained<ProtocolObject<dyn QLPreviewItem>>> {
        // SAFETY: the method takes no panel here, and needs none; any index is answered.
        unsafe { source(controller).previewPanel_previewItemAtIndex(None, index) }
    }

    fn is_next(responder: &NSResponder, next: &NSResponder) -> bool {
        next_of(responder).is_some_and(|found| ptr::eq(Retained::as_ptr(&found), next))
    }

    mod negative {
        use super::*;

        #[test]
        fn off_the_main_thread_no_panel_is_opened() {
            assert!(!std::thread::spawn(|| show(Path::new("/"))).join().unwrap());
        }

        #[test]
        fn a_panel_that_is_not_ours_goes_only_when_we_brought_it() {
            assert_eq!(Answer::of(false, false), Answer::Empty);
            assert_eq!(Answer::of(false, true), Answer::Others);
        }

        #[test]
        fn a_controller_without_a_file_gives_the_panel_nothing() {
            let controller = Controller::new(marker());

            assert_eq!(count_of(&controller), 0);
            assert!(item_of(&controller, 0).is_none());
        }

        #[test]
        fn there_is_no_item_but_the_first() {
            let controller = Controller::new(marker());
            controller.ivars().set(file_url(Path::new("/a")));

            for index in [-1, 1, NSInteger::MAX, NSInteger::MIN] {
                assert!(item_of(&controller, index).is_none(), "{index}");
            }
        }

        #[test]
        fn a_controller_that_stands_in_the_chain_is_not_put_there_twice() {
            let (window, next) = (NSResponder::new(marker()), NSResponder::new(marker()));
            let (other, controller) = (NSResponder::new(marker()), Controller::new(marker()));
            follow(&window, Some(&next));
            place(&window, &controller);
            // Another one came between them since.
            follow(&other, Some(&controller));
            follow(&window, Some(&other));

            place(&window, &controller);

            assert!(is_next(&window, &other) && is_next(&other, &controller) && is_next(&controller, &next));
            assert!(next_of(&next).is_none(), "the chain has its end");
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn a_controller_gives_the_panel_its_one_file() {
            let controller = Controller::new(marker());
            let url = file_url(Path::new("/a b/ю.txt"));
            controller.ivars().set(url.clone());

            assert_eq!(count_of(&controller), 1);
            for _ in 0..2 {
                let item = item_of(&controller, 0).unwrap();
                // SAFETY: asked of a file's URL, which is its own.
                assert_eq!(unsafe { item.previewItemURL() }, url);
            }
        }

        #[test]
        fn a_panel_that_is_ours_asks_for_the_file_whether_it_was_open_or_hidden() {
            assert_eq!([true, false].map(|was_open| Answer::of(true, was_open)), [Answer::Ours; 2]);
        }

        #[test]
        fn a_controller_takes_the_panel() {
            let controller = Controller::new(marker());
            let none: Option<&QLPreviewPanel> = None;

            // SAFETY: the method takes a panel or none and answers a boolean.
            assert!(unsafe { msg_send![&*controller, acceptsPreviewPanelControl: none] });
        }

        #[test]
        fn a_controller_stands_after_the_window_and_before_what_was_there() {
            let (window, next, controller) =
                (NSResponder::new(marker()), NSResponder::new(marker()), Controller::new(marker()));
            follow(&window, Some(&next));

            place(&window, &controller);

            assert!(is_next(&window, &controller) && is_next(&controller, &next));

            // The last in its chain has nobody after it.
            let alone = NSResponder::new(marker());
            place(&alone, &controller);
            assert!(is_next(&alone, &controller) && next_of(&controller).is_none());
        }
    }
}
