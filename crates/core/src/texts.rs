//! The core's texts: the catalog of every key the core and the engine emit, the English dictionary, and the check a
//! translation must pass.

use std::collections::BTreeSet;

use crate::dictionary::{Dictionary, DictionaryError, PLURAL_FORMS};
use crate::locale::Locale;
use crate::report::report_keys;
use crate::settings::{SettingKind, core_settings};
use crate::text::{Text, TextKey};

/// A key of the core's catalog. Only the constants below exist, so only they can be emitted outside this crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreKey(&'static str);

impl CoreKey {
    /// The key as text.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// Declares each catalog constant and `FIXED_KEYS`, the list of all of them, from one place.
macro_rules! catalog {
    ($($(#[$doc:meta])* $name:ident = $key:literal;)*) => {
        $($(#[$doc])* pub const $name: CoreKey = CoreKey($key);)*
        const FIXED_KEYS: &[CoreKey] = &[$($name),*];
    };
}

catalog! {
    /// Shown while a folder is being listed.
    PANEL_LOADING = "core.panel.loading";
    /// The panel's status line: `{count}` items, `{selected}` selected (plural on `count`).
    PANEL_SUMMARY = "core.panel.summary";
    /// The status line with a selection whose size is whole: `{count}` items, `{selected}` selected, `{size}` (plural
    /// on `count`).
    PANEL_SUMMARY_SIZED = "core.panel.summary.sized";
    /// The status line with a selection holding a folder whose size is not whole: `{count}` items, `{selected}`
    /// selected, at least `{size}` (plural on `count`).
    PANEL_SUMMARY_AT_LEAST = "core.panel.summary.at-least";
    /// `PANEL_SUMMARY` while the filter leaves rows out: `{left_out}` not shown (plural on `count`).
    PANEL_SUMMARY_FILTERED = "core.panel.summary.filtered";
    /// `PANEL_SUMMARY_SIZED` while the filter leaves rows out: `{left_out}` not shown (plural on `count`).
    PANEL_SUMMARY_SIZED_FILTERED = "core.panel.summary.sized.filtered";
    /// `PANEL_SUMMARY_AT_LEAST` while the filter leaves rows out: `{left_out}` not shown (plural on `count`).
    PANEL_SUMMARY_AT_LEAST_FILTERED = "core.panel.summary.at-least.filtered";
    /// The status line while a count runs: `{size}` so far.
    PANEL_COUNTING = "core.panel.counting";
    /// The status line after a count: `{files}`, `{folders}`, `{links}` and `{size}` in all.
    PANEL_COUNTED = "core.panel.counted";
    /// The status line after a count that could not read a folder: the same, `{size}` is a minimum, and `{unreadable}`
    /// folders could not be read.
    PANEL_COUNTED_PARTIAL = "core.panel.counted.partial";
    /// A panel was moved to the home folder because its place is gone.
    PANEL_ZONE_GONE = "core.panel.zone-gone";
    /// Back or forward found every folder left on its way gone: nothing moves.
    HISTORY_GONE = "core.history.gone";
    /// The link of the panels turned itself off: the other panel has no folder `{name}`.
    LINKED_OFF = "core.linked.off";
    /// A module's action failed.
    MODULE_FAILED = "core.module.failed";
    /// The operation is not available yet.
    OPERATION_UNAVAILABLE = "core.operation.unavailable";
    /// An operation's place is gone.
    OPERATION_ZONE_GONE = "core.operation.zone-gone";
    /// The reach refused a path that is not plain; argument `path`.
    OPERATION_REFUSED_NOT_PLAIN = "core.operation.refused.not-plain";
    /// The reach refused a path outside the sandbox; argument `path`.
    OPERATION_REFUSED_OUTSIDE_SANDBOX = "core.operation.refused.outside-sandbox";
    /// The reach refused one of the sandbox's own paths; argument `path`.
    OPERATION_REFUSED_SANDBOX_OWN = "core.operation.refused.sandbox-own";
    /// The reach refused a path reached through a link; argument `path`.
    OPERATION_REFUSED_THROUGH_LINK = "core.operation.refused.through-link";
    /// The reach refused a path that is not there; argument `path`.
    OPERATION_REFUSED_MISSING = "core.operation.refused.missing";
    /// The reach refused a path it could not check; argument `path`.
    OPERATION_REFUSED_UNREADABLE = "core.operation.refused.unreadable";
    /// The refusal of a write onto a folder, a link or anything that is not a file: `{name}`.
    OPERATION_REFUSED_NOT_A_FILE = "core.operation.refused.not-a-file";
    /// The destination is on a read-only volume; nothing was done.
    OPERATION_REFUSED_READ_ONLY = "core.operation.refused.read-only";
    /// A transfer that cannot fit, refused before anything is written; arguments `needed` and `free` (sizes).
    OPERATION_REFUSED_NO_ROOM = "core.operation.refused.no-room";
    /// A zone takes no change, a phone or a read-only volume; argument `zone`.
    OPERATION_REFUSED_READ_ONLY_ZONE = "core.operation.refused.read-only-zone";
    /// A delete to the Trash on a zone that has none; argument `zone`.
    OPERATION_REFUSED_NO_TRASH = "core.operation.refused.no-trash";
    /// A write into a folder that may be one with another entry beside it, or below such a one; arguments `name`,
    /// `other` and `zone`.
    OPERATION_REFUSED_DOUBLED_FOLDER = "core.operation.refused.doubled-folder";
    /// A copy or a move that the device of the two sides would have to make within itself, and cannot; argument `zone`.
    OPERATION_REFUSED_NO_COPY_WITHIN = "core.operation.refused.no-copy-within";
    /// A rename on a zone that cannot rename; argument `zone`.
    OPERATION_REFUSED_NO_RENAME = "core.operation.refused.no-rename";
    /// The end of a rename after which the item was not read under its new name; argument `name`.
    OPERATION_RENAME_NOT_SURE = "core.operation.rename-not-sure";
    /// A copy or a move into one of its own sources; argument `name`.
    OPERATION_REFUSED_INTO_ITSELF = "core.operation.refused.into-itself";
    /// A copy into the folder its items are already in.
    OPERATION_REFUSED_SAME_FOLDER = "core.operation.refused.same-folder";
    /// The reach refused every act: the sandbox's marker is missing or damaged.
    OPERATION_REFUSED_SANDBOX_MARKER = "core.operation.refused.sandbox-marker";
    /// This build does not change the zone; argument `zone`.
    OPERATION_REFUSED_DEVELOPMENT = "core.operation.refused.development";
    /// A run between two zones stopped after it had begun: the reach refuses a path now; argument `path`.
    OPERATION_STOPPED = "core.operation.stopped";
    /// A dry run: everything was checked and nothing was changed.
    OPERATION_DRY_RUN = "core.operation.dry-run";
    /// `CommandError::UnknownEntry`; argument `entry`.
    ERROR_UNKNOWN_ENTRY = "core.error.unknown-entry";
    /// `CommandError::UnknownZone`; argument `zone`.
    ERROR_UNKNOWN_ZONE = "core.error.unknown-zone";
    /// `CommandError::UnknownAction`; argument `action`.
    ERROR_UNKNOWN_ACTION = "core.error.unknown-action";
    /// `CommandError::UnknownView`; argument `view`.
    ERROR_UNKNOWN_VIEW = "core.error.unknown-view";
    /// `CommandError::UnknownLocale`; argument `locale`.
    ERROR_UNKNOWN_LOCALE = "core.error.unknown-locale";
    /// `CommandError::NotApplicable`; argument `action`.
    ERROR_NOT_APPLICABLE = "core.error.not-applicable";
    /// `CommandError::NotAFolder`.
    ERROR_NOT_A_FOLDER = "core.error.not-a-folder";
    /// `CommandError::ActionRunning`.
    ERROR_ACTION_RUNNING = "core.error.action-running";
    /// `CommandError::Busy`; argument `operation`.
    ERROR_BUSY = "core.error.busy";
    /// `CommandError::NotRunning`; argument `operation`.
    ERROR_NOT_RUNNING = "core.error.not-running";
    /// `CommandError::NotListed`.
    ERROR_NOT_LISTED = "core.error.not-listed";
    /// `CommandError::SettingsReadOnly`.
    ERROR_SETTINGS_READ_ONLY = "core.error.settings-read-only";
    /// `CommandError::Internal`; also the reason of an action that failed inside the engine.
    ERROR_INTERNAL = "core.error.internal";
    /// `CommandError::UnknownQuestion`; argument `question`.
    ERROR_UNKNOWN_QUESTION = "core.error.unknown-question";
    /// `CommandError::BadAnswer`.
    ERROR_BAD_ANSWER = "core.error.bad-answer";
    /// `CommandError::InvalidFields`.
    ERROR_INVALID_FIELDS = "core.error.invalid-fields";
    /// `CommandError::KeyTaken`; arguments `chord` and `command` (the title of the command that has the chord).
    ERROR_KEY_TAKEN = "core.error.key-taken";
    /// `CommandError::UnknownCommand`.
    ERROR_UNKNOWN_COMMAND = "core.error.unknown-command";
    /// `CommandError::NotAProvider`.
    ERROR_NO_PROVIDER = "core.error.no-provider";
    /// The name of the core command `move-cursor-previous`.
    COMMAND_MOVE_CURSOR_PREVIOUS_NAME = "core.command.move-cursor-previous.name";
    /// The description of the core command `move-cursor-previous`.
    COMMAND_MOVE_CURSOR_PREVIOUS_DESCRIPTION = "core.command.move-cursor-previous.description";
    /// The name of the core command `move-cursor-next`.
    COMMAND_MOVE_CURSOR_NEXT_NAME = "core.command.move-cursor-next.name";
    /// The description of the core command `move-cursor-next`.
    COMMAND_MOVE_CURSOR_NEXT_DESCRIPTION = "core.command.move-cursor-next.description";
    /// The name of the core command `move-cursor-first`.
    COMMAND_MOVE_CURSOR_FIRST_NAME = "core.command.move-cursor-first.name";
    /// The description of the core command `move-cursor-first`.
    COMMAND_MOVE_CURSOR_FIRST_DESCRIPTION = "core.command.move-cursor-first.description";
    /// The name of the core command `move-cursor-last`.
    COMMAND_MOVE_CURSOR_LAST_NAME = "core.command.move-cursor-last.name";
    /// The description of the core command `move-cursor-last`.
    COMMAND_MOVE_CURSOR_LAST_DESCRIPTION = "core.command.move-cursor-last.description";
    /// The name of the core command `move-cursor-page-up`.
    COMMAND_MOVE_CURSOR_PAGE_UP_NAME = "core.command.move-cursor-page-up.name";
    /// The description of the core command `move-cursor-page-up`.
    COMMAND_MOVE_CURSOR_PAGE_UP_DESCRIPTION = "core.command.move-cursor-page-up.description";
    /// The name of the core command `move-cursor-page-down`.
    COMMAND_MOVE_CURSOR_PAGE_DOWN_NAME = "core.command.move-cursor-page-down.name";
    /// The description of the core command `move-cursor-page-down`.
    COMMAND_MOVE_CURSOR_PAGE_DOWN_DESCRIPTION = "core.command.move-cursor-page-down.description";
    /// The name of the core command `open`.
    COMMAND_OPEN_NAME = "core.command.open.name";
    /// The description of the core command `open`.
    COMMAND_OPEN_DESCRIPTION = "core.command.open.description";
    /// The name of the core command `quick-view`.
    COMMAND_QUICK_VIEW_NAME = "core.command.quick-view.name";
    /// The description of the core command `quick-view`.
    COMMAND_QUICK_VIEW_DESCRIPTION = "core.command.quick-view.description";
    /// The name of the core command `view`.
    COMMAND_VIEW_NAME = "core.command.view.name";
    /// The description of the core command `view`.
    COMMAND_VIEW_DESCRIPTION = "core.command.view.description";
    /// The name of the core command `viewer-close`.
    COMMAND_VIEWER_CLOSE_NAME = "core.command.viewer-close.name";
    /// The description of the core command `viewer-close`.
    COMMAND_VIEWER_CLOSE_DESCRIPTION = "core.command.viewer-close.description";
    /// The name of the core command `viewer-rendered`.
    COMMAND_VIEWER_RENDERED_NAME = "core.command.viewer-rendered.name";
    /// The description of the core command `viewer-rendered`.
    COMMAND_VIEWER_RENDERED_DESCRIPTION = "core.command.viewer-rendered.description";
    /// The name of the core command `viewer-text`.
    COMMAND_VIEWER_TEXT_NAME = "core.command.viewer-text.name";
    /// The description of the core command `viewer-text`.
    COMMAND_VIEWER_TEXT_DESCRIPTION = "core.command.viewer-text.description";
    /// The name of the core command `viewer-hex`.
    COMMAND_VIEWER_HEX_NAME = "core.command.viewer-hex.name";
    /// The description of the core command `viewer-hex`.
    COMMAND_VIEWER_HEX_DESCRIPTION = "core.command.viewer-hex.description";
    /// The name of the core command `viewer-info`.
    COMMAND_VIEWER_INFO_NAME = "core.command.viewer-info.name";
    /// The description of the core command `viewer-info`.
    COMMAND_VIEWER_INFO_DESCRIPTION = "core.command.viewer-info.description";
    /// The name of the core command `viewer-reload`.
    COMMAND_VIEWER_RELOAD_NAME = "core.command.viewer-reload.name";
    /// The description of the core command `viewer-reload`.
    COMMAND_VIEWER_RELOAD_DESCRIPTION = "core.command.viewer-reload.description";
    /// The name of the core command `viewer-zoom-in`.
    COMMAND_VIEWER_ZOOM_IN_NAME = "core.command.viewer-zoom-in.name";
    /// The description of the core command `viewer-zoom-in`.
    COMMAND_VIEWER_ZOOM_IN_DESCRIPTION = "core.command.viewer-zoom-in.description";
    /// The name of the core command `viewer-zoom-out`.
    COMMAND_VIEWER_ZOOM_OUT_NAME = "core.command.viewer-zoom-out.name";
    /// The description of the core command `viewer-zoom-out`.
    COMMAND_VIEWER_ZOOM_OUT_DESCRIPTION = "core.command.viewer-zoom-out.description";
    /// The name of the core command `viewer-actual-size`.
    COMMAND_VIEWER_ACTUAL_SIZE_NAME = "core.command.viewer-actual-size.name";
    /// The description of the core command `viewer-actual-size`.
    COMMAND_VIEWER_ACTUAL_SIZE_DESCRIPTION = "core.command.viewer-actual-size.description";
    /// The name of the core command `viewer-fit`.
    COMMAND_VIEWER_FIT_NAME = "core.command.viewer-fit.name";
    /// The description of the core command `viewer-fit`.
    COMMAND_VIEWER_FIT_DESCRIPTION = "core.command.viewer-fit.description";
    /// The name of the core command `viewer-rotate-right`.
    COMMAND_VIEWER_ROTATE_RIGHT_NAME = "core.command.viewer-rotate-right.name";
    /// The description of the core command `viewer-rotate-right`.
    COMMAND_VIEWER_ROTATE_RIGHT_DESCRIPTION = "core.command.viewer-rotate-right.description";
    /// The name of the core command `viewer-rotate-left`.
    COMMAND_VIEWER_ROTATE_LEFT_NAME = "core.command.viewer-rotate-left.name";
    /// The description of the core command `viewer-rotate-left`.
    COMMAND_VIEWER_ROTATE_LEFT_DESCRIPTION = "core.command.viewer-rotate-left.description";
    /// The name of the core command `viewer-next`.
    COMMAND_VIEWER_NEXT_NAME = "core.command.viewer-next.name";
    /// The description of the core command `viewer-next`.
    COMMAND_VIEWER_NEXT_DESCRIPTION = "core.command.viewer-next.description";
    /// The name of the core command `viewer-previous`.
    COMMAND_VIEWER_PREVIOUS_NAME = "core.command.viewer-previous.name";
    /// The description of the core command `viewer-previous`.
    COMMAND_VIEWER_PREVIOUS_DESCRIPTION = "core.command.viewer-previous.description";
    /// The name of the core command `viewer-mark`.
    COMMAND_VIEWER_MARK_NAME = "core.command.viewer-mark.name";
    /// The description of the core command `viewer-mark`.
    COMMAND_VIEWER_MARK_DESCRIPTION = "core.command.viewer-mark.description";
    /// The name of the core command `viewer-slideshow`.
    COMMAND_VIEWER_SLIDESHOW_NAME = "core.command.viewer-slideshow.name";
    /// The description of the core command `viewer-slideshow`.
    COMMAND_VIEWER_SLIDESHOW_DESCRIPTION = "core.command.viewer-slideshow.description";
    /// The name of the core command `viewer-wrap`.
    COMMAND_VIEWER_WRAP_NAME = "core.command.viewer-wrap.name";
    /// The description of the core command `viewer-wrap`.
    COMMAND_VIEWER_WRAP_DESCRIPTION = "core.command.viewer-wrap.description";
    /// The name of the core command `viewer-encoding`.
    COMMAND_VIEWER_ENCODING_NAME = "core.command.viewer-encoding.name";
    /// The description of the core command `viewer-encoding`.
    COMMAND_VIEWER_ENCODING_DESCRIPTION = "core.command.viewer-encoding.description";
    /// The name of the core command `viewer-find`.
    COMMAND_VIEWER_FIND_NAME = "core.command.viewer-find.name";
    /// The description of the core command `viewer-find`.
    COMMAND_VIEWER_FIND_DESCRIPTION = "core.command.viewer-find.description";
    /// The name of the core command `viewer-find-next`.
    COMMAND_VIEWER_FIND_NEXT_NAME = "core.command.viewer-find-next.name";
    /// The description of the core command `viewer-find-next`.
    COMMAND_VIEWER_FIND_NEXT_DESCRIPTION = "core.command.viewer-find-next.description";
    /// The name of the core command `viewer-find-previous`.
    COMMAND_VIEWER_FIND_PREVIOUS_NAME = "core.command.viewer-find-previous.name";
    /// The description of the core command `viewer-find-previous`.
    COMMAND_VIEWER_FIND_PREVIOUS_DESCRIPTION = "core.command.viewer-find-previous.description";
    /// The name of the core command `viewer-go-to`.
    COMMAND_VIEWER_GO_TO_NAME = "core.command.viewer-go-to.name";
    /// The description of the core command `viewer-go-to`.
    COMMAND_VIEWER_GO_TO_DESCRIPTION = "core.command.viewer-go-to.description";
    /// The name of the core command `viewer-select-all`.
    COMMAND_VIEWER_SELECT_ALL_NAME = "core.command.viewer-select-all.name";
    /// The description of the core command `viewer-select-all`.
    COMMAND_VIEWER_SELECT_ALL_DESCRIPTION = "core.command.viewer-select-all.description";
    /// The name of the core command `viewer-copy`.
    COMMAND_VIEWER_COPY_NAME = "core.command.viewer-copy.name";
    /// The description of the core command `viewer-copy`.
    COMMAND_VIEWER_COPY_DESCRIPTION = "core.command.viewer-copy.description";
    /// The name of the core command `viewer-outline`.
    COMMAND_VIEWER_OUTLINE_NAME = "core.command.viewer-outline.name";
    /// The description of the core command `viewer-outline`.
    COMMAND_VIEWER_OUTLINE_DESCRIPTION = "core.command.viewer-outline.description";
    /// The name of the core command `viewer-back`.
    COMMAND_VIEWER_BACK_NAME = "core.command.viewer-back.name";
    /// The description of the core command `viewer-back`.
    COMMAND_VIEWER_BACK_DESCRIPTION = "core.command.viewer-back.description";
    /// The name of the core command `viewer-quick-look`.
    COMMAND_VIEWER_QUICK_LOOK_NAME = "core.command.viewer-quick-look.name";
    /// The description of the core command `viewer-quick-look`.
    COMMAND_VIEWER_QUICK_LOOK_DESCRIPTION = "core.command.viewer-quick-look.description";
    /// The name of the core command `open-parent`.
    COMMAND_OPEN_PARENT_NAME = "core.command.open-parent.name";
    /// The description of the core command `open-parent`.
    COMMAND_OPEN_PARENT_DESCRIPTION = "core.command.open-parent.description";
    /// The name of the core command `switch-panel`.
    COMMAND_SWITCH_PANEL_NAME = "core.command.switch-panel.name";
    /// The description of the core command `switch-panel`.
    COMMAND_SWITCH_PANEL_DESCRIPTION = "core.command.switch-panel.description";
    /// The name of the core command `go-back`.
    COMMAND_GO_BACK_NAME = "core.command.go-back.name";
    /// The description of the core command `go-back`.
    COMMAND_GO_BACK_DESCRIPTION = "core.command.go-back.description";
    /// The name of the core command `go-forward`.
    COMMAND_GO_FORWARD_NAME = "core.command.go-forward.name";
    /// The description of the core command `go-forward`.
    COMMAND_GO_FORWARD_DESCRIPTION = "core.command.go-forward.description";
    /// The name of the core command `open-home`.
    COMMAND_OPEN_HOME_NAME = "core.command.open-home.name";
    /// The description of the core command `open-home`.
    COMMAND_OPEN_HOME_DESCRIPTION = "core.command.open-home.description";
    /// The name of the core command `open-desktop`.
    COMMAND_OPEN_DESKTOP_NAME = "core.command.open-desktop.name";
    /// The description of the core command `open-desktop`.
    COMMAND_OPEN_DESKTOP_DESCRIPTION = "core.command.open-desktop.description";
    /// The name of the core command `open-documents`.
    COMMAND_OPEN_DOCUMENTS_NAME = "core.command.open-documents.name";
    /// The description of the core command `open-documents`.
    COMMAND_OPEN_DOCUMENTS_DESCRIPTION = "core.command.open-documents.description";
    /// The name of the core command `open-downloads`.
    COMMAND_OPEN_DOWNLOADS_NAME = "core.command.open-downloads.name";
    /// The description of the core command `open-downloads`.
    COMMAND_OPEN_DOWNLOADS_DESCRIPTION = "core.command.open-downloads.description";
    /// The name of the core command `open-applications`.
    COMMAND_OPEN_APPLICATIONS_NAME = "core.command.open-applications.name";
    /// The description of the core command `open-applications`.
    COMMAND_OPEN_APPLICATIONS_DESCRIPTION = "core.command.open-applications.description";
    /// The name of the core command `open-root`.
    COMMAND_OPEN_ROOT_NAME = "core.command.open-root.name";
    /// The description of the core command `open-root`.
    COMMAND_OPEN_ROOT_DESCRIPTION = "core.command.open-root.description";
    /// The name of the core command `clear-history`.
    COMMAND_CLEAR_HISTORY_NAME = "core.command.clear-history.name";
    /// The description of the core command `clear-history`.
    COMMAND_CLEAR_HISTORY_DESCRIPTION = "core.command.clear-history.description";
    /// The name of the core command `open-in-other`.
    COMMAND_OPEN_IN_OTHER_NAME = "core.command.open-in-other.name";
    /// The description of the core command `open-in-other`.
    COMMAND_OPEN_IN_OTHER_DESCRIPTION = "core.command.open-in-other.description";
    /// The name of the core command `swap-panels`.
    COMMAND_SWAP_PANELS_NAME = "core.command.swap-panels.name";
    /// The description of the core command `swap-panels`.
    COMMAND_SWAP_PANELS_DESCRIPTION = "core.command.swap-panels.description";
    /// The name of the core command `mirror-panel`.
    COMMAND_MIRROR_PANEL_NAME = "core.command.mirror-panel.name";
    /// The description of the core command `mirror-panel`.
    COMMAND_MIRROR_PANEL_DESCRIPTION = "core.command.mirror-panel.description";
    /// The name of the core command `toggle-linked`.
    COMMAND_TOGGLE_LINKED_NAME = "core.command.toggle-linked.name";
    /// The description of the core command `toggle-linked`.
    COMMAND_TOGGLE_LINKED_DESCRIPTION = "core.command.toggle-linked.description";
    /// The name of the core command `go-to-folder`.
    COMMAND_GO_TO_FOLDER_NAME = "core.command.go-to-folder.name";
    /// The description of the core command `go-to-folder`.
    COMMAND_GO_TO_FOLDER_DESCRIPTION = "core.command.go-to-folder.description";
    /// The name of the core command `show-history`.
    COMMAND_SHOW_HISTORY_NAME = "core.command.show-history.name";
    /// The description of the core command `show-history`.
    COMMAND_SHOW_HISTORY_DESCRIPTION = "core.command.show-history.description";
    /// The name of the core command `show-recent`.
    COMMAND_SHOW_RECENT_NAME = "core.command.show-recent.name";
    /// The description of the core command `show-recent`.
    COMMAND_SHOW_RECENT_DESCRIPTION = "core.command.show-recent.description";
    /// The name of the core command `show-places`.
    COMMAND_SHOW_PLACES_NAME = "core.command.show-places.name";
    /// The description of the core command `show-places`.
    COMMAND_SHOW_PLACES_DESCRIPTION = "core.command.show-places.description";
    /// The name of the core command `show-places-left`.
    COMMAND_SHOW_PLACES_LEFT_NAME = "core.command.show-places-left.name";
    /// The description of the core command `show-places-left`.
    COMMAND_SHOW_PLACES_LEFT_DESCRIPTION = "core.command.show-places-left.description";
    /// The name of the core command `show-places-right`.
    COMMAND_SHOW_PLACES_RIGHT_NAME = "core.command.show-places-right.name";
    /// The description of the core command `show-places-right`.
    COMMAND_SHOW_PLACES_RIGHT_DESCRIPTION = "core.command.show-places-right.description";
    /// The name of the command that adds the panel's folder to the favourites.
    COMMAND_ADD_FAVOURITE_NAME = "core.command.add-favourite.name";
    /// Its description.
    COMMAND_ADD_FAVOURITE_DESCRIPTION = "core.command.add-favourite.description";
    /// The name of the command that adds both panels' folders as one favourite.
    COMMAND_ADD_FAVOURITE_BOTH_NAME = "core.command.add-favourite-both.name";
    /// Its description.
    COMMAND_ADD_FAVOURITE_BOTH_DESCRIPTION = "core.command.add-favourite-both.description";
    /// The name of the core command `show-favourites`.
    COMMAND_SHOW_FAVOURITES_NAME = "core.command.show-favourites.name";
    /// Its description.
    COMMAND_SHOW_FAVOURITES_DESCRIPTION = "core.command.show-favourites.description";
    /// The name of the core command `toggle-select`.
    COMMAND_TOGGLE_SELECT_NAME = "core.command.toggle-select.name";
    /// The description of the core command `toggle-select`.
    COMMAND_TOGGLE_SELECT_DESCRIPTION = "core.command.toggle-select.description";
    /// The name of the core command `select-by-mask`.
    COMMAND_SELECT_BY_MASK_NAME = "core.command.select-by-mask.name";
    /// The description of the core command `select-by-mask`.
    COMMAND_SELECT_BY_MASK_DESCRIPTION = "core.command.select-by-mask.description";
    /// The name of the core command `unselect-by-mask`.
    COMMAND_UNSELECT_BY_MASK_NAME = "core.command.unselect-by-mask.name";
    /// The description of the core command `unselect-by-mask`.
    COMMAND_UNSELECT_BY_MASK_DESCRIPTION = "core.command.unselect-by-mask.description";
    /// The name of the core command `select-moving-previous`.
    COMMAND_SELECT_MOVING_PREVIOUS_NAME = "core.command.select-moving-previous.name";
    /// The description of the core command `select-moving-previous`.
    COMMAND_SELECT_MOVING_PREVIOUS_DESCRIPTION = "core.command.select-moving-previous.description";
    /// The name of the core command `select-moving-next`.
    COMMAND_SELECT_MOVING_NEXT_NAME = "core.command.select-moving-next.name";
    /// The description of the core command `select-moving-next`.
    COMMAND_SELECT_MOVING_NEXT_DESCRIPTION = "core.command.select-moving-next.description";
    /// The name of the core command `select-all`.
    COMMAND_SELECT_ALL_NAME = "core.command.select-all.name";
    /// The description of the core command `select-all`.
    COMMAND_SELECT_ALL_DESCRIPTION = "core.command.select-all.description";
    /// The name of the core command `unselect-all`.
    COMMAND_UNSELECT_ALL_NAME = "core.command.unselect-all.name";
    /// The description of the core command `unselect-all`.
    COMMAND_UNSELECT_ALL_DESCRIPTION = "core.command.unselect-all.description";
    /// The name of the core command `invert-selection`.
    COMMAND_INVERT_SELECTION_NAME = "core.command.invert-selection.name";
    /// The description of the core command `invert-selection`.
    COMMAND_INVERT_SELECTION_DESCRIPTION = "core.command.invert-selection.description";
    /// The name of the core command `select-same-extension`.
    COMMAND_SELECT_SAME_EXTENSION_NAME = "core.command.select-same-extension.name";
    /// The description of the core command `select-same-extension`.
    COMMAND_SELECT_SAME_EXTENSION_DESCRIPTION = "core.command.select-same-extension.description";
    /// The name of the core command `restore-selection`.
    COMMAND_RESTORE_SELECTION_NAME = "core.command.restore-selection.name";
    /// The description of the core command `restore-selection`.
    COMMAND_RESTORE_SELECTION_DESCRIPTION = "core.command.restore-selection.description";
    /// The name of the core command `compare-panels`.
    COMMAND_COMPARE_PANELS_NAME = "core.command.compare-panels.name";
    /// The description of the core command `compare-panels`.
    COMMAND_COMPARE_PANELS_DESCRIPTION = "core.command.compare-panels.description";
    /// The name of the core command `save-selection`.
    COMMAND_SAVE_SELECTION_NAME = "core.command.save-selection.name";
    /// The description of the core command `save-selection`.
    COMMAND_SAVE_SELECTION_DESCRIPTION = "core.command.save-selection.description";
    /// The name of the core command `load-selection`.
    COMMAND_LOAD_SELECTION_NAME = "core.command.load-selection.name";
    /// The description of the core command `load-selection`.
    COMMAND_LOAD_SELECTION_DESCRIPTION = "core.command.load-selection.description";
    /// The name of the core command `size-selected-folders`.
    COMMAND_SIZE_SELECTED_FOLDERS_NAME = "core.command.size-selected-folders.name";
    /// The description of the core command `size-selected-folders`.
    COMMAND_SIZE_SELECTED_FOLDERS_DESCRIPTION = "core.command.size-selected-folders.description";
    /// The name of the core command `size-all-folders`.
    COMMAND_SIZE_ALL_FOLDERS_NAME = "core.command.size-all-folders.name";
    /// The description of the core command `size-all-folders`.
    COMMAND_SIZE_ALL_FOLDERS_DESCRIPTION = "core.command.size-all-folders.description";
    /// The name of the core command `count-entries`.
    COMMAND_COUNT_ENTRIES_NAME = "core.command.count-entries.name";
    /// The description of the core command `count-entries`.
    COMMAND_COUNT_ENTRIES_DESCRIPTION = "core.command.count-entries.description";
    /// The name of the core command `show-breakdown`.
    COMMAND_SHOW_BREAKDOWN_NAME = "core.command.show-breakdown.name";
    /// The description of the core command `show-breakdown`.
    COMMAND_SHOW_BREAKDOWN_DESCRIPTION = "core.command.show-breakdown.description";
    /// The name of the core command `cancel-sizing`.
    COMMAND_CANCEL_SIZING_NAME = "core.command.cancel-sizing.name";
    /// The description of the core command `cancel-sizing`.
    COMMAND_CANCEL_SIZING_DESCRIPTION = "core.command.cancel-sizing.description";
    /// The name of the core command `eject-zone`.
    COMMAND_EJECT_ZONE_NAME = "core.command.eject-zone.name";
    /// The description of the core command `eject-zone`.
    COMMAND_EJECT_ZONE_DESCRIPTION = "core.command.eject-zone.description";
    /// The name of the core command `sort-by-name`.
    COMMAND_SORT_BY_NAME_NAME = "core.command.sort-by-name.name";
    /// The description of the core command `sort-by-name`.
    COMMAND_SORT_BY_NAME_DESCRIPTION = "core.command.sort-by-name.description";
    /// The name of the core command `sort-by-extension`.
    COMMAND_SORT_BY_EXTENSION_NAME = "core.command.sort-by-extension.name";
    /// The description of the core command `sort-by-extension`.
    COMMAND_SORT_BY_EXTENSION_DESCRIPTION = "core.command.sort-by-extension.description";
    /// The name of the core command `sort-by-size`.
    COMMAND_SORT_BY_SIZE_NAME = "core.command.sort-by-size.name";
    /// The description of the core command `sort-by-size`.
    COMMAND_SORT_BY_SIZE_DESCRIPTION = "core.command.sort-by-size.description";
    /// The name of the core command `sort-by-modified`.
    COMMAND_SORT_BY_MODIFIED_NAME = "core.command.sort-by-modified.name";
    /// The description of the core command `sort-by-modified`.
    COMMAND_SORT_BY_MODIFIED_DESCRIPTION = "core.command.sort-by-modified.description";
    /// The name of the core command `toggle-folders-first`.
    COMMAND_TOGGLE_FOLDERS_FIRST_NAME = "core.command.toggle-folders-first.name";
    /// The description of the core command `toggle-folders-first`.
    COMMAND_TOGGLE_FOLDERS_FIRST_DESCRIPTION = "core.command.toggle-folders-first.description";
    /// The name of the core command `toggle-hidden`.
    COMMAND_TOGGLE_HIDDEN_NAME = "core.command.toggle-hidden.name";
    /// The description of the core command `toggle-hidden`.
    COMMAND_TOGGLE_HIDDEN_DESCRIPTION = "core.command.toggle-hidden.description";
    /// The name of the core command `quick-filter`.
    COMMAND_QUICK_FILTER_NAME = "core.command.quick-filter.name";
    /// The description of the core command `quick-filter`.
    COMMAND_QUICK_FILTER_DESCRIPTION = "core.command.quick-filter.description";
    /// The name of the core command `filter-by-mask`.
    COMMAND_FILTER_BY_MASK_NAME = "core.command.filter-by-mask.name";
    /// The description of the core command `filter-by-mask`.
    COMMAND_FILTER_BY_MASK_DESCRIPTION = "core.command.filter-by-mask.description";
    /// The name of the core command `clear-filters`.
    COMMAND_CLEAR_FILTERS_NAME = "core.command.clear-filters.name";
    /// The description of the core command `clear-filters`.
    COMMAND_CLEAR_FILTERS_DESCRIPTION = "core.command.clear-filters.description";
    /// The name of the core command `open-settings`.
    COMMAND_OPEN_SETTINGS_NAME = "core.command.open-settings.name";
    /// The description of the core command `open-settings`.
    COMMAND_OPEN_SETTINGS_DESCRIPTION = "core.command.open-settings.description";
    /// The name of the core command `show-keys`.
    COMMAND_SHOW_KEYS_NAME = "core.command.show-keys.name";
    /// The description of the core command `show-keys`.
    COMMAND_SHOW_KEYS_DESCRIPTION = "core.command.show-keys.description";
    /// The name of the core command `toggle-agent-control`.
    COMMAND_TOGGLE_AGENT_CONTROL_NAME = "core.command.toggle-agent-control.name";
    /// The description of the core command `toggle-agent-control`.
    COMMAND_TOGGLE_AGENT_CONTROL_DESCRIPTION = "core.command.toggle-agent-control.description";
    /// The name of the core command `toggle-debug-journal`.
    COMMAND_TOGGLE_DEBUG_JOURNAL_NAME = "core.command.toggle-debug-journal.name";
    /// The description of the core command `toggle-debug-journal`.
    COMMAND_TOGGLE_DEBUG_JOURNAL_DESCRIPTION = "core.command.toggle-debug-journal.description";
    /// The name of the core command `user-menu`.
    COMMAND_USER_MENU_NAME = "core.command.user-menu.name";
    /// The description of the core command `user-menu`.
    COMMAND_USER_MENU_DESCRIPTION = "core.command.user-menu.description";
    /// The name of the core command `show-menu`.
    COMMAND_SHOW_MENU_NAME = "core.command.show-menu.name";
    /// The description of the core command `show-menu`.
    COMMAND_SHOW_MENU_DESCRIPTION = "core.command.show-menu.description";
    /// The name of the core command `context-menu`.
    COMMAND_CONTEXT_MENU_NAME = "core.command.context-menu.name";
    /// The description of the core command `context-menu`.
    COMMAND_CONTEXT_MENU_DESCRIPTION = "core.command.context-menu.description";
    /// The name of the core command `open-palette`.
    COMMAND_OPEN_PALETTE_NAME = "core.command.open-palette.name";
    /// The description of the core command `open-palette`.
    COMMAND_OPEN_PALETTE_DESCRIPTION = "core.command.open-palette.description";
    /// The name of the core command `toggle-button-bar`.
    COMMAND_TOGGLE_BUTTON_BAR_NAME = "core.command.toggle-button-bar.name";
    /// The description of the core command `toggle-button-bar`.
    COMMAND_TOGGLE_BUTTON_BAR_DESCRIPTION = "core.command.toggle-button-bar.description";
    /// The name of the core command `quit`.
    COMMAND_QUIT_NAME = "core.command.quit.name";
    /// The description of the core command `quit`.
    COMMAND_QUIT_DESCRIPTION = "core.command.quit.description";
    /// A chord macOS keeps for itself; argument `chord`.
    KEYS_RESERVED = "core.keys.reserved";
    /// A change bound a chord to a command that is gone; argument `chord`.
    KEYS_DROPPED_UNKNOWN = "core.keys.dropped.unknown";
    /// A chord was bound twice; argument `chord`.
    KEYS_DROPPED_TWICE = "core.keys.dropped.twice";
    /// The title of the one-time notice: F1 to F12 control the Mac.
    KEYS_FUNCTION_KEYS_TITLE = "core.keys.function-keys.title";
    /// The text of the one-time notice: how to reach F1 to F12.
    KEYS_FUNCTION_KEYS_TEXT = "core.keys.function-keys.text";
    /// The title of the app menu.
    MENU_APP = "core.menu.app";
    /// The title of the file menu.
    MENU_FILE = "core.menu.file";
    /// The title of the edit menu.
    MENU_EDIT = "core.menu.edit";
    /// The title of the selection menu.
    MENU_SELECTION = "core.menu.selection";
    /// The title of the commands menu.
    MENU_COMMANDS = "core.menu.commands";
    /// The title of the view menu.
    MENU_VIEW = "core.menu.view";
    /// The title of the go menu.
    MENU_GO = "core.menu.go";
    /// The title of the window menu.
    MENU_WINDOW = "core.menu.window";
    /// The title of the help menu.
    MENU_HELP = "core.menu.help";
    /// The title of the user-commands menu.
    MENU_USER_COMMANDS = "core.menu.user-commands";
    /// `SourceError::NotFound`.
    SOURCE_NOT_FOUND = "core.source.not-found";
    /// `SourceError::NotAFolder`.
    SOURCE_NOT_A_FOLDER = "core.source.not-a-folder";
    /// `SourceError::PermissionDenied`.
    SOURCE_PERMISSION_DENIED = "core.source.permission-denied";
    /// `SourceError::Gone`.
    SOURCE_GONE = "core.source.gone";
    /// `SourceError::Cancelled`.
    SOURCE_CANCELLED = "core.source.cancelled";
    /// `SourceError::Failed`.
    SOURCE_FAILED = "core.source.failed";
    /// `SourceError::Locked`.
    SOURCE_LOCKED = "core.source.locked";
    /// `SourceError::Charging`.
    SOURCE_CHARGING = "core.source.charging";
    /// `SourceError::Busy`.
    SOURCE_BUSY = "core.source.busy";
    /// `SourceError::Silent`.
    SOURCE_SILENT = "core.source.silent";
    /// `SourceError::Answered`.
    SOURCE_ANSWERED = "core.source.answered";
    /// `SourceError::NotAnswering`.
    SOURCE_NOT_ANSWERING = "core.source.not-answering";
    /// `SourceError::Leaving`.
    SOURCE_LEAVING = "core.source.leaving";
    /// `SourceError::NotMounted`.
    SOURCE_NOT_MOUNTED = "core.source.not-mounted";
    /// `SettingProblem::UnknownKey`.
    SETTING_PROBLEM_UNKNOWN_KEY = "core.setting.problem.unknown-key";
    /// `SettingProblem::WrongType`.
    SETTING_PROBLEM_WRONG_TYPE = "core.setting.problem.wrong-type";
    /// `SettingProblem::NotAnOption`.
    SETTING_PROBLEM_NOT_AN_OPTION = "core.setting.problem.not-an-option";
    /// `SettingProblem::OutOfRange`.
    SETTING_PROBLEM_OUT_OF_RANGE = "core.setting.problem.out-of-range";
    /// The title of the `General` settings section.
    SETTING_SECTION_GENERAL_TITLE = "core.setting.section.general.title";
    /// The description of the `General` settings section.
    SETTING_SECTION_GENERAL_DESCRIPTION = "core.setting.section.general.description";
    /// The title of the `Panels` settings section.
    SETTING_SECTION_PANELS_TITLE = "core.setting.section.panels.title";
    /// The description of the `Panels` settings section.
    SETTING_SECTION_PANELS_DESCRIPTION = "core.setting.section.panels.description";
    /// The title of the `Confirmations` settings section.
    SETTING_SECTION_CONFIRMATIONS_TITLE = "core.setting.section.confirmations.title";
    /// The description of the `Confirmations` settings section.
    SETTING_SECTION_CONFIRMATIONS_DESCRIPTION = "core.setting.section.confirmations.description";
    /// The title of the `Viewer` settings section.
    SETTING_SECTION_VIEWER_TITLE = "core.setting.section.viewer.title";
    /// The description of the `Viewer` settings section.
    SETTING_SECTION_VIEWER_DESCRIPTION = "core.setting.section.viewer.description";
    /// The title of the notice for `SettingsFile::Broken`.
    SETTING_FILE_BROKEN_TITLE = "core.setting.file.broken.title";
    /// The text of the notice for `SettingsFile::Broken`.
    SETTING_FILE_BROKEN_TEXT = "core.setting.file.broken.text";
    /// The title of the notice for `SettingsFile::NewerVersion`.
    SETTING_FILE_NEWER_VERSION_TITLE = "core.setting.file.newer-version.title";
    /// The title of the notice for `SettingsFile::Unreadable`.
    SETTING_FILE_UNREADABLE_TITLE = "core.setting.file.unreadable.title";
    /// The text of the notice for a read-only settings file.
    SETTING_FILE_READ_ONLY_TEXT = "core.setting.file.read-only.text";
    /// The name of `ZoneKind::StartupDisk`.
    ZONE_KIND_STARTUP_DISK = "core.zone.kind.startup-disk";
    /// The name of `ZoneKind::Volume`.
    ZONE_KIND_VOLUME = "core.zone.kind.volume";
    /// The name of `ZoneKind::Phone`.
    ZONE_KIND_PHONE = "core.zone.kind.phone";
    /// The name of `ZoneKind::Remote`.
    ZONE_KIND_REMOTE = "core.zone.kind.remote";
    /// `VolumeKind::Internal` in words.
    VOLUME_INTERNAL = "core.volume.internal";
    /// `VolumeKind::External` in words.
    VOLUME_EXTERNAL = "core.volume.external";
    /// `VolumeKind::Removable` in words.
    VOLUME_REMOVABLE = "core.volume.removable";
    /// `VolumeKind::Network` in words.
    VOLUME_NETWORK = "core.volume.network";
    /// `VolumeKind::DiskImage` in words.
    VOLUME_DISK_IMAGE = "core.volume.disk-image";
    /// The title of the menu item that ejects a zone.
    ZONE_ACT_EJECT = "core.zone-act.eject";
    /// The title of the menu item that unmounts a zone.
    ZONE_ACT_UNMOUNT = "core.zone-act.unmount";
    /// The title of the menu item that mounts a zone.
    ZONE_ACT_MOUNT = "core.zone-act.mount";
    /// `DiskError::InUse` of an eject, the program not named; argument `zone`.
    DISK_IN_USE = "core.disk.in-use";
    /// `DiskError::InUse` of an eject; arguments `zone` and `program`.
    DISK_IN_USE_BY = "core.disk.in-use-by";
    /// `DiskError::InUse` of an unmount, the program not named; argument `zone`.
    DISK_NOT_UNMOUNTED = "core.disk.not-unmounted";
    /// `DiskError::InUse` of an unmount; arguments `zone` and `program`.
    DISK_NOT_UNMOUNTED_BY = "core.disk.not-unmounted-by";
    /// `DiskError::InUse` of a mount; argument `zone`.
    DISK_BUSY = "core.disk.busy";
    /// `DiskError::Refused`; arguments `zone` and `detail`.
    DISK_REFUSED = "core.disk.refused";
    /// `DiskError::NoAnswer` and `DiskError::Cancelled`; argument `zone`.
    DISK_NO_ANSWER = "core.disk.no-answer";
    /// `DiskError::Gone`; argument `zone`.
    DISK_GONE = "core.disk.gone";
    /// `DiskError::Development`; argument `zone`.
    DISK_DEVELOPMENT = "core.disk.development";
    /// `DiskError::Unsupported`, an act not offered for the zone; argument `zone`.
    ERROR_ZONE_ACT_NOT_OFFERED = "core.error.zone-act-not-offered";
    /// `CommandError::ZoneInUse`; arguments `zone` and `operation`, a list of the running operation's title.
    ERROR_ZONE_IN_USE = "core.error.zone-in-use";
    /// `CommandError::DiskBusy`; argument `zone`, the zone something is being done to.
    ERROR_DISK_BUSY = "core.error.disk-busy";
    /// `CommandError::NeedsTheUser`, an answer that is the user's alone; argument `question`, the question that stays.
    ERROR_NEEDS_THE_USER = "core.error.needs-the-user";
    /// `CommandError::AgentConnected`.
    ERROR_AGENT_CONNECTED = "core.error.agent-connected";
    /// `CommandError::NoAgent`.
    ERROR_NO_AGENT = "core.error.no-agent";
    /// `CommandError::ControlOff`.
    ERROR_CONTROL_OFF = "core.error.control-off";
    /// `CommandError::ControlUnavailable`; argument `detail`.
    ERROR_CONTROL_UNAVAILABLE = "core.error.control-unavailable";
    /// `CommandError::JournalUnreadable`; argument `detail`.
    ERROR_JOURNAL_UNREADABLE = "core.error.journal-unreadable";
    /// The report's line of a question the agent answered; arguments `question` and `answer`, each a list of one text.
    REPORT_ANSWERED_BY_AGENT = "core.report.answered-by-agent";
    /// An agent named an entry the panel does not list; argument `name`.
    AGENT_REFUSED_NOT_LISTED = "core.agent.refused.not-listed";
    /// An agent named an entry that two or more rows show; argument `name`.
    AGENT_REFUSED_AMBIGUOUS_NAME = "core.agent.refused.ambiguous-name";
    /// An agent named a place no tab shows; argument `name`.
    AGENT_REFUSED_NO_SUCH_ZONE = "core.agent.refused.no-such-zone";
    /// An agent named a place that two or more tabs show; argument `name`.
    AGENT_REFUSED_AMBIGUOUS_ZONE = "core.agent.refused.ambiguous-zone";
    /// An agent asked for what only the user may do, or what is not built.
    AGENT_REFUSED_NOT_EXPOSED = "core.agent.refused.not-exposed";
    /// An agent named a command that does not exist; argument `command`.
    AGENT_REFUSED_UNKNOWN_COMMAND = "core.agent.refused.unknown-command";
    /// An agent answered when no question is shown.
    AGENT_REFUSED_NO_QUESTION = "core.agent.refused.no-question";
    /// An agent cancelled when no operation is running.
    AGENT_REFUSED_NO_OPERATION = "core.agent.refused.no-operation";
    /// An agent picked when no list is open.
    AGENT_REFUSED_NO_PICKER = "core.agent.refused.no-picker";
    /// An agent's call after its session ended.
    AGENT_REFUSED_DISCONNECTED = "core.agent.refused.disconnected";
    /// The agent's command that read the window.
    AGENT_TOOL_READ_WINDOW = "core.agent.tool.read-window";
    /// The agent's command that read an operation's report.
    AGENT_TOOL_READ_REPORT = "core.agent.tool.read-report";
    /// The agent's command that read the list of its own commands.
    AGENT_TOOL_READ_LOG = "core.agent.tool.read-log";
    /// The agent's command that read the debug journal.
    AGENT_TOOL_READ_TRACE = "core.agent.tool.read-trace";
    /// The agent's command that listed the commands it may run.
    AGENT_TOOL_LIST_COMMANDS = "core.agent.tool.list-commands";
    /// The agent's command that ran a command.
    AGENT_TOOL_RUN_COMMAND = "core.agent.tool.run-command";
    /// The agent's command that opened a place.
    AGENT_TOOL_OPEN_ZONE = "core.agent.tool.open-zone";
    /// The agent's command that opened a folder.
    AGENT_TOOL_OPEN = "core.agent.tool.open";
    /// The agent's command that went up a folder.
    AGENT_TOOL_OPEN_PARENT = "core.agent.tool.open-parent";
    /// The agent's command that switched panels.
    AGENT_TOOL_ACTIVATE_PANEL = "core.agent.tool.activate-panel";
    /// The agent's command that moved the cursor.
    AGENT_TOOL_PUT_CURSOR = "core.agent.tool.put-cursor";
    /// The agent's command that selected entries.
    AGENT_TOOL_SELECT = "core.agent.tool.select";
    /// The agent's command that filtered a panel.
    AGENT_TOOL_FILTER = "core.agent.tool.filter";
    /// The agent's command that picked an item of the open list.
    AGENT_TOOL_PICK = "core.agent.tool.pick";
    /// The agent's command that answered the question.
    AGENT_TOOL_ANSWER = "core.agent.tool.answer";
    /// The agent's command that cancelled an operation.
    AGENT_TOOL_CANCEL_OPERATION = "core.agent.tool.cancel-operation";
    /// The agent's command that waited for a state of the window.
    AGENT_TOOL_WAIT_UNTIL = "core.agent.tool.wait-until";
    /// The label of Cancel.
    ANSWER_CANCEL_LABEL = "core.answer.cancel.label";
    /// The label of the Trash delete's confirm.
    ANSWER_TRASH_LABEL = "core.answer.trash.label";
    /// The letter of the Trash delete's confirm.
    ANSWER_TRASH_KEY = "core.answer.trash.key";
    /// The label of the permanent delete's confirm.
    ANSWER_DELETE_LABEL = "core.answer.delete.label";
    /// The letter of the permanent delete's confirm.
    ANSWER_DELETE_KEY = "core.answer.delete.key";
    /// The title of the Trash delete's question (plural on `count`).
    QUESTION_TRASH_TITLE = "core.question.trash.title";
    /// The title of the permanent delete's question (plural on `count`).
    QUESTION_DELETE_TITLE = "core.question.delete.title";
    /// The danger of a permanent delete, said in words.
    QUESTION_DELETE_DANGER = "core.question.delete.danger";
    /// The total size of the items a question is about; argument `size`.
    QUESTION_SIZE = "core.question.size";
    /// The names a question left out; argument `count`.
    QUESTION_MORE_NAMES = "core.question.more-names";
    /// The label of a copy's confirm.
    ANSWER_COPY_LABEL = "core.answer.copy.label";
    /// The letter of a copy's confirm.
    ANSWER_COPY_KEY = "core.answer.copy.key";
    /// The label of a move's confirm.
    ANSWER_MOVE_LABEL = "core.answer.move.label";
    /// The letter of a move's confirm.
    ANSWER_MOVE_KEY = "core.answer.move.key";
    /// The title of the copy's question (plural on `count`).
    QUESTION_COPY_TITLE = "core.question.copy.title";
    /// The title of the move's question (plural on `count`).
    QUESTION_MOVE_TITLE = "core.question.move.title";
    /// The title of the question before a copy by dropping (plural on `count`).
    QUESTION_DROP_COPY_TITLE = "core.question.drop-copy.title";
    /// The title of the question before a move by dropping (plural on `count`).
    QUESTION_DROP_MOVE_TITLE = "core.question.drop-move.title";
    /// The label of Replace.
    ANSWER_REPLACE_LABEL = "core.answer.replace.label";
    /// The letter of Replace.
    ANSWER_REPLACE_KEY = "core.answer.replace.key";
    /// The label of Skip.
    ANSWER_SKIP_LABEL = "core.answer.skip.label";
    /// The letter of Skip.
    ANSWER_SKIP_KEY = "core.answer.skip.key";
    /// The label of Keep both.
    ANSWER_KEEP_BOTH_LABEL = "core.answer.keep-both.label";
    /// The letter of Keep both.
    ANSWER_KEEP_BOTH_KEY = "core.answer.keep-both.key";
    /// The label of Rename the existing.
    ANSWER_RENAME_EXISTING_LABEL = "core.answer.rename-existing.label";
    /// The letter of Rename the existing.
    ANSWER_RENAME_EXISTING_KEY = "core.answer.rename-existing.key";
    /// The label of Replace if older.
    ANSWER_REPLACE_IF_OLDER_LABEL = "core.answer.replace-if-older.label";
    /// The letter of Replace if older.
    ANSWER_REPLACE_IF_OLDER_KEY = "core.answer.replace-if-older.key";
    /// The label of Replace if the size differs.
    ANSWER_REPLACE_IF_SIZE_DIFFERS_LABEL = "core.answer.replace-if-size-differs.label";
    /// The letter of Replace if the size differs.
    ANSWER_REPLACE_IF_SIZE_DIFFERS_KEY = "core.answer.replace-if-size-differs.key";
    /// The label of Resume.
    ANSWER_RESUME_LABEL = "core.answer.resume.label";
    /// The letter of Resume.
    ANSWER_RESUME_KEY = "core.answer.resume.key";
    /// The label of Compare.
    ANSWER_COMPARE_LABEL = "core.answer.compare.label";
    /// The letter of Compare.
    ANSWER_COMPARE_KEY = "core.answer.compare.key";
    /// The label of Retry.
    ANSWER_RETRY_LABEL = "core.answer.retry.label";
    /// The letter of Retry.
    ANSWER_RETRY_KEY = "core.answer.retry.key";
    /// The label of Skip all.
    ANSWER_SKIP_ALL_LABEL = "core.answer.skip-all.label";
    /// The letter of Skip all.
    ANSWER_SKIP_ALL_KEY = "core.answer.skip-all.key";
    /// The label of the "for all" check box.
    QUESTION_FOR_ALL_LABEL = "core.question.for-all.label";
    /// The letter of the "for all" check box.
    QUESTION_FOR_ALL_KEY = "core.question.for-all.key";
    /// The title of a conflict question; argument `name`.
    QUESTION_CONFLICT_TITLE = "core.question.conflict.title";
    /// The title of the question before an old item is deleted to make room for the new one; argument `name`.
    QUESTION_DELETE_FIRST_TITLE = "core.question.delete-first.title";
    /// Why it has to be, and what a stop would cost; arguments `name` and `zone`.
    QUESTION_DELETE_FIRST_MESSAGE = "core.question.delete-first.message";
    /// The label of its Replace.
    ANSWER_DELETE_FIRST_LABEL = "core.answer.delete-first.label";
    /// The letter of its Replace.
    ANSWER_DELETE_FIRST_KEY = "core.answer.delete-first.key";
    /// The title of an error question; argument `name`.
    QUESTION_ERROR_TITLE = "core.question.error.title";
    /// The title of the question for a locked item; argument `name`.
    QUESTION_PROTECTED_LOCKED_TITLE = "core.question.protected.locked.title";
    /// What replacing a locked item does.
    QUESTION_PROTECTED_LOCKED_MESSAGE = "core.question.protected.locked.message";
    /// The title of the question for a read-only item; argument `name`.
    QUESTION_PROTECTED_READ_ONLY_TITLE = "core.question.protected.read-only.title";
    /// What replacing a read-only item does.
    QUESTION_PROTECTED_READ_ONLY_MESSAGE = "core.question.protected.read-only.message";
    /// The title of the question for another user's item; argument `name`.
    QUESTION_PROTECTED_NOT_OWNER_TITLE = "core.question.protected.not-owner.title";
    /// Why another user's item can only be skipped.
    QUESTION_PROTECTED_NOT_OWNER_MESSAGE = "core.question.protected.not-owner.message";
    /// The label of Replace in the question for a locked or read-only item.
    QUESTION_PROTECTED_YES_LABEL = "core.question.protected.yes.label";
    /// The letter of Replace in the question for a locked or read-only item.
    QUESTION_PROTECTED_YES_KEY = "core.question.protected.yes.key";
    /// The label of Skip in the question for a locked or read-only item.
    QUESTION_PROTECTED_NO_LABEL = "core.question.protected.no.label";
    /// The letter of Skip in the question for a locked or read-only item.
    QUESTION_PROTECTED_NO_KEY = "core.question.protected.no.key";
    /// A skip because the existing item is not older; argument `name`.
    REPORT_SKIPPED_NOT_OLDER = "core.report.skipped.not-older";
    /// A skip because a date is unknown; argument `name`.
    REPORT_SKIPPED_DATE_UNKNOWN = "core.report.skipped.date-unknown";
    /// A skip because the sizes are the same; argument `name`.
    REPORT_SKIPPED_SAME_SIZE = "core.report.skipped.same-size";
    /// A skip because a size is unknown; argument `name`.
    REPORT_SKIPPED_SIZE_UNKNOWN = "core.report.skipped.size-unknown";
    /// A skip because the existing file cannot be resumed; argument `name`.
    REPORT_SKIPPED_NOT_RESUMABLE = "core.report.skipped.not-resumable";
    /// A skip because the two items differ in kind; argument `name`.
    REPORT_SKIPPED_KIND_DIFFERS = "core.report.skipped.kind-differs";
    /// An item not replaced, as it may be one file with another; arguments `name`, `other` and `zone`.
    REPORT_SKIPPED_ONE_FILE = "core.report.skipped.one-file";
    /// A folder nothing was put into, nor renamed for another item, as it may be one folder with another entry;
    /// arguments `name`, `other` and `zone`.
    REPORT_SKIPPED_ONE_FOLDER = "core.report.skipped.one-folder";
    /// An item not replaced, as another one has exactly its name; arguments `name`, `other` and `zone`.
    REPORT_SKIPPED_TWIN = "core.report.skipped.twin";
    /// An item not replaced, as the zone does not call it by the name it is listed under; arguments `name` and `zone`.
    REPORT_SKIPPED_NOT_ITS_NAME = "core.report.skipped.not-its-name";
    /// A folder nothing was merged into, as it is listed under a name that is not its own; arguments `name` and `zone`.
    REPORT_SKIPPED_NOT_ITS_NAME_FOLDER = "core.report.skipped.not-its-name-folder";
    /// An item a delete to the Trash removed permanently, after the no-Trash question was confirmed; argument `name`.
    REPORT_DELETED_PERMANENTLY = "core.report.deleted-permanently";
    /// An item the Trash could not take; arguments `name` and `detail` (the system's words).
    REPORT_TRASH_UNAVAILABLE = "core.report.trash-unavailable";
    /// An item refused: the disk does not take a character of its name; arguments `name` and `character`.
    REPORT_REFUSED_INVALID_CHARACTER = "core.report.refused.invalid-character";
    /// An item refused: its name is too long for the disk; arguments `name` and `max` (a count).
    REPORT_REFUSED_NAME_TOO_LONG = "core.report.refused.name-too-long";
    /// An item refused: its name would be another item's on the disk; arguments `name` and `with`.
    REPORT_REFUSED_CASE_CLASH = "core.report.refused.case-clash";
    /// A link refused: the destination's zone gets no links; arguments `name` and `zone`.
    REPORT_REFUSED_LINK = "core.report.refused.link";
    /// A folder at which another disk is mounted, left alone; argument `name`.
    REPORT_REFUSED_MOUNT_POINT = "core.report.refused.mount-point";
    /// An item refused: it is larger than the disk takes; arguments `name` and `max` (a size).
    REPORT_REFUSED_TOO_LARGE = "core.report.refused.too-large";
    /// An item whose act failed; arguments `name` and `kind`.
    REPORT_FAILED_FAILED = "core.report.failed.failed";
    /// An item whose copy was cancelled; argument `name`.
    REPORT_FAILED_CANCELLED = "core.report.failed.cancelled";
    /// An item not written because an item of its name appeared; argument `name`.
    REPORT_FAILED_EXISTS = "core.report.failed.exists";
    /// An item a Replace did not replace, as it changed again after every answer; argument `name`, its own.
    REPORT_FAILED_BEING_WRITTEN = "core.report.failed.being-written";
    /// An item not written because the old one is listed on after it was deleted; arguments `name` and `zone`.
    REPORT_FAILED_STILL_LISTED = "core.report.failed.still-listed";
    /// An old file that had to go first, and the new one was not written; argument `name`, the old one's.
    REPORT_DELETED_FIRST = "core.report.deleted-first";
    /// As `REPORT_DELETED_FIRST`, where nobody said whether the new one was written.
    REPORT_DELETED_FIRST_UNKNOWN = "core.report.deleted-first.unknown";
    /// An item that did not fit on the disk; argument `name`.
    REPORT_FAILED_NO_SPACE = "core.report.failed.no-space";
    /// An item not written for want of permission; argument `name`.
    REPORT_FAILED_PERMISSION_DENIED = "core.report.failed.permission-denied";
    /// An item not finished because its zone went away; argument `name`.
    REPORT_FAILED_GONE = "core.report.failed.gone";
    /// An item not finished because its zone stopped answering; arguments `name` and `zone`.
    REPORT_FAILED_SILENT = "core.report.failed.silent";
    /// An item larger than its zone takes; arguments `name` and `zone`.
    REPORT_FAILED_TOO_LARGE = "core.report.failed.too-large";
    /// An item its zone has no way to act on; arguments `name` and `zone`.
    REPORT_FAILED_UNSUPPORTED = "core.report.failed.unsupported";
    /// An act whose result nobody knows: it may be done or not; arguments `name` and `zone`.
    REPORT_UNKNOWN = "core.report.unknown";
    /// A copy that lost some of its metadata; arguments `name` and `lost` (a list of `core.metadata.*` texts).
    REPORT_KEPT_PARTLY = "core.report.kept-partly";
    /// What the destination disk keeps of no file and a copy lost, each said once a run; argument `lost` (a list of
    /// `core.disk-keeps.*` texts).
    REPORT_KEPT_PARTLY_DISK = "core.report.kept-partly-disk";
    /// `Metadata::Permissions` as the disk keeps it of no file, a part of `core.report.kept-partly-disk`.
    DISK_KEEPS_PERMISSIONS = "core.disk-keeps.permissions";
    /// `Metadata::Owner`, as the disk keeps it of no file.
    DISK_KEEPS_OWNERS = "core.disk-keeps.owners";
    /// `Metadata::Acl`, as the disk keeps it of no file.
    DISK_KEEPS_ACL = "core.disk-keeps.acl";
    /// The locked flag (`MetadataFacts::LOCKED`), as the disk keeps it of no file.
    DISK_KEEPS_LOCKED = "core.disk-keeps.locked";
    /// The hidden flag (`MetadataFacts::HIDDEN`), as the disk keeps it of no file.
    DISK_KEEPS_HIDDEN = "core.disk-keeps.hidden";
    /// The user flags but those two, as the disk keeps them of no file.
    DISK_KEEPS_OTHER_FLAGS = "core.disk-keeps.other-flags";
    /// `Metadata::Flags` where nobody knows which, as the disk keeps them of no file.
    DISK_KEEPS_FLAGS = "core.disk-keeps.flags";
    /// An item `._x` not written beside its `x`, whose marks it would turn into; arguments `name` and `of`.
    REPORT_SKIPPED_SIDECAR = "core.report.skipped.sidecar";
    /// An item not removed or replaced, as macOS would remove the file `._x` of its own beside it; arguments `name`
    /// and `sidecar`.
    REPORT_FAILED_BESIDE_SIDECAR = "core.report.failed.beside-sidecar";
    /// A locked item a delete left alone, never unlocking it; argument `name`.
    REPORT_FAILED_LOCKED = "core.report.failed.locked";
    /// A locked item a Replace did not replace, whose lock was taken off for it and could not be set back; argument
    /// `name`.
    REPORT_FAILED_LEFT_UNLOCKED = "core.report.failed.left-unlocked";
    /// A FIFO, a socket or a device an operation left alone, never opening it; argument `name`.
    REPORT_FAILED_SPECIAL = "core.report.failed.special";
    /// An item skipped because it changed after the plan checked it; argument `name`.
    REPORT_SKIPPED_CHANGED = "core.report.skipped.changed";
    /// An existing item renamed to make room for a copy that then did not take its name; arguments `name` and `kept`
    /// (where the item is now).
    REPORT_KEPT_RENAMED = "core.report.kept.renamed";
    /// A folder a permanent delete kept because it was not empty when its turn came; argument `name`.
    REPORT_KEPT_NEW_ITEMS = "core.report.kept.new-items";
    /// A `._x` with marks a delete took as a part of its `x`, which stays, and so does it; arguments `name` and `of`.
    REPORT_KEPT_MARKS = "core.report.kept.marks";
    /// An emptied folder a move kept, as its delete could take what another entry lists; arguments `name`, `other` and
    /// `zone`.
    REPORT_KEPT_ONE_FOLDER = "core.report.kept.one-folder";
    /// A folder that could not be listed again after a delete, so that nobody saw what went; arguments `name` and `zone`.
    REPORT_NOT_LOOKED_AGAIN = "core.report.not-looked-again";
    /// A list that was written and not read back as it was sent; arguments `name` and `zone`.
    REPORT_FAILED_LIST_NOT_SURE = "core.report.failed.list-not-sure";
    /// An item renamed or moved that may have been one file with another, which is left; arguments `name`, `other` and
    /// `zone`.
    REPORT_ONE_FILE_TAKEN = "core.report.one-file-taken";
    /// A copy whose read-back did not match its source; argument `name`.
    REPORT_FAILED_VERIFY = "core.report.failed.verify";
    /// A Keep both or a Rename the existing that found no free name; argument `name`.
    REPORT_FAILED_NO_FREE_NAME = "core.report.failed.no-free-name";
    /// A copy whose size was not the one planned: the source changed while it was copied; argument `name`.
    REPORT_FAILED_CHANGED = "core.report.failed.changed";
    /// An existing item another user owns, skipped without a question; argument `name`.
    REPORT_SKIPPED_NOT_OWNER = "core.report.skipped.not-owner";
    /// An item the user chose to skip; argument `name`.
    REPORT_SKIPPED_ANSWERED = "core.report.skipped.answered";
    /// A Rename the existing refused: the existing item's name is not UTF-8, so numbering it would change it; argument
    /// `name`.
    REPORT_FAILED_NOT_RENAMED = "core.report.failed.not-renamed";
    /// A change of case the disk answered as done and did not take, nor by a hidden name; argument `name`.
    REPORT_FAILED_CASE_NOT_TAKEN = "core.report.failed.case-not-taken";
    /// The item a Replace swapped out, which could not be removed and stays at `kept` (a path); argument `name`.
    REPORT_KEPT_REPLACED = "core.report.kept.replaced";
    /// The item a Replace swapped out, not removed, which is no longer where it was put and is not found; argument
    /// `name`.
    REPORT_KEPT_REPLACED_UNKNOWN = "core.report.kept.replaced-unknown";
    /// As `REPORT_KEPT_REPLACED_UNKNOWN`, for an item whose lock was taken off for the Replace: it could not be set
    /// back; argument `name`.
    REPORT_KEPT_REPLACED_UNKNOWN_UNLOCKED = "core.report.kept.replaced-unknown-unlocked";
    /// A moved item whose source changed after its copy began: the copy is at the destination, the source kept;
    /// argument `name`.
    REPORT_KEPT_SOURCE_CHANGED = "core.report.kept.source-changed";
    /// A moved item whose copy is whole and whose source's disk went before the source was to go, so it stays on that
    /// disk; argument `name`.
    REPORT_KEPT_SOURCE_DISK_GONE = "core.report.kept.source-disk-gone";
    /// A moved item whose copy is whole and whose source could not be removed; arguments `name` and `why` (a list of
    /// one `core.report.why.*` text).
    REPORT_KEPT_SOURCE_NOT_REMOVED = "core.report.kept.source-not-removed";
    /// An emptied folder that a move could not remove; arguments as of `REPORT_KEPT_SOURCE_NOT_REMOVED`.
    REPORT_KEPT_FOLDER_NOT_REMOVED = "core.report.kept.folder-not-removed";
    /// Why a source was kept: its zone did not permit it; no argument.
    REPORT_WHY_PERMISSION_DENIED = "core.report.why.permission-denied";
    /// Its zone has no way to remove it; argument `zone`.
    REPORT_WHY_UNSUPPORTED = "core.report.why.unsupported";
    /// Its zone stopped answering before the removal was sent; argument `zone`.
    REPORT_WHY_SILENT = "core.report.why.silent";
    /// Its zone went away before the removal was sent; no argument.
    REPORT_WHY_GONE = "core.report.why.gone";
    /// Any other error; argument `kind`.
    REPORT_WHY_FAILED = "core.report.why.failed";
    /// The name of the copy could not be written to the disk for good; no argument.
    REPORT_WHY_NOT_SETTLED = "core.report.why.not-settled";
    /// A moved item whose copy is at the destination when the run ended before its source was to go; argument `name`.
    REPORT_KEPT_SOURCE_STOPPED = "core.report.kept.source-stopped";
    /// A copy's unfinished part that could not be removed and stays hidden at `kept` (a path); argument `name`.
    REPORT_KEPT_TEMPORARY = "core.report.kept.temporary";
    /// Another program's file that came to the hidden name of a copy's unfinished part, left at `kept` (a path);
    /// argument `name`.
    REPORT_KEPT_ANOTHER = "core.report.kept.another";
    /// An item whose new case the disk did not take, which could not get its first name back and stays at `kept` (a
    /// path); argument `name`, its first one.
    REPORT_KEPT_CASE_NOT_TAKEN = "core.report.kept.case-not-taken";
    /// An empty file of ours that held a name on a disk and could not be removed; argument `name`, its own.
    REPORT_LEFT_EMPTY = "core.report.left-empty";
    /// Where the old item of a Replace that stopped is; arguments `name` and `old` (a path).
    REPORT_LEFT_ASIDE = "core.report.left-aside";
    /// The old item of a Replace, or an existing one that was to make room, after an act that nobody can tell the end of:
    /// it is at one of two paths; arguments `name`, `one` and `other` (paths).
    REPORT_LEFT_EITHER = "core.report.left-either";
    /// What a stopped write may have left; arguments `name`, `zone` and `left`.
    REPORT_LEFT_UNFINISHED = "core.report.left-unfinished";
    /// Where both files of a replacement that was not finished are; arguments `name`, `zone`, `old` and `new`.
    REPORT_LEFT_REPLACING = "core.report.left-replacing";
    /// A file whose rename was not answered, or not proved: it is at one of two paths; arguments `name`, `zone`, `one`
    /// and `other`.
    REPORT_ONE_OF_TWO = "core.report.one-of-two";
    /// `Metadata::Modified`, as a part of a sentence.
    METADATA_MODIFIED = "core.metadata.modified";
    /// `Metadata::Created`.
    METADATA_CREATED = "core.metadata.created";
    /// `Metadata::Permissions`.
    METADATA_PERMISSIONS = "core.metadata.permissions";
    /// `Metadata::Owner`.
    METADATA_OWNER = "core.metadata.owner";
    /// `Metadata::Acl`.
    METADATA_ACL = "core.metadata.acl";
    /// `Metadata::ExtendedAttributes`.
    METADATA_EXTENDED_ATTRIBUTES = "core.metadata.extended-attributes";
    /// `Metadata::Tags`.
    METADATA_TAGS = "core.metadata.tags";
    /// `Metadata::Quarantine`.
    METADATA_QUARANTINE = "core.metadata.quarantine";
    /// `Metadata::Flags`, where nobody knows which.
    METADATA_FLAGS = "core.metadata.flags";
    /// The locked flag (`MetadataFacts::LOCKED`) of `Metadata::Flags`.
    METADATA_LOCKED = "core.metadata.locked";
    /// The hidden flag (`MetadataFacts::HIDDEN`) of `Metadata::Flags`.
    METADATA_HIDDEN = "core.metadata.hidden";
    /// The user flags of `Metadata::Flags` but those two.
    METADATA_OTHER_FLAGS = "core.metadata.other-flags";
    /// The settings screen's row for the permanent delete: its label.
    CONFIRM_ALWAYS_PERMANENT_DELETE_LABEL = "core.confirm.always.permanent-delete.label";
    /// Why a permanent delete is always asked.
    CONFIRM_ALWAYS_PERMANENT_DELETE_REASON = "core.confirm.always.permanent-delete.reason";
    /// The settings screen's row for a conflict: its label.
    CONFIRM_ALWAYS_CONFLICT_LABEL = "core.confirm.always.conflict.label";
    /// Why a conflict is always asked.
    CONFIRM_ALWAYS_CONFLICT_REASON = "core.confirm.always.conflict.reason";
    /// The settings screen's row for a protected item: its label.
    CONFIRM_ALWAYS_PROTECTED_LABEL = "core.confirm.always.protected.label";
    /// Why a protected item is always asked.
    CONFIRM_ALWAYS_PROTECTED_REASON = "core.confirm.always.protected.reason";
    /// A required field left empty.
    FIELD_PROBLEM_EMPTY = "core.field.problem.empty";
    /// A name holding `/` or NUL.
    FIELD_PROBLEM_SLASH = "core.field.problem.slash";
    /// A name that is `.` or `..`.
    FIELD_PROBLEM_DOT_NAME = "core.field.problem.dot-name";
    /// A name over 255 bytes.
    FIELD_PROBLEM_TOO_LONG = "core.field.problem.too-long";
    /// A name already in the folder; argument `name`.
    FIELD_PROBLEM_TAKEN = "core.field.problem.taken";
    /// A pattern with no mask.
    FIELD_PROBLEM_PATTERN_EMPTY = "core.field.problem.pattern.empty";
    /// A pattern with more than one `|`.
    FIELD_PROBLEM_PATTERN_TWO_BARS = "core.field.problem.pattern.two-bars";
    /// A pattern with an empty mask between `;` or around `|`.
    FIELD_PROBLEM_PATTERN_EMPTY_MASK = "core.field.problem.pattern.empty-mask";
    /// `DestinationProblem::Empty`.
    FIELD_PROBLEM_DESTINATION_EMPTY = "core.field.problem.destination.empty";
    /// `DestinationProblem::NotAFolder`.
    FIELD_PROBLEM_DESTINATION_NOT_A_FOLDER = "core.field.problem.destination.not-a-folder";
    /// `DestinationProblem::Missing`.
    FIELD_PROBLEM_DESTINATION_MISSING = "core.field.problem.destination.missing";
    /// `GoToProblem::Empty`.
    FIELD_PROBLEM_GO_TO_EMPTY = "core.field.problem.go-to.empty";
    /// `GoToProblem::OtherUser`.
    FIELD_PROBLEM_GO_TO_OTHER_USER = "core.field.problem.go-to.other-user";
    /// `GoToProblem::Url`.
    FIELD_PROBLEM_GO_TO_URL = "core.field.problem.go-to.url";
    /// `GoToProblem::OutsideZones`.
    FIELD_PROBLEM_GO_TO_OUTSIDE_ZONES = "core.field.problem.go-to.outside-zones";
    /// Go to folder asked again: nothing is at the path typed.
    FIELD_PROBLEM_GO_TO_MISSING = "core.field.problem.go-to.missing";
    /// The label of the transfer's destination field.
    FIELD_DESTINATION_LABEL = "core.field.destination.label";
    /// The label of the transfer's "Verify" check box.
    FIELD_VERIFY_LABEL = "core.field.verify.label";
    /// The label of the name question's field.
    FIELD_NAME_LABEL = "core.field.name.label";
    /// The name a new folder starts with.
    NAME_NEW_FOLDER = "core.name.new-folder";
    /// The name a new file starts with.
    NAME_NEW_FILE = "core.name.new-file";
    /// The title of the name question for a new folder.
    QUESTION_NAME_NEW_FOLDER_TITLE = "core.question.name.new-folder.title";
    /// The title of the name question for a new file.
    QUESTION_NAME_NEW_FILE_TITLE = "core.question.name.new-file.title";
    /// The title of the name question for a rename.
    QUESTION_NAME_RENAME_TITLE = "core.question.name.rename.title";
    /// The title of the name question for a copy under a new name.
    QUESTION_NAME_COPY_AS_TITLE = "core.question.name.copy-as.title";
    /// The title of the name question of a move into a new folder.
    QUESTION_NAME_MOVE_TO_NEW_FOLDER_TITLE = "core.question.name.move-to-new-folder.title";
    /// Its message: the items moved; `count` (plural) and `name`, the first one.
    QUESTION_NAME_MOVE_TO_NEW_FOLDER_MESSAGE = "core.question.name.move-to-new-folder.message";
    /// The label of a new item's confirm.
    ANSWER_CREATE_LABEL = "core.answer.create.label";
    /// The letter of a new item's confirm.
    ANSWER_CREATE_KEY = "core.answer.create.key";
    /// The label of a rename's confirm.
    ANSWER_RENAME_LABEL = "core.answer.rename.label";
    /// The letter of a rename's confirm.
    ANSWER_RENAME_KEY = "core.answer.rename.key";
    /// The title of the favourites' name dialog that adds a favourite.
    QUESTION_FAVOURITE_ADD_TITLE = "core.question.favourite.add.title";
    /// The title of the favourites' name dialog that renames one.
    QUESTION_FAVOURITE_RENAME_TITLE = "core.question.favourite.rename.title";
    /// The title of the favourites' name dialog of a new group.
    QUESTION_FAVOURITE_GROUP_TITLE = "core.question.favourite.group.title";
    /// The label of an addition's confirm.
    ANSWER_ADD_LABEL = "core.answer.add.label";
    /// The letter of an addition's confirm.
    ANSWER_ADD_KEY = "core.answer.add.key";
    /// The title of the mask dialog that adds matches to the selection.
    QUESTION_SELECT_BY_MASK_TITLE = "core.question.select-by-mask.title";
    /// The title of the mask dialog that removes matches from the selection.
    QUESTION_UNSELECT_BY_MASK_TITLE = "core.question.unselect-by-mask.title";
    /// The title of the quit question.
    QUESTION_QUIT_TITLE = "core.question.quit.title";
    /// The label of the quit question's confirm.
    ANSWER_QUIT_LABEL = "core.answer.quit.label";
    /// The letter of the quit question's confirm.
    ANSWER_QUIT_KEY = "core.answer.quit.key";
    /// The title of the question before the browser is opened.
    QUESTION_OPEN_ADDRESS_TITLE = "core.question.open-address.title";
    /// The title of the question before the mail program is opened.
    QUESTION_OPEN_ADDRESS_MAIL_TITLE = "core.question.open-address.mail-title";
    /// Its message: the whole `address`.
    QUESTION_OPEN_ADDRESS_TEXT = "core.question.open-address.text";
    /// The ASCII form of a host that is not written in it; argument `host`.
    QUESTION_OPEN_ADDRESS_HOST = "core.question.open-address.host";
    /// The label of its confirm.
    ANSWER_OPEN_ADDRESS_LABEL = "core.question.open-address.open";
    /// The label of the confirm that adds matches to the selection.
    ANSWER_SELECT_LABEL = "core.answer.select.label";
    /// The label of the confirm that removes matches from the selection.
    ANSWER_UNSELECT_LABEL = "core.answer.unselect.label";
    /// The title of the mask filter's dialog.
    QUESTION_FILTER_BY_MASK_TITLE = "core.question.filter-by-mask.title";
    /// The label of the mask filter dialog's confirm.
    ANSWER_FILTER_LABEL = "core.answer.filter.label";
    /// The title of the Go to folder dialog.
    QUESTION_GO_TO_TITLE = "core.question.go-to.title";
    /// The label of the Go to folder dialog's field.
    FIELD_GO_TO_LABEL = "core.field.go-to.label";
    /// The placeholder of the Go to folder dialog's field.
    FIELD_GO_TO_PLACEHOLDER = "core.field.go-to.placeholder";
    /// The label of the Go to folder dialog's confirm.
    ANSWER_GO_LABEL = "core.answer.go.label";
    /// The label of the mask dialog's field.
    FIELD_MASK_LABEL = "core.field.mask.label";
    /// The label of the mask dialog's check box that takes folders too.
    FIELD_MASK_FOLDERS_LABEL = "core.field.mask-folders.label";
    /// The hint of the mask dialog's field.
    FIELD_MASK_HINT = "core.field.mask.hint";
    /// The status line after a mask selection: `{mask}`, `{count}` matches, `{selected}` selected (plural on `count`).
    PANEL_MASK_MATCHED = "core.panel.mask.matched";
    /// The status line when a mask matches nothing: `{mask}`, `{selected}` selected.
    PANEL_MASK_NONE = "core.panel.mask.none";
    /// The title of the compare form.
    QUESTION_COMPARE_TITLE = "core.question.compare.title";
    /// The label of the compare form's choice of what else to select.
    FIELD_DIFFER_LABEL = "core.field.differ.label";
    /// The compare form's option that selects nothing more.
    FIELD_DIFFER_OPTION_NONE = "core.field.differ.option.none";
    /// The compare form's option that selects the files of another size.
    FIELD_DIFFER_OPTION_SIZE = "core.field.differ.option.size";
    /// The compare form's option that selects the files of another date.
    FIELD_DIFFER_OPTION_DATE = "core.field.differ.option.date";
    /// The compare form's option that selects the newer of two files.
    FIELD_DIFFER_OPTION_NEWER = "core.field.differ.option.newer";
    /// The label of the compare form's check box that takes folders too.
    FIELD_FOLDERS_TOO_LABEL = "core.field.folders-too.label";
    /// The label of the compare form's check box that ignores the case of names.
    FIELD_IGNORE_CASE_LABEL = "core.field.ignore-case.label";
    /// The status line after a compare: `{count}` entries selected in this panel (plural on `count`).
    PANEL_COMPARED = "core.panel.compared";
    /// The status line when a compare selected nothing in this panel.
    PANEL_COMPARED_NONE = "core.panel.compared.none";
    /// The status line after a list was loaded and some lines matched nothing: `{selected}` selected, `{count}` lines
    /// matched nothing (plural on `count`).
    PANEL_LIST_LOADED = "core.panel.list.loaded";
    /// The status line after a list was loaded and every line matched: `{selected}` selected.
    PANEL_LIST_LOADED_ALL = "core.panel.list.loaded-all";
    /// The status line when the entry a list was loaded from is not a file.
    PANEL_LIST_NOT_A_FILE = "core.panel.list.not-a-file";
    /// The status line when the list is larger than 1 MiB.
    PANEL_LIST_TOO_LARGE = "core.panel.list.too-large";
    /// The status line when the list is not UTF-8 text.
    PANEL_LIST_NOT_TEXT = "core.panel.list.not-text";
    /// The status line when the list could not be read.
    PANEL_LIST_UNREADABLE = "core.panel.list.unreadable";
    /// The status line while a list is read from a place that may take its time.
    PANEL_LIST_READING = "core.panel.list.reading";
    /// The notice when the panel shows no more the folder a list was read for.
    PANEL_LIST_NOT_APPLIED = "core.panel.list.not-applied";
    /// The title of the save form.
    QUESTION_SAVE_SELECTION_TITLE = "core.question.save-selection.title";
    /// The label of the confirm that saves the selection.
    ANSWER_SAVE_LABEL = "core.answer.save.label";
    /// The label of the save form's file name field.
    FIELD_FILE_LABEL = "core.field.file.label";
    /// The label of the save form's choice of what each line holds.
    FIELD_LIST_FORM_LABEL = "core.field.list-form.label";
    /// The save form's option that writes names.
    FIELD_LIST_FORM_OPTION_NAMES = "core.field.list-form.option.names";
    /// The save form's option that writes full paths.
    FIELD_LIST_FORM_OPTION_PATHS = "core.field.list-form.option.paths";
    /// The status line when a selected name cannot be a line of the list.
    PANEL_SAVE_UNLISTABLE = "core.panel.save.unlistable";
    /// The title of the program question; argument `name`.
    QUESTION_PROGRAM_TITLE = "core.question.program.title";
    /// The note of the program question.
    QUESTION_PROGRAM_NOTE = "core.question.program.note";
    /// The label of the confirm that runs a program.
    ANSWER_RUN_LABEL = "core.answer.run.label";
    /// The letter of the confirm that runs a program.
    ANSWER_RUN_KEY = "core.answer.run.key";
    /// The title of the question asking a user command's arguments; argument `name`.
    QUESTION_ASKED_TITLE = "core.question.asked.title";
    /// The label of an asked field; argument `prompt`.
    FIELD_ASKED_LABEL = "core.field.asked.label";
    /// A program that is not there; argument `path`.
    PROGRAM_FAILED_NOT_FOUND = "core.program.failed.not-found";
    /// A program that cannot be run; argument `path`.
    PROGRAM_FAILED_NOT_EXECUTABLE = "core.program.failed.not-executable";
    /// A program that could not be started; argument `path`.
    PROGRAM_FAILED_IO = "core.program.failed.io";
    /// A run refused because a listed path holds a line break: the list file is one path per line.
    PROGRAM_FAILED_LINE_BREAK = "core.program.failed.line-break";
    /// A user command's title in the menus and the key editor; argument `name`.
    COMMAND_USER_NAME = "core.command.user.name";
    /// A user command's description in the key editor; argument `program`.
    COMMAND_USER_DESCRIPTION = "core.command.user.description";
    /// The title of a user command's shown output; arguments `name` and `code`.
    PROGRAM_OUTPUT_TITLE = "core.program.output.title";
    /// The title of a user command's output when a signal ended it; argument `name`.
    PROGRAM_STOPPED_TITLE = "core.program.stopped.title";
    /// The body of a user command's shown output; argument `output`.
    PROGRAM_OUTPUT_BODY = "core.program.output.body";
    /// The title of a user command's dry run; argument `name`.
    PROGRAM_DRY_RUN = "core.program.dry-run";
    /// `CommandError::CommandNotApplicable`; argument `name`.
    ERROR_COMMAND_NOT_APPLICABLE = "core.error.command-not-applicable";
    /// The favourites picker's title.
    PICKER_FAVOURITES = "core.picker.favourites";
    /// The favourites picker's title in a group; argument `group`, its name.
    PICKER_FAVOURITES_GROUP = "core.picker.favourites-group";
    /// The history picker's title.
    PICKER_HISTORY = "core.picker.history";
    /// The recent folders picker's title.
    PICKER_RECENT = "core.picker.recent";
    /// The places picker's title.
    PICKER_PLACES = "core.picker.places";
    /// A picker's item named by a folder or a zone; argument `name`.
    PICKER_NAME = "core.picker.name";
    /// The place `home`.
    PLACE_HOME = "core.place.home";
    /// The place `desktop`.
    PLACE_DESKTOP = "core.place.desktop";
    /// The place `documents`.
    PLACE_DOCUMENTS = "core.place.documents";
    /// The place `downloads`.
    PLACE_DOWNLOADS = "core.place.downloads";
    /// The place `applications`.
    PLACE_APPLICATIONS = "core.place.applications";
    /// The place `root`.
    PLACE_ROOT = "core.place.root";
    /// `CommandError::NoPicker`.
    ERROR_NO_PICKER = "core.error.no-picker";
    /// `CommandError::UnknownPickerItem`.
    ERROR_UNKNOWN_PICKER_ITEM = "core.error.unknown-picker-item";
    /// `CommandError::PlaceMissing`.
    ERROR_PLACE_MISSING = "core.error.place-missing";
    /// A favourite's menu: opens it in the other panel.
    MENU_FAVOURITE_OPEN_IN_OTHER = "core.menu.favourite.open-in-other";
    /// A favourite's menu: renames it.
    MENU_FAVOURITE_RENAME = "core.menu.favourite.rename";
    /// A favourite's menu: removes it.
    MENU_FAVOURITE_REMOVE = "core.menu.favourite.remove";
    /// The favourites file did not read; the next save keeps it aside.
    FAVOURITES_BROKEN = "core.favourites.broken";
    /// Favourites removed as their folders are gone; argument `names`, a list of `core.picker.name` texts.
    FAVOURITES_REMOVED = "core.favourites.removed";
    /// `CommandError::UnknownFavourite`.
    ERROR_UNKNOWN_FAVOURITE = "core.error.unknown-favourite";
    /// `CommandError::FavouritesReadOnly`.
    ERROR_FAVOURITES_READ_ONLY = "core.error.favourites-read-only";
    /// `CommandError::FavouritesUnwritable`; argument `detail`.
    ERROR_FAVOURITES_UNWRITABLE = "core.error.favourites-unwritable";
    /// `CommandError::FavouriteLetterTaken`; argument `letter`.
    ERROR_FAVOURITE_LETTER_TAKEN = "core.error.favourite-letter-taken";
    /// `CommandError::FavouriteLetterInvalid`.
    ERROR_FAVOURITE_LETTER_INVALID = "core.error.favourite-letter-invalid";
    /// `CommandError::GroupInGroup`.
    ERROR_GROUP_IN_GROUP = "core.error.group-in-group";
    /// The breakdown's title; argument `name`, the folder shown.
    BREAKDOWN_TITLE = "core.breakdown.title";
    /// The breakdown's line of the lines past the 500th (plural on `count`).
    BREAKDOWN_OTHERS = "core.breakdown.others";
    /// The breakdown of a folder that holds nothing.
    BREAKDOWN_EMPTY = "core.breakdown.empty";
    /// The breakdown of a folder that could not be listed.
    BREAKDOWN_UNREADABLE = "core.breakdown.unreadable";
    /// `CommandError::NotOnDisk`; argument `zone`.
    ERROR_NOT_ON_DISK = "core.error.not-on-disk";
    /// `CommandError::UnknownLine`; argument `line`.
    ERROR_UNKNOWN_LINE = "core.error.unknown-line";
    /// A user command's program that is not an absolute path.
    FIELD_PROGRAM_NOT_ABSOLUTE = "core.field.program.not-absolute";
    /// A user command's fixed folder that is not an absolute path.
    FIELD_FOLDER_NOT_ABSOLUTE = "core.field.folder.not-absolute";
    /// A user command's program or fixed folder whose path is not valid UTF-8 text.
    FIELD_PATH_NOT_UTF8 = "core.field.path.not-utf8";
    /// An asked placeholder without a prompt.
    FIELD_PROMPT_EMPTY = "core.field.prompt.empty";
    /// A button that runs something a button cannot run.
    FIELD_RUNS_INVALID = "core.field.runs.invalid";
    /// The editor's label of the `cursor-path` placeholder.
    PLACEHOLDER_CURSOR_PATH = "core.placeholder.cursor-path";
    /// The editor's label of the `cursor-name` placeholder.
    PLACEHOLDER_CURSOR_NAME = "core.placeholder.cursor-name";
    /// The editor's label of the `selected-paths` placeholder.
    PLACEHOLDER_SELECTED_PATHS = "core.placeholder.selected-paths";
    /// The editor's label of the `selected-list-file` placeholder.
    PLACEHOLDER_SELECTED_LIST_FILE = "core.placeholder.selected-list-file";
    /// The editor's label of the `active-folder` placeholder.
    PLACEHOLDER_ACTIVE_FOLDER = "core.placeholder.active-folder";
    /// The editor's label of the `other-folder` placeholder.
    PLACEHOLDER_OTHER_FOLDER = "core.placeholder.other-folder";
    /// The editor's label of the `other-cursor-path` placeholder.
    PLACEHOLDER_OTHER_CURSOR_PATH = "core.placeholder.other-cursor-path";
    /// The editor's label of the `asked` placeholder.
    PLACEHOLDER_ASKED = "core.placeholder.asked";
    /// The title of the question when the Trash cannot take items (plural on `count`).
    QUESTION_NO_TRASH_TITLE = "core.question.no-trash.title";
    /// Why the Trash cannot take them; argument `detail`.
    QUESTION_NO_TRASH_MESSAGE = "core.question.no-trash.message";
    /// The danger of the permanent delete offered instead of the Trash.
    QUESTION_NO_TRASH_DANGER = "core.question.no-trash.danger";
    /// The note on an item that may be one file with another, which is left; arguments `name`, `other` and `zone`.
    QUESTION_ONE_FILE = "core.question.one-file";
    /// The same of the first of several such items; arguments `name`, `other`, `zone` and `count` (plural), the others.
    QUESTION_ONE_FILE_MORE = "core.question.one-file-more";
    /// The transfer's note on the items already there (plural on `count`).
    QUESTION_TRANSFER_CONFLICTS = "core.question.transfer.conflicts";
    /// The transfer's note on the space; arguments `needed` and `free`.
    QUESTION_TRANSFER_SPACE = "core.question.transfer.space";
    /// The transfer's note on the zone it goes to; argument `zone`.
    QUESTION_TRANSFER_ZONE = "core.question.transfer.zone";
    /// The transfer's note on what the zone keeps of an item; argument `zone`.
    QUESTION_TRANSFER_ONLY_CONTENT = "core.question.transfer.only-content";
    /// The transfer's note on a zone that drops dates; argument `zone`.
    QUESTION_TRANSFER_NO_DATES = "core.question.transfer.no-dates";
    /// The transfer's note on a zone that moves its items and cannot rename them; argument `zone`.
    QUESTION_TRANSFER_KEEP_BOTH_NO_DATES = "core.question.transfer.keep-both-no-dates";
    /// The refused names a transfer question left out; argument `count`.
    QUESTION_TRANSFER_MORE_REFUSED = "core.question.transfer.more-refused";
    /// `CommandError::NothingToView`.
    ERROR_NOTHING_TO_VIEW = "core.error.nothing-to-view";
    /// `CommandError::UnknownViewer`.
    ERROR_UNKNOWN_VIEWER = "core.error.unknown-viewer";
    /// `CommandError::ViewerBusy`.
    ERROR_VIEWER_BUSY = "core.error.viewer-busy";
    /// The label of the fact `dimensions` in the viewer's info: the sides of a picture.
    VIEWER_FACT_DIMENSIONS = "core.viewer.fact.dimensions";
    /// The value of the fact `dimensions`; arguments `width` and `height`.
    VIEWER_FACT_DIMENSIONS_VALUE = "core.viewer.fact.dimensions.value";
    /// The viewer's mode `image`; the UI reads it by the mode's name.
    VIEWER_MODE_IMAGE = "core.viewer.mode.image";
    /// The viewer's mode `markdown`; the UI reads it by the mode's name.
    VIEWER_MODE_MARKDOWN = "core.viewer.mode.markdown";
    /// The viewer's mode `html`; the UI reads it by the mode's name.
    VIEWER_MODE_HTML = "core.viewer.mode.html";
    /// The viewer's mode `table`; the UI reads it by the mode's name.
    VIEWER_MODE_TABLE = "core.viewer.mode.table";
    /// The viewer's mode `tree`; the UI reads it by the mode's name.
    VIEWER_MODE_TREE = "core.viewer.mode.tree";
    /// The viewer's mode `text`; the UI reads it by the mode's name.
    VIEWER_MODE_TEXT = "core.viewer.mode.text";
    /// The viewer's mode `hex`; the UI reads it by the mode's name.
    VIEWER_MODE_HEX = "core.viewer.mode.hex";
    /// The viewer's mode `info`; the UI reads it by the mode's name.
    VIEWER_MODE_INFO = "core.viewer.mode.info";
    /// The label of the fact `name` in the viewer's info.
    VIEWER_FACT_NAME = "core.viewer.fact.name";
    /// The label of the fact `kind` in the viewer's info.
    VIEWER_FACT_KIND = "core.viewer.fact.kind";
    /// The label of the fact `size` in the viewer's info.
    VIEWER_FACT_SIZE = "core.viewer.fact.size";
    /// The label of the fact `created` in the viewer's info.
    VIEWER_FACT_CREATED = "core.viewer.fact.created";
    /// The label of the fact `modified` in the viewer's info.
    VIEWER_FACT_MODIFIED = "core.viewer.fact.modified";
    /// The label of the fact `app` in the viewer's info: the app that opens the file.
    VIEWER_FACT_APP = "core.viewer.fact.app";
    /// The label of the fact `permissions` in the viewer's info.
    VIEWER_FACT_PERMISSIONS = "core.viewer.fact.permissions";
    /// The label of the fact `owner` in the viewer's info.
    VIEWER_FACT_OWNER = "core.viewer.fact.owner";
    /// The label of the fact `group` in the viewer's info.
    VIEWER_FACT_GROUP = "core.viewer.fact.group";
    /// The label of the fact `link` in the viewer's info: where a link leads.
    VIEWER_FACT_LINK = "core.viewer.fact.link";
    /// The label of the fact `holds` in the viewer's info: how many items are in a folder.
    VIEWER_FACT_HOLDS = "core.viewer.fact.holds";
    /// The value of the fact `holds`; argument `count` (plural).
    VIEWER_FACT_HOLDS_VALUE = "core.viewer.fact.holds.value";
    /// The label of the fact `encoding` in the viewer's info: the encoding a text is read in.
    VIEWER_FACT_ENCODING = "core.viewer.fact.encoding";
    /// The label of the fact `endings` in the viewer's info: how the lines of a text end.
    VIEWER_FACT_ENDINGS = "core.viewer.fact.endings";
    /// The label of the fact `lines` in the viewer's info: how many lines a text has.
    VIEWER_FACT_LINES = "core.viewer.fact.lines";
    /// An encoding that was guessed; argument `encoding`.
    VIEWER_ENCODING_GUESSED = "core.viewer.encoding.guessed";
    /// The lines of a text end in more than one way.
    VIEWER_ENDINGS_MIXED = "core.viewer.endings.mixed";
    /// No line of a text ends.
    VIEWER_ENDINGS_NONE = "core.viewer.endings.none";
    /// The value of a fact; argument `value`.
    VIEWER_FACT_VALUE = "core.viewer.fact.value";
    /// The kind `picture` of a file, the value of its fact.
    VIEWER_KIND_PICTURE = "core.viewer.kind.picture";
    /// The kind `markdown` of a file, the value of its fact.
    VIEWER_KIND_MARKDOWN = "core.viewer.kind.markdown";
    /// The kind `html` of a file, the value of its fact.
    VIEWER_KIND_HTML = "core.viewer.kind.html";
    /// The kind `csv` of a file, the value of its fact.
    VIEWER_KIND_CSV = "core.viewer.kind.csv";
    /// The kind `tsv` of a file, the value of its fact.
    VIEWER_KIND_TSV = "core.viewer.kind.tsv";
    /// The kind `json` of a file, the value of its fact.
    VIEWER_KIND_JSON = "core.viewer.kind.json";
    /// The kind `xml` of a file, the value of its fact.
    VIEWER_KIND_XML = "core.viewer.kind.xml";
    /// The kind `text` of a file, the value of its fact.
    VIEWER_KIND_TEXT = "core.viewer.kind.text";
    /// The kind `drawn` of a file, the value of its fact.
    VIEWER_KIND_DRAWN = "core.viewer.kind.drawn";
    /// The kind `binary` of a file, the value of its fact.
    VIEWER_KIND_BINARY = "core.viewer.kind.binary";
    /// The kind of a folder, the value of its fact.
    VIEWER_KIND_FOLDER = "core.viewer.kind.folder";
    /// The kind of a link that is shown itself, the value of its fact.
    VIEWER_KIND_LINK = "core.viewer.kind.link";
    /// A file that is gone cannot be shown.
    VIEWER_FAILED_GONE = "core.viewer.failed.gone";
    /// A file that may not be read cannot be shown.
    VIEWER_FAILED_PERMISSION = "core.viewer.failed.permission";
    /// A file that could not be read cannot be shown.
    VIEWER_FAILED_UNREADABLE = "core.viewer.failed.unreadable";
    /// A file that changed each time it was read cannot be shown.
    VIEWER_FAILED_CHANGING = "core.viewer.failed.changing";
    /// A phone's file above the limit is not read; argument `limit`.
    VIEWER_FAILED_PHONE_TOO_LARGE = "core.viewer.failed.phone-too-large";
    /// A picture macOS could not decode, or one too large to be decoded.
    VIEWER_FAILED_PICTURE = "core.viewer.failed.picture";
    /// The viewer's note on a file a link led to; argument `name`, the link's.
    VIEWER_NOTE_LINK = "core.viewer.note.link";
    /// The viewer's note on a file that is longer than when it was looked at.
    VIEWER_NOTE_GROWN = "core.viewer.note.grown";
    /// The viewer's note on a file that changed and was read again.
    VIEWER_NOTE_CHANGED = "core.viewer.note.changed";
    /// The viewer's note on a picture drawn smaller than it is; arguments `width` and `height`, its own sides.
    VIEWER_NOTE_SCALED = "core.viewer.note.scaled";
    /// The viewer's note on a file too large for the mode of its kind; argument `limit`, a size or a list of one
    /// `VIEWER_LIMIT_ROWS`, `VIEWER_LIMIT_COLUMNS` or `VIEWER_LIMIT_VALUES`.
    VIEWER_NOTE_TOO_LARGE = "core.viewer.note.too-large";
    /// The viewer's note on a CSV or TSV file that is no table.
    VIEWER_NOTE_NOT_CSV = "core.viewer.note.not-csv";
    /// The viewer's note on a JSON file that is not valid; argument `line`, a count.
    VIEWER_NOTE_NOT_JSON = "core.viewer.note.not-json";
    /// The viewer's note on an XML file that is not valid; argument `line`, a count.
    VIEWER_NOTE_NOT_XML = "core.viewer.note.not-xml";
    /// The viewer's note on a file whose values are nested too deep for a tree, and on a page too deep.
    VIEWER_NOTE_TOO_DEEP = "core.viewer.note.too-deep";
    /// The viewer's note on a document of which only the beginning was read.
    VIEWER_NOTE_CUT = "core.viewer.note.cut";
    /// The viewer's note on a page with scripts.
    VIEWER_NOTE_SCRIPTS = "core.viewer.note.scripts";
    /// The viewer's note on a page that embeds others: `{count}` of them (plural on `count`).
    VIEWER_NOTE_FRAMES = "core.viewer.note.frames";
    /// The viewer's note on a document or a page with images on the web: `{count}` of them (plural on `count`).
    VIEWER_NOTE_REMOTE_IMAGES = "core.viewer.note.remote-images";
    /// The viewer's note on a page with videos or sounds: `{count}` of them (plural on `count`).
    VIEWER_NOTE_MEDIA = "core.viewer.note.media";
    /// The viewer's note on a page with style sheets on the web: `{count}` of them (plural on `count`).
    VIEWER_NOTE_REMOTE_STYLES = "core.viewer.note.remote-styles";
    /// The quick view's note on a link, which it does not follow.
    VIEWER_NOTE_QUICK_LINK = "core.viewer.note.quick-link";
    /// The quick view's note on a file that is only in the cloud, which it does not fetch.
    VIEWER_NOTE_QUICK_CLOUD = "core.viewer.note.quick-cloud";
    /// The quick view's note on a file of a phone too large for it.
    VIEWER_NOTE_QUICK_PHONE = "core.viewer.note.quick-phone";
    /// The most rows of a table: `{count}` rows (plural on `count`).
    VIEWER_LIMIT_ROWS = "core.viewer.limit.rows";
    /// The most columns of a table: `{count}` columns (plural on `count`).
    VIEWER_LIMIT_COLUMNS = "core.viewer.limit.columns";
    /// The most values of a tree: `{count}` values (plural on `count`).
    VIEWER_LIMIT_VALUES = "core.viewer.limit.values";
    /// `CommandError::GoToRefused` in a text.
    VIEWER_GO_TO_REFUSED = "core.viewer.go-to.refused";
    /// `CommandError::GoToRefused` in bytes, which have no lines.
    VIEWER_GO_TO_REFUSED_BYTES = "core.viewer.go-to.refused-bytes";
    /// A search without a text.
    VIEWER_FIND_EMPTY = "core.viewer.find.empty";
    /// A search by what is no regular expression.
    VIEWER_FIND_BAD_PATTERN = "core.viewer.find.bad-pattern";
    /// A search by a regular expression that is too large.
    VIEWER_FIND_TOO_LARGE = "core.viewer.find.too-large";
    /// A search by bytes that are not written as pairs of hex digits.
    VIEWER_FIND_BAD_BYTES = "core.viewer.find.bad-bytes";
    /// A search for a text that the encoding of the file has not; argument `encoding`.
    VIEWER_FIND_NOT_IN_ENCODING = "core.viewer.find.not-in-encoding";
    /// What was selected in the viewer is on the clipboard.
    VIEWER_COPIED = "core.viewer.copied";
    /// More is selected in the viewer than it copies; argument `limit`.
    VIEWER_COPY_TOO_LARGE = "core.viewer.copy.too-large";
    /// What was selected in the viewer could not be copied.
    VIEWER_COPY_FAILED = "core.viewer.copy.failed";
    /// A link of the file shown that is not followed for what its address is.
    VIEWER_LINK_REFUSED = "core.viewer.link.refused";
    /// A link of the file shown that was found to lead outside the folder.
    VIEWER_LINK_OUTSIDE = "core.viewer.link.outside";
    /// The browser did not open what the user said Open to.
    VIEWER_LINK_FAILED = "core.viewer.link.failed";
    /// The mail program did not open what the user said Open to.
    VIEWER_LINK_MAIL_FAILED = "core.viewer.link.mail-failed";
    /// The Quick Look panel did not open.
    VIEWER_QUICK_LOOK_FAILED = "core.viewer.quick-look.failed";
    /// A phone's file, which the Quick Look panel cannot read.
    VIEWER_QUICK_LOOK_PHONE = "core.viewer.quick-look.phone";
}

/// A text with no arguments under a catalog key; add arguments with `Text::with`.
pub fn core_text(key: CoreKey) -> Text {
    Text::new(TextKey::core(key.0))
}

/// The label, the description and the options of every core setting, as text keys in the form the settings screen
/// asks for.
fn setting_keys() -> Vec<String> {
    let mut keys = Vec::new();
    for setting in core_settings() {
        keys.push(setting.label_key().as_str().to_owned());
        keys.push(setting.description_key().as_str().to_owned());
        if let SettingKind::Choice { options } = setting.kind() {
            keys.extend(options.iter().map(|option| format!("{}.option.{option}", setting.key().as_str())));
        }
    }
    keys
}

/// Every text key the core and the engine can emit: the catalog's keys, the label and options of every core
/// setting, and the operations' titles and summaries. English must hold exactly these. A key that is not well formed is skipped here, and a test refuses that.
pub fn core_keys() -> Vec<TextKey> {
    let keys = FIXED_KEYS.iter().map(|key| key.as_str().to_owned()).chain(setting_keys()).chain(report_keys());
    keys.collect::<BTreeSet<String>>().into_iter().filter_map(|key| TextKey::new(&key).ok()).collect()
}

/// The core's dictionary for `locale`; `None` when the core ships none for it.
pub fn core_dictionary(locale: &Locale) -> Result<Option<Dictionary>, DictionaryError> {
    let json = match String::from(locale.clone()).as_str() {
        "en" => include_str!("../locales/en.json"),
        _ => return Ok(None),
    };
    Dictionary::parse("core", json).map(Some)
}

/// What a translation may not do: hold a key English does not have, or change a key's placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslationProblem {
    /// The translation has a key English does not.
    UnknownKey {
        /// The key.
        key: String,
    },
    /// The translation's placeholders of a key differ from English's.
    Placeholders {
        /// The key.
        key: String,
    },
}

/// The placeholders of a key over all its plural forms (a form may leave one out, the key as a whole may not).
fn placeholders_of(dictionary: &Dictionary, key: &str) -> BTreeSet<String> {
    let forms = std::iter::once(key.to_owned()).chain(PLURAL_FORMS.iter().map(|form| format!("{key}.{form}")));
    forms.filter_map(|form| dictionary.get(&form).map(Dictionary::placeholders)).flatten().collect()
}

/// Checks a translation against English: every key must exist in English with the same placeholders. A missing key is
/// allowed (it falls back to English), and plural forms may differ (`.few` where English has `.one` and `.other`).
pub fn check_translation(english: &Dictionary, translation: &Dictionary) -> Vec<TranslationProblem> {
    let known = english.text_keys();
    let mut problems = Vec::new();
    for key in translation.text_keys() {
        if !known.contains(&key) {
            problems.push(TranslationProblem::UnknownKey { key });
        } else if placeholders_of(english, &key) != placeholders_of(translation, &key) {
            problems.push(TranslationProblem::Placeholders { key });
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CommandError;
    use crate::locale::shipped_locales;
    use crate::settings::SettingProblem;
    use crate::source::SourceError;

    /// The two error codes that delegate their text (to `core.source.*` and `core.setting.problem.*`).
    const DELEGATING_CODES: [&str; 2] = ["source", "setting"];

    /// The codes whose words are not under `core.error.`: said where they were asked.
    const WORDED_ELSEWHERE: [&str; 1] = ["go-to-refused"];

    fn english() -> Dictionary {
        core_dictionary(&Locale::english()).unwrap().unwrap()
    }

    fn parse(json: &str) -> Dictionary {
        Dictionary::parse("core", json).unwrap()
    }

    fn source_errors() -> [SourceError; 6] {
        [
            SourceError::NotFound,
            SourceError::NotAFolder,
            SourceError::PermissionDenied,
            SourceError::Gone,
            SourceError::Cancelled,
            SourceError::Failed,
        ]
    }

    mod negative {
        use super::*;

        #[test]
        fn every_key_the_core_emits_is_in_english() {
            let english = english();
            for key in core_keys() {
                assert!(english.has(&key), "{} is missing in English", key.as_str());
            }
        }

        #[test]
        fn english_has_no_key_the_core_never_emits() {
            let emitted: BTreeSet<String> = core_keys().iter().map(|key| key.as_str().to_owned()).collect();
            for key in english().text_keys() {
                assert!(emitted.contains(&key), "{key} is in English but never emitted");
            }
        }

        #[test]
        fn every_error_code_has_its_text() {
            let english = english();
            let catalog: BTreeSet<&str> = FIXED_KEYS.iter().map(|key| key.as_str()).collect();
            let elsewhere = [&DELEGATING_CODES[..], &WORDED_ELSEWHERE[..]].concat();
            for code in CommandError::CODES.iter().filter(|code| !elsewhere.contains(code)) {
                let key = format!("core.error.{code}");
                assert!(catalog.contains(key.as_str()), "{key} is not in the catalog");
                assert!(english.text_keys().contains(&key), "{key} is missing in English");
            }
            let catalog_errors = catalog.iter().filter(|key| key.starts_with("core.error.")).count();
            assert_eq!(catalog_errors, CommandError::CODES.len() - elsewhere.len());
        }

        #[test]
        fn every_source_error_has_its_text() {
            let english = english();
            for error in source_errors() {
                assert!(english.has(&error.text()), "{} is missing", error.text().as_str());
                assert!(english.has(CommandError::Source(error).text().key()));
            }
        }

        #[test]
        fn every_setting_problem_has_its_text() {
            let english = english();
            let problems = [
                SettingProblem::UnknownKey { key: String::new() },
                SettingProblem::WrongType { key: String::new() },
                SettingProblem::NotAnOption { key: String::new(), value: String::new() },
                SettingProblem::OutOfRange { key: String::new() },
            ];
            for problem in problems {
                assert!(english.has(&problem.text()));
                assert!(english.has(CommandError::Setting(problem).text().key()));
            }
        }

        #[test]
        fn every_core_setting_has_its_label_and_options() {
            let english = english();
            for setting in core_settings() {
                assert!(english.has(&setting.label_key()), "{} has no label", setting.key().as_str());
                if let SettingKind::Choice { options } = setting.kind() {
                    for option in options {
                        let key = format!("{}.option.{option}", setting.key().as_str());
                        assert!(english.text_keys().contains(&key), "{key} is missing in English");
                    }
                }
            }
        }

        #[test]
        fn english_holds_every_core_settings_description() {
            let english = english();
            for setting in core_settings() {
                assert!(english.has(&setting.description_key()), "{} has no description", setting.key().as_str());
            }
        }

        #[test]
        fn no_catalog_or_setting_key_is_malformed_or_repeated() {
            let fixed = FIXED_KEYS.iter().map(|key| key.as_str().to_owned());
            let all: Vec<String> = fixed.chain(setting_keys()).chain(report_keys()).collect();
            let distinct: BTreeSet<&String> = all.iter().collect();
            assert_eq!(distinct.len(), all.len());
            assert!(all.iter().all(|key| TextKey::new(key).is_ok()));
            assert_eq!(core_keys().len(), all.len());
        }

        #[test]
        fn a_translation_with_an_unknown_key_is_refused() {
            let translation = parse(r#"{"core.panel.loading": "x", "core.panel.nothing": "y"}"#);
            assert_eq!(
                check_translation(&english(), &translation),
                [TranslationProblem::UnknownKey { key: "core.panel.nothing".to_owned() }]
            );
        }

        #[test]
        fn a_translation_that_changes_placeholders_is_refused() {
            let translation = parse(r#"{"core.error.busy": "{running}", "core.error.not-running": "none"}"#);
            assert_eq!(
                check_translation(&english(), &translation),
                [
                    TranslationProblem::Placeholders { key: "core.error.busy".to_owned() },
                    TranslationProblem::Placeholders { key: "core.error.not-running".to_owned() },
                ]
            );
        }

        #[test]
        fn every_shipped_translation_passes_the_check() {
            let english = english();
            for locale in shipped_locales() {
                let translation = core_dictionary(&locale).unwrap().unwrap();
                assert_eq!(check_translation(&english, &translation), [], "{}", String::from(locale));
            }
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn the_english_dictionary_parses_in_the_core_namespace() {
            assert!(Dictionary::parse("core", include_str!("../locales/en.json")).is_ok());
            assert_eq!(core_dictionary(&Locale::parse("xx").unwrap()), Ok(None));
        }

        #[test]
        fn the_out_of_range_text_is_in_the_catalog() {
            let dictionary = Dictionary::parse("core", include_str!("../locales/en.json")).unwrap();
            assert!(dictionary.has(&core_text(SETTING_PROBLEM_OUT_OF_RANGE).key().clone()));
            assert!(core_keys().iter().any(|key| key.as_str() == "core.ui.divider.label"));
        }

        #[test]
        fn a_catalog_key_makes_a_text_under_its_own_key() {
            assert_eq!(core_text(PANEL_LOADING).key().as_str(), "core.panel.loading");
        }

        #[test]
        fn a_translation_missing_keys_is_allowed() {
            let translation = parse(r#"{"core.panel.loading": "Загрузка..."}"#);
            assert_eq!(check_translation(&english(), &translation), []);
        }

        #[test]
        fn a_translation_may_use_other_plural_forms() {
            let translation = parse(
                r#"{"core.panel.summary.one": "{count}, {selected}", "core.panel.summary.few": "{count}, {selected}",
                    "core.panel.summary.other": "{count}, {selected}"}"#,
            );
            assert_eq!(check_translation(&english(), &translation), []);
        }
    }
}
