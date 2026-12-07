//! The shared core of Childhood Commander: domain types, ports, events and commands.
//!
//! The core does no IO. Everything it needs from the outside world is a port (a trait) here, implemented in another
//! crate and injected by the app, so every crate can be tested with the fakes of `commander-testing`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod app_info;
mod cancel;
mod clock;
mod command;
mod dictionary;
mod entry;
mod error;
mod event;
mod ids;
mod keymap;
mod listed;
mod locale;
mod location;
mod module;
mod module_texts;
mod operation;
mod panel;
mod sandbox_marker;
mod settings;
mod size;
mod source;
mod target;
mod text;
mod texts;
mod view;
mod zone;

pub use app_info::{AppInfo, BuildMode};
pub use cancel::CancelToken;
pub use clock::Clock;
pub use command::{
    ActionView, SettingOption, SettingProblemView, SettingSectionKind, SettingSectionView, SettingUpdate, SettingView,
    SettingsFile, SettingsNotice, SettingsView, Snapshot,
};
pub use dictionary::{Dictionary, DictionaryError, PLURAL_FORMS};
pub use entry::{Entry, EntryKind, extension_of, sort_for_panel};
pub use error::{CommandError, Refusal};
pub use event::Event;
pub use ids::{ActionId, EntryId, IdError, ModuleId, OperationId, PanelId, ViewId, ZoneId};
pub use keymap::{KeyBinding, KeyChord, KeyChordError, KeyCommand, Modifier, default_keymap};
pub use listed::check_listed;
pub use locale::{Locale, LocaleError, shipped_locales};
pub use location::{Location, PathView};
pub use module::{
    ActionDescriptor, Applies, DescriptorError, Locales, Module, ModuleContext, ModuleDescriptor, ModuleError,
};
pub use module_texts::{TextProblem, foreign_texts, is_inside, is_own_text};
pub use operation::{
    DeleteMode, Operation, OperationError, OperationOutcome, OperationProgress, OperationReport, Operations,
    ProgressSink,
};
pub use panel::{CursorAt, CursorMove, EntryView, ListingState, PanelView, RowWindow, Sort, SortDirection, SortKey};
pub use sandbox_marker::{
    MarkerError, SANDBOX_MARKER, SANDBOX_MARKER_LIMIT, SANDBOX_SIGNATURE, SandboxMarker, is_feature_name,
};
pub use settings::{
    CoreSection, DEFAULT_THEME, DIVIDER_SETTING, LOCALE_SETTING, ModuleSettings, ResolvedSettings, SYSTEM_LOCALE,
    SchemaError, SettingDescriptor, SettingError, SettingKey, SettingKind, SettingProblem, SettingSection,
    SettingValue, SettingsSchema, SettingsStore, StoreError, StoredSettings, THEME_SETTING, THEMES, core_settings,
};
pub use size::{ByteSize, Timestamp};
pub use source::{Capabilities, Capability, FolderSource, ListingSink, SourceError};
pub use target::{EntryRef, Target};
pub use text::{Text, TextArg, TextKey, TextKeyError};
pub use texts::*;
pub use view::{ConfirmView, ListItem, ModuleView, Outcome, Outcomes, ProgressView, Tone, ViewBody};
pub use zone::{Space, ZoneInfo, ZoneKey, ZoneKind, ZoneView, Zones, ZonesWatcher};
