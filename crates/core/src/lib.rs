//! The shared core of Childhood Commander: domain types, ports, events and commands.
//!
//! The core does no IO. Everything it needs from the outside world is a port (a trait) here, implemented in another
//! crate and injected by the app, so every crate can be tested with the fakes of `commander-testing`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod address;
mod agent;
mod answer;
mod app_info;
mod breakdown;
mod cancel;
mod clock;
mod command;
mod commands;
mod compare;
mod confirmations;
mod conflict;
mod content;
mod desktop;
mod destination;
mod dictionary;
mod disk;
mod disks;
mod entry;
mod error;
mod event;
mod favourites;
mod filter;
mod form;
mod go_to;
mod history;
mod ids;
mod joined_zones;
mod kept;
mod keyboard;
mod keymap;
mod keymaps;
mod list_question;
mod listed;
mod local_time;
mod locale;
mod location;
mod mask_question;
mod menu;
mod module;
mod module_texts;
mod name_pattern;
mod name_question;
mod names;
mod operation;
mod order;
mod palette;
mod panel;
mod picker;
mod place;
mod previews;
mod program_question;
mod programs;
mod question;
mod questions;
mod recent;
mod report;
mod run_policies;
mod sandbox_marker;
mod secret;
mod selection;
mod settings;
mod sidecar_names;
mod size;
mod size_view;
mod source;
mod target;
mod text;
mod texts;
mod trace;
mod usb;
mod user_command;
mod view;
mod viewer;
mod volume;
mod zone;
mod zone_files;
mod zone_operations;

