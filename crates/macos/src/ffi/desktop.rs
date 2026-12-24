//! The pasteboards of the system. Which one is written is the caller's choice: a test writes one of its own.

use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;

/// Puts `text` on `pasteboard` in place of what is there; whether the system took it.
pub(crate) fn put_text(pasteboard: &NSPasteboard, text: &str) -> bool {
    // SAFETY: a constant string of the framework, set when it is loaded and never changed.
    let kind = unsafe { NSPasteboardTypeString };
    // Made first: should it fail, what is there stays.
    let text = NSString::from_str(text);
    pasteboard.clearContents();
    pasteboard.setString_forType(&text, kind)
}

/// The text on `pasteboard`.
#[cfg(test)]
pub(crate) fn text_on(pasteboard: &NSPasteboard) -> Option<String> {
    // SAFETY: a constant string of the framework, set when it is loaded and never changed.
    let kind = unsafe { NSPasteboardTypeString };
    pasteboard.stringForType(kind).map(|text| text.to_string())
}

/// Ends `pasteboard`, one of the test's own, for the whole system.
#[cfg(test)]
pub(crate) fn release(pasteboard: &NSPasteboard) {
    // SAFETY: `-[NSPasteboard releaseGlobally]` takes nothing and gives nothing back; the object itself stays valid.
    unsafe { objc2::msg_send![pasteboard, releaseGlobally] }
}