pub use address::{ADDRESS_LENGTH, Address, ascii_hosts, is_mail_address, is_web_address, read_address};
pub use agent::{
    AGENT_LINES, AGENT_TEXT_CHARS, AgentLine, AgentOutcome, AgentPlace, AgentSessionId, AgentView, Answerer, AskedBy,
    agent_may_answer, agent_text,
};
pub use answer::{Answer, AnswerKey, ForAll};
pub use app_info::{AppInfo, BuildMode};
pub use breakdown::{
    BREAKDOWN_LINES, BreakdownItem, BreakdownLine, BreakdownOthers, BreakdownRequest, BreakdownView, LevelState,
    breakdown_view,
};
pub use cancel::CancelToken;
pub use clock::Clock;
pub use command::{
    ActionView, ButtonBarView, ButtonView, ChordView, KeyEditorView, KeyRow, KeymapEdit, OperationView, SectionEditor,
    SettingOption, SettingProblemView, SettingSectionKind, SettingSectionView, SettingUpdate, SettingView,
    SettingsFile, SettingsNotice, SettingsView, Snapshot,
};
pub use commands::{CoreCommand, Described, core_commands, file_command_kinds};
pub use compare::{
    COMPARE_CASE_FIELD, COMPARE_DIFFER_FIELD, COMPARE_FOLDERS_FIELD, CompareCase, CompareOptions, Differ,
    compare_listings, compare_options, compare_question,
};
pub use confirmations::{ALWAYS_ASKED, AlwaysAskedView, Confirmation, always_asked_views};
pub use conflict::{
    ConflictAnswer, ConflictDecision, ConflictPair, ConflictPolicy, ItemFacts, Newer, Prefix, SkipReason,
    conflict_question, conflict_question_without, delete_first_question,
};
pub use content::{
    Chunk, ContentError, ContentSource, FileFacts, FileStamp, Head, InTheCloud, parts_below, whole_in_blocks,
};
pub use desktop::{Desktop, DesktopError};
pub use destination::{Destination, DestinationAnswer, DestinationProblem, destination_answer};
pub use dictionary::{Dictionary, DictionaryError, PLURAL_FORMS};
pub use disk::{Acl, Copier, CopyError, DataTarget, Kept, Metadata, MetadataFacts, Trash, TrashError};
pub use disks::{
    DiskDescription, DiskError, DiskId, DiskInfo, DiskJudge, Disks, DisksWatcher, SpaceProbe, VolumeKind, ZoneAct,
};
pub use entry::{Entry, EntryKind, extension_of, sort_for_panel};
pub use error::{CommandError, Refusal};
pub use event::Event;
pub use favourites::{
    FAVOURITE_NAME_LIMIT, Favourite, FavouriteEdit, FavouriteId, FavouriteItem, FavouriteKind, FavouriteName,
    FavouritePlace, FavouriteProblem, FavouriteTabView, Favourites, FavouritesView, favourite_question, one_line_name,
};
pub use filter::{FilterRequest, FilterRule, FilterView, PanelFilter, filter_question};
pub use form::{
    AnswerError, ChoiceOption, Field, FieldAnswer, FieldId, FieldKind, FieldProblem, FieldValue, FieldView,
    FieldViewKind, Reply, Selection, TextRange, TextRule, Values, form_question,
};
pub use go_to::{
    COMPLETIONS, GO_TO_FIELD, GoToProblem, completion_of, expand_path, field_folder, go_to_question, split_completion,
};
pub use history::{HISTORY_DEPTH, History, RECENT_FOLDERS, remember_folder};
pub use ids::{
    ActionId, EntryId, IdError, ModuleId, OperationId, PanelId, PickerItemId, QuestionId, ViewId, ViewerId, ZoneId,
};
pub use joined_zones::JoinedZones;
pub use kept::{KeptFolder, KeptPanel, KeptSession, NavigationStore};
pub use keyboard::KeyboardSettings;
pub use keymap::{
    KeyBinding, KeyChord, KeyChordError, KeyCommand, Modifier, ViewerAct, default_keymap, default_viewer_keymap,
};
pub use keymaps::{
    Dropped, FunctionKeys, KeyChange, KeyContext, Keymap, Keymaps, MergedKeymap, Preset, chord_taken, merge_keymap,
};
pub use list_question::{
    LIST_FILE, LIST_LIMIT, ListForm, SAVE_FILE_FIELD, SAVE_FORM_FIELD, match_list, save_question, saved_list,
};
pub use listed::check_listed;
pub use local_time::LocalTime;
pub use locale::{Locale, LocaleError, shipped_locales};
pub use location::{Location, PathStart, PathView};
pub use mask_question::{MASK_FIELD, MASK_FOLDERS_FIELD, MaskMode, mask_proposal, mask_question};
pub use menu::{
    Availability, ContextPlace, FavouriteAct, Menu, MenuBar, MenuId, MenuItem, MenuPlace, NativeItem, NativeMenu,
    NativeMenuBar, SystemItem, context_menu, menu_bar, zone_menu,
};
pub use module::{
    ActionDescriptor, Applies, DescriptorError, Locales, Module, ModuleContext, ModuleDescriptor, ModuleError,
};
pub use module_texts::{TextProblem, foreign_texts, is_inside, is_own_text, module_may_ask};
pub use name_pattern::{NamePattern, PatternProblem};
pub use name_question::{NamePurpose, into_new_folder_question, name_field, name_question, start_name};
pub use names::{FreeNames, NameProblem, NameSet, check_new_name, composed, fold_name, free_name, is_mark, search_key};
pub use operation::{
    CopyOptions, DeleteMode, LineKind, Operation, OperationError, OperationKind, OperationOutcome, OperationProgress,
    OperationReport, Operations, OutcomeDisplay, Phase, ProgressSink, ReportLine,
};
pub use order::{Order, RowKeys, arranged, text_order_key};
pub use palette::{PaletteEntry, Ranked, rank};
pub use panel::{CursorAt, CursorMove, EntryView, ListingState, PanelView, RowWindow, Sort, SortDirection, SortKey};
pub use picker::{
    PICKER_ITEMS, PickTarget, PickerItemKind, PickerItemView, PickerKind, PickerRequest, PickerView, PlaceState,
    ZONE_LETTERS, picker_keeps,
};
pub use place::Place;
pub use previews::{PREVIEW_WAIT, Picture, PreviewError, Previews};
pub use program_question::{asked_field, asked_question, program_question};
pub use programs::{OUTPUT_LIMIT, ProgramEnd, ProgramError, Programs, SelectionList, listable};
pub use question::{
    CancelShown, FIRST_NAMES, LeftOut, OpenedBy, Question, QuestionBody, QuestionError, QuestionParts, QuestionView,
    RefusedView, Transfer, TransferFacts, conflicts_note, delete_question, first_notes, first_one_file_note,
    keep_both_no_dates_note, no_dates_note, no_room, no_trash_question, one_file_note, only_content_note,
    open_address_question, quit_question, space_note, transfer_fields, transfer_question, zone_note,
};
pub use questions::{Questions, Unanswered};
pub use recent::{RECENT_MASKS, RecentLists, RecentStore};
pub use report::{operation_title, summary};
pub use run_policies::{
    DeleteFirstDecision, ErrorAnswer, ErrorDecision, ProtectedDecision, RunPolicies, Why, error_question,
    protected_question,
};
pub use sandbox_marker::{
    MarkerError, SANDBOX_MARKER, SANDBOX_MARKER_LIMIT, SANDBOX_SIGNATURE, SandboxMarker, is_feature_name,
};
pub use secret::Secret;
pub use selection::{SelectHow, SelectRequest, SizeScope, Tally};
pub use settings::{
    CoreSection, DEFAULT_THEME, DIVIDER_SETTING, FOLDERS_FIRST_SETTING, KEEP_HISTORY_SETTING, LEFT_SORT_SETTING,
    LOCALE_SETTING, ModuleSettings, RIGHT_SORT_SETTING, ResolvedSettings, SHOW_HIDDEN_SETTING, SPACE_ADVANCES_SETTING,
    SPACE_SIZES_FOLDER_SETTING, SYSTEM_LOCALE, SchemaError, SettingDescriptor, SettingError, SettingKey, SettingKind,
    SettingProblem, SettingSection, SettingValue, SettingsSchema, SettingsStore, Shape, StoreError, StoredSettings,
    Structured, THEME_SETTING, THEMES, VIEWER_AROUND_SETTING, VIEWER_KEEP_ZOOM_SETTING,
    VIEWER_SLIDESHOW_SECONDS_SETTING, VIEWER_WRAP_SETTING, core_settings, sort_setting,
};
pub use sidecar_names::{
    SIDECAR_MARKS, file_holds_marks, is_beside_its_file, is_sidecar_name, sidecar_name_of, sidecar_owner,
};
pub use size::{ByteSize, Timestamp};
pub use size_view::SizeView;
pub use source::{Capabilities, Capability, FolderSource, ListingSink, SourceError};
pub use target::{EntryRef, Target};
pub use text::{Text, TextArg, TextKey, TextKeyError};
pub use texts::*;
pub use trace::{
    Journal, JournalError, JournalPage, JournalRead, NullTrace, RunTrace, Trace, TraceAct, TraceEnd, TraceResult,
    TraceRun, TraceStep,
};
pub use usb::{PhoneInterface, UsbBus, UsbError, UsbEvents, UsbId, UsbLink, UsbPhone};
pub use user_command::{
    Arg, Button, ButtonDraft, ButtonId, ButtonSymbol, Definition, ENV_ACTIVE_FOLDER, ENV_CURSOR, ENV_OTHER_FOLDER,
    FolderArg, Invocation, InvocationArg, Output, Placeholder, PlaceholderView, RunPlaces, RunnableView, UserCommand,
    UserCommandDraft, UserCommandId, UserCommands, UserCommandsEdit, UserCommandsView, decode_buttons, decode_commands,
    decode_trusted, encode_buttons, encode_commands, encode_trusted, invocation_of, placeholder_views, runnable_views,
    user_menu,
};
pub use view::{ListItem, ModuleView, Outcome, Outcomes, ProgressView, Tone, ViewBody};
pub use viewer::{
    Align, Block, BrowseStep, BrowseView, CopyWhat, Document, DocumentItem, FactView, FindHow, FindQuery, FindState,
    FindView, HexBody, HexRow, Inline, InlineStyle, LineEndings, OutlineItem, TableBody, TableColumn, TableRow,
    TableSort, TextBody, TextPoint, TextRow, TreeBody, TreeKind, TreeRow, VIEWER_ROWS, ViewerBody, ViewerMode,
    ViewerPlace, ViewerRequest, ViewerView, WHOLE_TEXT, WINDOW_BYTES, read_place,
};
pub use volume::{
    CaseRule, CharacterRule, DestinationLimits, LimitProblem, NameUnits, VolumeError, VolumeFacts, VolumeKeeps, Volumes,
};
pub use zone::{
    Space, VolumeInfo, VolumeView, ZoneInfo, ZoneKey, ZoneKind, ZoneParts, ZoneState, ZoneView, Zones, ZonesWatcher,
};
pub use zone_files::{
    FIRST_BYTES, ItemId, Leftover, NOT_AS_SENT, NewFile, PUT_ELSEWHERE, Placing, WriteFailure, ZoneError, ZoneFacts,
    ZoneFiles, ZoneItem, zone_head, zone_item, zone_whole,
};
pub use zone_operations::{NoZoneOperations, ZoneOperations, ZonePlace, ZonePlaces};
