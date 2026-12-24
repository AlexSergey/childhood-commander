//! `Engine`: the ports, the state behind one lock, the listings, the zones' watch and the browsing commands.

use std::ffi::OsStr;
use std::fmt;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use commander_core::{
    ActionId, AgentOutcome, AgentPlace, AgentSessionId, AnswerKey, Answerer, BreakdownRequest, CancelToken, Clock,
    CommandError, ContentSource, CursorMove, Desktop, Dictionary, EntryId, Event, FavouriteEdit, FavouriteId,
    FieldAnswer, FilterRequest, Journal, JournalError, JournalPage, JournalRead, KeyContext, KeyEditorView,
    KeyboardSettings, KeymapEdit, Locale, Location, MaskMode, MenuItem, NavigationStore, OperationId, Operations,
    PaletteEntry, PanelId, PickTarget, PickerRequest, Place, Previews, Programs, QuestionId, RecentStore, RowWindow,
    SHOW_HIDDEN_SETTING, SelectRequest, SelectionList, SettingUpdate, SettingValue, SettingsSchema, SettingsStore,
    SettingsView, SizeScope, Snapshot, SortKey, SourceError, Structured, Text, UserCommandId, UserCommandsEdit,
    UserCommandsView, ViewId, ViewerId, ViewerRequest, ZoneAct, ZoneId, ZoneKey, ZoneOperations, Zones,
    core_dictionary, file_command_kinds, shipped_locales,
};

use crate::actions::start_action;
use crate::agent::{self, Session};
use crate::breakdown::{self, Breakdown};
use crate::bus::EventBus;
use crate::buttons::{buttons_view, edit_buttons};
use crate::compare::{apply_compare, ask_compare};
use crate::dictionary::merged;
use crate::error::EngineError;
use crate::ids::IdCounter;
use crate::keys;
use crate::listing::{
    Arrival, Prepared, list_stale_again, prepare, prepare_answered, spawn_listing, spawn_prepared, start_listing,
};
use crate::lists::{apply_save, apply_waiting, ask_save, load_list, spawn_read};
use crate::masks::{apply_mask, ask_mask};
use crate::menus::{availability, check_availability, context_menu_of, favourite_menu_of, menu_bar_of, zone_menu_of};
use crate::navigation::saver::{self, SessionSaver};
use crate::navigation::{self, both::Follow, history::Way, kept};
use crate::operations;
use crate::palette;
use crate::panels::{Panel, Panels};
use crate::programs::{edit_user_commands, start_user_command, user_commands_view};
use crate::questions::Asker;
use crate::quit::{apply_quit, ask_quit};
use crate::readers::Readers;
use crate::registry::Registry;
use crate::selection;
use crate::settings::{self, SettingsState};
use crate::sizes;
use crate::sorting;
use crate::state::{SharedState, State};
use crate::viewer::{self, QUICK_REST, Rest, VIEWER_PATIENCE};
use crate::workers::Workers;
use crate::zone_acts;
use crate::zone_worker::{self, ZoneWakes};
use crate::zones::ZoneTable;

/// How long the engine waits: 5 s for its threads at shutdown, 2 s for its readers of a disk before an act on it, and
/// as long as the viewer says for the cursor and for its held threads.
pub(crate) const LIMITS: Limits = Limits {
    shutdown: Duration::from_secs(5),
    readers: Duration::from_secs(2),
    quick_rest: Rest::For(QUICK_REST),
    patience: Rest::For(VIEWER_PATIENCE),
};

/// How long the engine waits for its own threads, and the quick view for the cursor.
#[derive(Clone, Debug)]
pub(crate) struct Limits {
    /// For every thread at shutdown, before they are left to the app's exit.
    pub(crate) shutdown: Duration,
    /// For the readers of a disk before an act on it; then the system is asked whatever they do.
    pub(crate) readers: Duration,
    /// For the cursor to stay, before the quick view reads its file.
    pub(crate) quick_rest: Rest,
    /// For a held thread of the viewer to come back, before a file opened says that too many are.
    pub(crate) patience: Rest,
}

/// The most rows a panel sends at once.
pub const MAX_WINDOW: u32 = 256;

/// Both panels, left first.
pub(crate) const PANELS: [PanelId; 2] = [PanelId::Left, PanelId::Right];

/// The adapters the engine runs on, injected by the app (or the tests).
pub struct Ports {
    /// What is connected, and the source of each zone.
    pub zones: Arc<dyn Zones>,
    /// The current time.
    pub clock: Arc<dyn Clock>,
    /// The file operations.
    pub operations: Arc<dyn Operations>,
    /// The operations that touch a zone that is not on the disk.
    pub zone_operations: Arc<dyn ZoneOperations>,
    /// The settings file.
    pub settings: Arc<dyn SettingsStore>,
    /// The user's programs, behind the mode's reach.
    pub programs: Arc<dyn Programs>,
    /// The list file of `SelectedListFile`.
    pub selection_list: Arc<dyn SelectionList>,
    /// The system's keyboard preferences.
    pub keyboard: Arc<dyn KeyboardSettings>,
    /// The remembered masks.
    pub recent: Arc<dyn RecentStore>,
    /// The session and (07/02) the favourites, kept between launches.
    pub navigation: Arc<dyn NavigationStore>,
    /// Reads a list file's content.
    pub content: Arc<dyn ContentSource>,
    /// Decodes the pictures the window does not draw itself.
    pub previews: Arc<dyn Previews>,
    /// What the viewer asks of the Mac; called without the state's lock, and with a reader held for the Quick Look
    /// panel alone, which an eject waits for.
    pub desktop: Arc<dyn Desktop>,
    /// The debug journal's switch and reader (`NullTrace` until plan 05 composes the file's).
    pub journal: Arc<dyn Journal>,
}

impl fmt::Debug for Ports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ports").finish_non_exhaustive()
    }
}

/// What the app looks up once: the home folder both panels start in, and the Mac's Applications folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineConfig {
    /// The user's home folder, on the startup disk; Desktop, Documents and Downloads are its folders.
    pub home: PathBuf,
    /// The Applications folder: `/Applications` on the Mac, the sandbox's own in a sandbox, a fixture in a test.
    pub applications: PathBuf,
}

/// What the channel answers.
#[derive(Clone, PartialEq, Eq)]
pub enum Served {
    /// A file, whole.
    Found {
        /// Its content.
        bytes: Vec<u8>,
        /// Its media type.
        media: &'static str,
        /// Whether it is a page, which has a policy of its own.
        page: bool,
    },
    /// Nothing is given, and nothing says why.
    NotFound,
}

/// Prints how many bytes there are, never one of them.
impl fmt::Debug for Served {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Found { bytes, media, page } => {
                f.debug_struct("Found").field("bytes", &bytes.len()).field("media", media).field("page", page).finish()
            }
            Self::NotFound => f.write_str("NotFound"),
        }
    }
}

/// What the engine's threads share with it.
pub(crate) struct Inner {
    pub(crate) registry: Registry,
    pub(crate) ports: Ports,
    pub(crate) home: PathBuf,
    pub(crate) applications: PathBuf,
    pub(crate) state: SharedState,
    pub(crate) bus: EventBus,
    /// Every declared setting: the core's and the modules'.
    pub(crate) schema: SettingsSchema,
    /// Held by an update of a setting from the check to the publication: updates run and save one at a time.
    pub(crate) settings_updates: Mutex<()>,
    pub(crate) workers: Workers,
    /// Asks `commander-zones` for a look at the zones.
    pub(crate) zone_wakes: ZoneWakes,
    /// The threads that read a zone now.
    pub(crate) readers: Readers,
    pub(crate) limits: Limits,
    /// Hands the session kept between launches to `commander-session`.
    pub(crate) session: SessionSaver,
    /// Held by a change of the favourites from the copy to the save and the publication, always before the state's
    /// lock: changes run and save one at a time (`navigation::favourites::update`).
    pub(crate) favourites_updates: Mutex<()>,
}

impl Inner {
    /// Sends the queued events in the order they were queued; when another thread is sending, it sends them.
    pub(crate) fn send_events(&self) {
        let mut batch = {
            let mut state = self.state.lock_lenient();
            viewer::look(&self.registry, &mut state);
            check_availability(&self.registry, &mut state);
            state.take_outbox()
        };
        while let Some(events) = batch {
            for event in &events {
                self.bus.publish(event);
            }
            batch = self.state.lock_lenient().next_outbox();
        }
    }
}

/// The engine: every command returns at once; long work reports through the events. Dropping it shuts it down.
pub struct Engine {
    inner: Arc<Inner>,
    /// `commander-zones`, until `shutdown` joined it. Not in `Inner`, which the worker may be the last to drop.
    zones_worker: Mutex<Option<JoinHandle<()>>>,
    /// `commander-session` and the receiver of its end, until `shutdown` joined it.
    session_worker: Mutex<Option<(Receiver<()>, JoinHandle<()>)>>,
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine").finish_non_exhaustive()
    }
}

impl Engine {
    /// Reads the zones, watches them, starts both panels' listings where they were left (`session.json`: each kept
    /// folder found now, else the home folder of the startup disk) and `commander-session`, which keeps them.
    pub fn new(registry: Registry, ports: Ports, config: EngineConfig) -> Result<Self, EngineError> {
        Self::start(registry, ports, config, LIMITS)
    }

    /// `new` with other limits on how long the engine waits for its threads.
    #[cfg(test)]
    pub(crate) fn with_limits(
        registry: Registry,
        ports: Ports,
        config: EngineConfig,
        limits: Limits,
    ) -> Result<Self, EngineError> {
        Self::start(registry, ports, config, limits)
    }

    fn start(registry: Registry, ports: Ports, config: EngineConfig, limits: Limits) -> Result<Self, EngineError> {
        let schema = SettingsSchema::new(&registry.settings()).map_err(EngineError::Settings)?;
        let loaded = SettingsState::load(&schema, &*ports.settings);
        let mut zones = ZoneTable::default();
        let mut zone_ids = IdCounter::new();
        zones.refresh(ports.zones.list(), &mut zone_ids).map_err(|_| EngineError::IdsExhausted)?;
        let startup = zones.startup_disk().ok_or(EngineError::NoStartupDisk)?;
        let home = Location { zone: startup, path: config.home.clone() };
        // A file that cannot be read is the default session: the store keeps a broken one aside at the next save and
        // never writes over a newer one.
        let session = ports.navigation.load_session().unwrap_or_default();
        let favourites = ports.navigation.load_favourites();
        let show_hidden = loaded.is_on(SHOW_HIDDEN_SETTING);
        // Each panel's folder, its zone's root and key, and whether it is the kept folder.
        let start_of = |panel| {
            let (location, info, is_kept) = kept::start_folder(&zones, session.panel(panel), &home)?;
            Some((location, info.root.clone(), info.key.clone(), is_kept))
        };
        let (Some(left), Some(right)) = (start_of(PanelId::Left), start_of(PanelId::Right)) else {
            return Err(EngineError::NoStartupDisk);
        };
        let loading = |panel, (location, root, _, is_kept): &(Location, PathBuf, ZoneKey, bool)| {
            let filter = kept::start_filter(session.panel(panel), show_hidden);
            let loading = Panel::loading(location.clone(), root.clone());
            // Only a kept folder walks up when it is not there; a missing home fails as ever.
            let loading = if *is_kept { loading.restoring() } else { loading };
            loading.with_order(loaded.order(panel)).with_filter(filter)
        };
        let panels = Panels::new(loading(PanelId::Left, &left), loading(PanelId::Right, &right));
        let keys = keys::merged_keys(&registry, &loaded);
        let function_keys = ports.keyboard.function_keys();
        let mut state = State::new(zones, zone_ids, panels, config.home.clone(), loaded, keys, function_keys);
        state.recent_lists = ports.recent.load().unwrap_or_default();
        kept::restore_history(&mut state, &session);
        navigation::favourites::start(&mut state, favourites);
        state.panels.set_active(session.active);
        state.menus.at = availability(&state);
        let starts = [(PanelId::Left, left, CancelToken::new()), (PanelId::Right, right, CancelToken::new())];
        state.listings = starts.iter().map(|(panel, _, cancel)| (*panel, cancel.clone())).collect();

        let (session_saver, session_end, session_thread) = saver::start(Arc::clone(&ports.navigation))
            .map_err(|error| EngineError::Spawn { message: error.to_string() })?;
        let workers = Workers::default();
        let zone_wakes = ZoneWakes::new(&workers);
        let inner = Arc::new(Inner {
            registry,
            ports,
            home: config.home,
            applications: config.applications,
            state: SharedState::new(state),
            bus: EventBus::new(),
            schema,
            settings_updates: Mutex::new(()),
            workers,
            zone_wakes: zone_wakes.clone(),
            readers: Readers::default(),
            limits,
            session: session_saver,
            favourites_updates: Mutex::new(()),
        });
        let watched = Arc::downgrade(&inner);
        let look = move || {
            if let Some(inner) = watched.upgrade() {
                look_at_zones(&inner);
            }
        };
        let worker = zone_worker::start(zone_wakes.clone(), look).map_err(|error| {
            // The saver's thread ends with nothing written.
            inner.session.close();
            EngineError::Spawn { message: error.to_string() }
        })?;
        let engine = Self {
            inner,
            zones_worker: Mutex::new(Some(worker)),
            session_worker: Mutex::new(Some((session_end, session_thread))),
        };
        let wakes = zone_wakes.clone();
        engine.inner.ports.zones.watch(Box::new(move || wakes.wake()));
        // What changed between the first list and the watch was told to nobody.
        zone_wakes.wake();
        for (panel, (location, _, key, _), cancel) in starts {
            spawn_listing(&engine.inner, panel, location.path, &key, &cancel)
                .map_err(|error| EngineError::Spawn { message: error.to_string() })?;
        }
        navigation::favourites::look(&engine.inner, None);
        Ok(engine)
    }

    /// A receiver of every event published from now on.
    pub fn subscribe(&self) -> Receiver<Event> {
        self.inner.bus.subscribe()
    }

    /// The whole state the UI draws, with the locale and the theme in use; its bar becomes the one last sent, so read
    /// with `peek` anything that is not the UI.
    pub fn snapshot(&self) -> Result<Snapshot, CommandError> {
        let mut state = self.inner.state.lock()?;
        Ok(sent_snapshot(&self.inner.registry, &mut state))
    }

    /// The snapshot as a reader that is not the UI sees it (an agent's session, a player): the menus last sent to the
    /// UI stay as they were, so no `MenuChanged` or `ButtonsChanged` is lost to the read.
    pub fn peek(&self) -> Result<Snapshot, CommandError> {
        let state = self.inner.state.lock()?;
        Ok(snapshot_of(&self.inner.registry, &state))
    }

    /// The agent's session open now, if any: a read, no event.
    pub fn agent_session(&self) -> Result<Option<AgentSessionId>, CommandError> {
        Ok(self.inner.state.lock()?.agent.session.as_ref().map(|session| session.id))
    }

    /// The UI's first call: takes the system's languages (`navigator.languages`), resolves the locale and returns
    /// the snapshot. A later call replaces the languages and publishes `LocaleChanged` when the locale changes. When
    /// F1–F12 control the Mac while the keymap binds one of them, the first call ever shows the keymap provider's
    /// notice and sets its notice setting.
    pub fn hello(&self, system_languages: &[String]) -> Result<Snapshot, CommandError> {
        let mut state = self.inner.state.lock()?;
        if let Some(locale) = state.settings.set_languages(system_languages, &shipped_locales()) {
            state.queue(Event::LocaleChanged { locale });
        }
        let snapshot = sent_snapshot(&self.inner.registry, &mut state);
        let notice = keys::function_keys_notice(&self.inner.registry, &mut state);
        navigation::favourites::notice(&mut state);
        drop(state);
        if let Some(key) = notice {
            // A failed save is ignored: the notice shows again at the next start.
            let _ = settings::write(&self.inner, &key, SettingValue::Toggle(true));
        }
        self.inner.send_events();
        Ok(snapshot)
    }

    /// The app became active: reads the function-key preference again; `FunctionKeysChanged` when it differs.
    pub fn app_activated(&self) {
        let function_keys = self.inner.ports.keyboard.function_keys();
        let mut state = self.inner.state.lock_lenient();
        if state.function_keys != function_keys {
            state.function_keys = function_keys;
            state.queue(Event::FunctionKeysChanged { function_keys });
        }
        drop(state);
        self.inner.send_events();
    }

    /// The texts for `locale`: the core's and every module's, each key missing in the locale filled from English.
    /// `UnknownLocale` for a tag that does not parse or is not shipped.
    pub fn dictionary(&self, locale: &str) -> Result<Dictionary, CommandError> {
        let parsed = Locale::parse(locale).map_err(|_| CommandError::UnknownLocale { locale: locale.to_owned() })?;
        dictionary_of(&self.inner, &parsed)
    }

    /// The palette's lines for `query`, best first: every described command of the panels and every user command whose
    /// title the query's letters match in order, titles in the current locale, ties broken by the recent runs, then
    /// menu order. An empty query lists the recent runs first, then the rest in menu order.
    pub fn find_commands(&self, query: &str) -> Result<Vec<PaletteEntry>, CommandError> {
        palette::find_commands(&self.inner, KeyContext::Panels, query)
    }

    /// The lines of `find_commands` for the commands of `context`, with that context's chords: the viewer's are in no
    /// palette, an agent lists them beside it.
    pub fn find_commands_in(&self, context: KeyContext, query: &str) -> Result<Vec<PaletteEntry>, CommandError> {
        palette::find_commands(&self.inner, context, query)
    }

    /// The settings page: every setting with its value, and what became of the file.
    pub fn settings(&self) -> Result<SettingsView, CommandError> {
        settings::view(&self.inner)
    }

    /// `Setting(problem)` for a value the schema refuses; `SettingsReadOnly` when the file is newer or unreadable;
    /// saves, then publishes `SettingChanged`, and `ThemeChanged` or `LocaleChanged` when the theme or the resolved
    /// locale changed. A failed save keeps the old value and is `Internal`.
    pub fn update_setting(&self, update: SettingUpdate) -> Result<(), CommandError> {
        settings::update(&self.inner, update)
    }

    /// The key editor's page: `NotAProvider` without a keymap provider.
    pub fn key_editor(&self) -> Result<KeyEditorView, CommandError> {
        let state = self.inner.state.lock()?;
        keys::key_editor_view(&self.inner.registry, &state)
    }

    /// Binds, unbinds or resets keys: `NotAProvider`; `SettingsReadOnly`; for a bind `UnknownAction` (an action no
    /// module declares), `UnknownCommand` (a user command that is not defined) and `KeyTaken` (the chord runs another
    /// command in the context, named by its title). A bind of a chord the command already has and an unbind of a free
    /// chord write nothing; a write saves and sends `SettingChanged` and `KeymapChanged`. A stored changes value that
    /// did not decode is never written over: every edit is refused with `Setting(problem)` until the value is fixed.
    #[expect(clippy::needless_pass_by_value, reason = "the edit is the command's whole argument")]
    pub fn edit_keymap(&self, edit: KeymapEdit) -> Result<(), CommandError> {
        let (_, provision) = self.inner.registry.keymaps().ok_or(CommandError::NotAProvider)?;
        settings::write_computed(&self.inner, provision.changes_setting.as_str(), |state| {
            if let Some(problem) = state.settings.problem(provision.changes_setting.as_str()) {
                return Err(CommandError::Setting(problem.clone()));
            }
            let Some(changes) = keys::edit(&self.inner.registry, state, &edit)? else {
                return Ok(None);
            };
            let structured = Structured::of_key_changes(&changes).ok_or(CommandError::Internal)?;
            Ok(Some(SettingValue::Structured(structured)))
        })
    }

    /// Lists in `panel` a folder of `zone`: the other panel's folder (the one it shows, or the one it is going to)
    /// when that is in `zone`; otherwise the home folder on the startup disk, and the zone's root on another zone.
    pub fn open_zone(&self, panel: PanelId, zone: ZoneId) -> Result<(), CommandError> {
        let location = zone_location(&*self.inner.state.lock()?, panel, zone)?;
        start_listing(&self.inner, panel, location, Arrival::Opened)
    }

    /// Lists the folder `entry` of `panel`: `NotAFolder` for a file or a link, `UnknownEntry` for an id it does
    /// not list.
    pub fn open_entry(&self, panel: PanelId, entry: EntryId) -> Result<(), CommandError> {
        if self.inner.state.lock()?.panels.get(panel).is_parent(entry) {
            return self.open_parent(panel);
        }
        let location = self.inner.state.lock()?.panels.get(panel).folder_of(entry)?;
        match location.path.file_name().map(OsStr::to_os_string) {
            Some(name) => {
                navigation::both::start_followed(&self.inner, panel, location, Arrival::Opened, Follow::Into(name))
            }
            None => start_listing(&self.inner, panel, location, Arrival::Opened),
        }
    }

    /// Lists the folder above the one `panel` is heading to (the folder of its pending open, else the one shown) and
    /// puts the cursor on the folder that was left, so each press goes one level higher; at that zone's root it does
    /// nothing.
    pub fn open_parent(&self, panel: PanelId) -> Result<(), CommandError> {
        let parent = self.inner.state.lock()?.panels.get(panel).parent_of_heading();
        match parent {
            Some((location, left)) => {
                navigation::both::start_followed(&self.inner, panel, location, Arrival::Up { left }, Follow::Up)
            }
            None => Ok(()),
        }
    }

    /// Lists the folder of `panel`'s path `depth` segments below the zone's root (0: the root itself) and puts the
    /// cursor on the folder that was left. The current depth lists a panel that is not current again, its cursor and its
    /// selection kept; on any other panel it does nothing, as a depth below it.
    pub fn open_ancestor(&self, panel: PanelId, depth: u32) -> Result<(), CommandError> {
        let ancestor = self.inner.state.lock()?.panels.get(panel).ancestor(depth);
        match ancestor {
            Some((location, left)) => start_listing(&self.inner, panel, location, Arrival::Up { left }),
            None => list_stale_again(&self.inner, panel, depth),
        }
    }

    /// Back in `panel`'s history: lists the folder; one found gone (`NotFound`, `NotAFolder`, `Gone`, its zone not
    /// listed) is forgotten and the next one tried; none left: nothing moves, `OpenFailed` with `core.history.gone`.
    /// At the end of the list: nothing. After shutdown nothing starts.
    pub fn go_back(&self, panel: PanelId) -> Result<(), CommandError> {
        navigation::history::go(&self.inner, panel, Way::Back)
    }

    /// Forward in `panel`'s history, as `go_back`.
    pub fn go_forward(&self, panel: PanelId) -> Result<(), CommandError> {
        navigation::history::go(&self.inner, panel, Way::Forward)
    }

    /// The root of the zone `panel` is heading to, or a folder of the Mac's in the zone that holds it
    /// (`ZoneTable::zone_at`); one in no zone is `Source(NotFound)`; a missing one fails as any open (`OpenFailed`).
    /// `Arrival::Opened`, so it is history.
    pub fn open_place(&self, panel: PanelId, place: Place) -> Result<(), CommandError> {
        navigation::places::open_place(&self.inner, panel, place)
    }

    /// Both panels' back and forward and the recent folders emptied, in memory and in `session.json`; an open list of
    /// them closes (`PickerChanged`), nothing else shown changes.
    pub fn clear_history(&self) -> Result<(), CommandError> {
        navigation::history::clear(&mut *self.inner.state.lock()?);
        self.inner.send_events();
        kept::remember(&self.inner);
        Ok(())
    }

    /// Each panel lists the folder the other is heading to (`heading_to`), both taken under one lock, then listed left
    /// first, `Arrival::Opened` each: history of both. The active panel stays active. After shutdown nothing starts.
    pub fn swap_panels(&self) -> Result<(), CommandError> {
        navigation::both::swap_panels(&self.inner)
    }

    /// The other panel lists `panel`'s folder (`heading_to`), `Arrival::Opened`.
    pub fn mirror_panel(&self, panel: PanelId) -> Result<(), CommandError> {
        navigation::both::mirror_panel(&self.inner, panel)
    }

    /// The other panel lists the folder under `panel`'s cursor (`Arrival::Opened`); on `..`, `panel`'s parent
    /// (`parent_of_heading`, `Arrival::Up { left }`: the other's cursor lands on `panel`'s folder; at the root
    /// nothing); `NotAFolder` for a file or a link; no cursor: nothing.
    pub fn open_in_other(&self, panel: PanelId) -> Result<(), CommandError> {
        navigation::both::open_in_other(&self.inner, panel)
    }

    /// Turns the link over: `LinkedChanged { linked, reason: None }`, then `MenuChanged` (the check).
    pub fn toggle_linked(&self) -> Result<(), CommandError> {
        navigation::both::toggle_linked(&self.inner)
    }

    /// Asks Go to folder for `panel`, the panel's folder proposed as the field writes it. The answer, through
    /// `answer_question`, lists the path typed (`Arrival::GoneTo`): a file's folder with the cursor on it; a path that
    /// names nothing asks again with its text and its problem. After shutdown asks nothing.
    pub fn go_to_folder(&self, panel: PanelId) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        navigation::go_to::ask_go_to(&mut state, panel, None, None)?;
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// The picker: opens, filters, picks from or closes a panel's; `PickerChanged` after each request; `NoPicker`,
    /// `UnknownPickerItem`, `PlaceMissing`. A history or recent list asks, on a worker, whether each folder of the Mac's
    /// disks is still there, and marks the gone ones `missing` in a second `PickerChanged`. A pick lists its item as
    /// `Arrival::Picked`. After shutdown nothing starts.
    #[expect(clippy::needless_pass_by_value, reason = "the public API takes the request the IPC deserialised")]
    pub fn picker(&self, request: PickerRequest) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        if state.shut_down {
            return Ok(());
        }
        let (look, prepared) = navigation::pickers::request(&self.inner, &mut state, &request)?;
        drop(state);
        self.inner.send_events();
        if let Some(look) = look {
            navigation::pickers::spawn_look(&self.inner, look);
        }
        for prepared in prepared {
            spawn_prepared(&self.inner, prepared);
        }
        Ok(())
    }

    /// A favourite's tab clicked, or its menu's Open / Open in the other panel; a both-panels one sets both, whatever
    /// `target`. `UnknownFavourite`; a group: `UnknownFavourite`; a favourite not available: `Source(NotMounted)` when
    /// its zone is listed and not mounted, else `Source(Gone)`. `Arrival::Picked`: history. After shutdown nothing
    /// starts.
    pub fn open_favourite(
        &self,
        panel: PanelId,
        favourite: FavouriteId,
        target: PickTarget,
    ) -> Result<(), CommandError> {
        navigation::favourites::open(&self.inner, panel, favourite, target)
    }

    /// Changes the list: an edit that asks returns once asked; the others save, then `FavouritesChanged`.
    /// `FavouritesReadOnly` for a newer file; `FavouritesUnwritable` when the save failed (nothing changed).
    #[expect(clippy::needless_pass_by_value, reason = "the public API takes the edit the IPC deserialised")]
    pub fn edit_favourites(&self, edit: FavouriteEdit) -> Result<(), CommandError> {
        navigation::favourites::edit(&self.inner, &edit)
    }

    /// The tab's menu for `panel`'s row: a folder's Open in the other panel, Rename…, Remove; a both-panels one's
    /// Rename…, Remove; a group's folders (Open each), a separator, Rename…, Remove (gap 07-9). It changes nothing.
    pub fn favourite_menu(&self, panel: PanelId, favourite: FavouriteId) -> Result<Vec<MenuItem>, CommandError> {
        favourite_menu_of(&self.inner, panel, favourite)
    }

    /// Lists, on a worker, the folder of `text` (what is before its last `/`) and answers `FolderCompletions`: the
    /// folders whose name starts with the rest, case folded, in name order, at most 50, written whole with a `/`.
    /// A later text cancels the earlier one. `UnknownQuestion` when `question` is not a shown Go to folder.
    pub fn complete_folder(&self, question: QuestionId, text: String) -> Result<(), CommandError> {
        navigation::go_to::complete_folder(&self.inner, question, text)
    }

    /// Moves the cursor of `panel` and publishes the panel.
    #[expect(clippy::needless_pass_by_value, reason = "a command takes its arguments as the IPC delivers them: owned")]
    pub fn move_cursor(&self, panel: PanelId, to: CursorMove) -> Result<(), CommandError> {
        self.change_panel(panel, |shown| shown.move_cursor(&to))
    }

    /// Shows `count` rows of `panel` from `first` and publishes the panel; `count` is clamped to `1..=MAX_WINDOW`,
    /// `first` to the listing. The cursor does not move.
    pub fn show_rows(&self, panel: PanelId, first: u32, count: u32) -> Result<(), CommandError> {
        self.change_panel(panel, |shown| {
            shown.show_rows(first, count);
            Ok(())
        })
    }

    /// Sorts `panel` by `key`, or reverses it when it is sorted by `key`; the panel is published once sorted, and the
    /// sort is remembered (a save that fails is silent). After shutdown nothing starts.
    pub fn sort_by(&self, panel: PanelId, key: SortKey) -> Result<(), CommandError> {
        sorting::sort_by(&self.inner, panel, key)
    }

    /// Turns "Folders before files" over for both panels, saved as `update_setting` saves: `SettingsReadOnly` when the
    /// file may not be written. The panels are published once sorted, the left one first. After shutdown nothing
    /// starts.
    pub fn toggle_folders_first(&self) -> Result<(), CommandError> {
        sorting::toggle_folders_first(&self.inner)
    }

    /// Turns "Show hidden files" over for both panels, saved as `update_setting` saves: `SettingsReadOnly` when the
    /// file may not be written. Both panels are published, the left one first. After shutdown nothing changes.
    pub fn toggle_hidden(&self) -> Result<(), CommandError> {
        navigation::toggle_hidden(&self.inner)
    }

    /// Changes `panel`'s quick filter or mask and publishes the panel; the rows follow at once, under the lock. After
    /// shutdown nothing changes.
    pub fn filter(&self, panel: PanelId, request: FilterRequest) -> Result<(), CommandError> {
        navigation::filter(&self.inner, panel, request)
    }

    /// Moves `panel`'s cursor to the first shown name starting with `text`, else holding it (case folded), and
    /// publishes the panel; `false` when none does (the cursor stays, no event). After shutdown `false`.
    #[expect(clippy::needless_pass_by_value, reason = "a command takes its arguments as the IPC delivers them: owned")]
    pub fn quick_search(&self, panel: PanelId, text: String) -> Result<bool, CommandError> {
        navigation::quick_search(&self.inner, panel, &text)
    }

    /// Asks the mask for `panel`'s filter; returns once asked. The answer, through `answer_question`, sets the panel's
    /// mask and remembers it in `recent.json`; Cancel changes nothing.
    pub fn filter_by_mask(&self, panel: PanelId) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        navigation::ask_filter_mask(&mut state, panel)?;
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// Changes `panel`'s selection and publishes the panel (`ToggleByKey` may also start a sizing and move the
    /// cursor). `UnknownEntry` for a stale entry.
    #[expect(clippy::needless_pass_by_value, reason = "the public API takes the request the IPC deserialised")]
    pub fn select(&self, panel: PanelId, request: SelectRequest) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        let sizing = selection::select(&mut state, panel, &request)?;
        drop(state);
        self.inner.send_events();
        if let Some(sizing) = sizing {
            sizes::spawn_sizing(&self.inner, sizing);
        }
        Ok(())
    }

    /// Marks the folders `which` names `Counting` (those not counted yet), publishes, and sizes them on a worker.
    /// The panel is published even when no folder is left to size. After shutdown nothing starts.
    pub fn size_folders(&self, panel: PanelId, which: SizeScope) -> Result<(), CommandError> {
        sizes::size_folders(&self.inner, panel, which)
    }

    /// Counts the cursor's entry or the selection on a worker; the status line says the tally. The panel is published
    /// even when there is nothing to count. After shutdown nothing starts.
    pub fn count_entries(&self, panel: PanelId) -> Result<(), CommandError> {
        sizes::count_entries(&self.inner, panel)
    }

    /// Cancels every sizing and counting of `panel`; their folders not counted go back to `Unknown`. Publishes the
    /// panel only when something was cancelled.
    pub fn cancel_sizing(&self, panel: PanelId) -> Result<(), CommandError> {
        sizes::cancel_sizing(&self.inner, panel)
    }

    /// Opens, changes or closes the viewer: refused or accepted at once, the first word in the snapshot before it
    /// returns; the rest comes as `ViewerChanged`. After shutdown nothing opens.
    #[expect(clippy::needless_pass_by_value, reason = "the request is the command's whole argument")]
    pub fn viewer(&self, request: ViewerRequest) -> Result<(), CommandError> {
        viewer::request(&self.inner, &request)
    }

    /// The whole text of the file `viewer` shows, decoded, for the colours of its language; only one that the body said
    /// is `whole`. It is what the session keeps: no disk is read. `UnknownViewer` for another viewer and for a text
    /// that is not kept.
    pub fn viewer_text(&self, viewer: ViewerId) -> Result<String, CommandError> {
        // The lock is held for the `Arc` alone.
        let text = self.inner.state.lock_lenient().viewers.text_of(viewer);
        text.map(|text| text.to_string()).ok_or(CommandError::UnknownViewer)
    }

    /// The channel: `path` is the address's path, its escapes as they came. Reads the disk: never on the main thread.
    pub fn serve(&self, path: &str) -> Served {
        viewer::serve(&self.inner, path)
    }

    /// Whether an address with `token` may still be served; reads nothing. Whatever ends a token is told by a
    /// `ViewerChanged` published after it.
    pub fn is_token_alive(&self, token: &str) -> bool {
        self.inner.state.lock_lenient().viewers.is_token_alive(token)
    }

    /// What a click in the shown page asks for. `true`: the address is the page shown, and the web view may go on.
    /// `false`: it may not; what the address means was handed to the viewer's worker. Reads nothing and never waits.
    pub fn page_navigates(&self, address: &str) -> bool {
        viewer::page_navigates(&self.inner, address)
    }

    /// Opens, enters, leaves or closes the breakdown; returns at once, the walk reports through `BreakdownChanged`.
    /// `NotAFolder` for a `Show` whose cursor is not a folder or an `Into` a file's line, `UnknownLine` for an `Into`
    /// a line not shown. After shutdown nothing starts.
    #[expect(clippy::needless_pass_by_value, reason = "the public API takes the request the IPC deserialised")]
    pub fn breakdown(&self, request: BreakdownRequest) -> Result<(), CommandError> {
        breakdown::request(&self.inner, &request)
    }

    /// Ejects, unmounts or mounts `zone`: refused at once, or accepted; what the system refuses comes as `ZoneActFailed`,
    /// a success as the change of the zones. An operation on the disk refuses it and goes on. Nothing after shutdown.
    pub fn act_on_zone(&self, zone: ZoneId, act: ZoneAct) -> Result<(), CommandError> {
        zone_acts::act_on_zone(&self.inner, zone, act)
    }

    /// Gives the focus to `panel` and publishes `ActivePanelChanged`.
    pub fn activate_panel(&self, panel: PanelId) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        state.panels.set_active(panel);
        state.queue(Event::ActivePanelChanged { panel });
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// Publishes `ActivePanelChanged` for the panel active now, changing nothing: the barrier of a reader of the
    /// events, which a panel switched by the user meanwhile does not undo.
    pub fn activate_panel_again(&self) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        let panel = state.panels.active();
        state.queue(Event::ActivePanelChanged { panel });
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// Runs `action` on what `panel` shows and returns once the run has started; the module's views, failures and
    /// navigations arrive as events. `UnknownAction` for an id no module offers, `NotApplicable` when the cursor or
    /// selection does not meet the action's `Applies`, `ActionRunning` while another action runs.
    pub fn run_action(&self, action: &ActionId, panel: PanelId) -> Result<(), CommandError> {
        start_action(&self.inner, action, panel)
    }

    /// Runs the user command `command` on what `panel` shows; returns once the run has started. `UnknownCommand` for
    /// an id the list does not hold (or without a provider), `CommandNotApplicable` when the cursor or the selection
    /// it needs is missing, `ActionRunning` while an action or a program runs. Its asked texts and its first-run
    /// confirmation come as questions; its failure as `ProgramFailed`; a shown output as a view.
    pub fn run_user_command(&self, command: UserCommandId, panel: PanelId) -> Result<(), CommandError> {
        start_user_command(&self.inner, command, panel)
    }

    /// The commands' page: the provider's commands and buttons as stored, `placeholder_views()` and what a button may
    /// run. `NotAProvider` without a provider.
    pub fn user_commands(&self) -> Result<UserCommandsView, CommandError> {
        let state = self.inner.state.lock()?;
        user_commands_view(&self.inner.registry, &state)
    }

    /// Changes the commands or the buttons through the settings, one write at a time: `NotAProvider` without a
    /// provider; `SettingsReadOnly` for a read-only file; `UnknownCommand` for an id the list does not hold;
    /// `InvalidFields` from `UserCommand::check` or `ButtonDraft::check` (nothing saved). A stored `commands.list`
    /// (for a button edit, `commands.buttons`; for a removal also `hotkeys.changes` and `commands.buttons`) that did
    /// not decode is never written over: the edit is refused `Setting(problem)` and nothing is saved. A new id is one
    /// more than the highest stored (1 for the first). A removed command's key changes and buttons are dropped in the
    /// same save. After a save: `SettingChanged`, then for a command the merged keymap again and `KeymapChanged` (its
    /// menu holds the user menu anew), then `ButtonsChanged` when the bar differs.
    pub fn edit_user_commands(&self, edit: UserCommandsEdit) -> Result<(), CommandError> {
        match edit {
            UserCommandsEdit::SaveButton { .. }
            | UserCommandsEdit::RemoveButton { .. }
            | UserCommandsEdit::MoveButton { .. } => edit_buttons(&self.inner, edit),
            _ => edit_user_commands(&self.inner, edit),
        }
    }

    /// Closes a module view the UI shows and publishes `ViewClosed`; `UnknownView` for an id never shown or
    /// already closed.
    pub fn close_view(&self, view: ViewId) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        if !state.views.remove(&view) {
            return Err(CommandError::UnknownView { view });
        }
        state.queue(Event::ViewClosed { view });
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// Asks for a mask with the proposal of `panel`'s cursor; returns once asked. The answer, through
    /// `answer_question`, selects or unselects what the mask matches and publishes the panel; Cancel changes nothing.
    pub fn select_by_mask(&self, panel: PanelId, mode: MaskMode) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        ask_mask(&mut state, panel, mode)?;
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// Asks the compare form; returns once asked. The answer, through `answer_question`, selects in both panels what
    /// differs and publishes them; Cancel changes nothing.
    pub fn compare_panels(&self) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        ask_compare(&mut state)?;
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// Asks the save form for `panel`; returns once asked. The answer, through `answer_question`, writes the
    /// selection's names or full paths as `WriteText`, requested by the engine; Cancel changes nothing.
    pub fn save_selection(&self, panel: PanelId) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        ask_save(&mut state, panel)?;
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// Reads the file `entry` of `panel` on a worker and replaces the selection with the entries it lists; every
    /// problem is said in the status line. `UnknownEntry` for a stale entry.
    pub fn load_selection(&self, panel: PanelId, entry: EntryId) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        if state.shut_down {
            return Ok(());
        }
        let read = load_list(&mut state, panel, entry)?;
        drop(state);
        self.inner.send_events();
        if let Some(read) = read {
            spawn_read(&self.inner, read);
        }
        Ok(())
    }

    /// The right-click menu of `entry` in `panel` (`None`: the panel's background). The cursor moves to the entry and
    /// the panel becomes the active one, so a chosen item runs, as its key would, on what the menu was opened on; the
    /// selection never changes. `UnknownEntry` for a stale entry.
    pub fn context_menu(&self, panel: PanelId, entry: Option<EntryId>) -> Result<Vec<MenuItem>, CommandError> {
        context_menu_of(&self.inner, panel, entry)
    }

    /// The menu of `zone`'s tab: what can be done to it, nothing for a zone that offers no act. `UnknownZone`. It changes
    /// nothing: neither the active panel nor a cursor.
    pub fn zone_menu(&self, zone: ZoneId) -> Result<Vec<MenuItem>, CommandError> {
        zone_menu_of(&self.inner, zone)
    }

    /// Asks whether to quit; returns once asked. Quit, through `answer_question`, publishes `QuitConfirmed`.
    pub fn ask_quit(&self) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        ask_quit(&mut state)?;
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// Cancels the running operation `operation`: `NotRunning` when it is not the one running (or none is). It ends
    /// with `OperationFinished` and what it did so far.
    pub fn cancel_operation(&self, operation: OperationId) -> Result<(), CommandError> {
        operations::cancel(&self.inner, operation)
    }

    /// Answers the shown question: `UnknownQuestion` unless `id` is the one shown, `BadAnswer` for an answer it does
    /// not offer or values that do not fit its fields, `InvalidFields` with the problem under each refused field (the
    /// question stays shown). On Cancel the asker's run is cancelled too. The mask dialog's answer is applied before
    /// this returns, and the masks it remembers are saved after it (a failed save is silent). Publishes
    /// `QuestionClosed` and the next `QuestionAsked`.
    pub fn answer_question(
        &self,
        id: QuestionId,
        answer: AnswerKey,
        for_all: bool,
        values: Vec<FieldAnswer>,
    ) -> Result<(), CommandError> {
        self.answer_as(Answerer::User, id, answer, for_all, values)
    }

    /// `answer_question` for `by`. An agent's answer: `NoAgent` for a session not open; then, the question being the
    /// shown one, `NeedsTheUser` when `agent_may_answer` refuses (nothing changes, no event); then as the user's.
    pub fn answer_as(
        &self,
        by: Answerer,
        id: QuestionId,
        answer: AnswerKey,
        for_all: bool,
        values: Vec<FieldAnswer>,
    ) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        let kept = agent::check_answer(&mut state, by, id, answer)?;
        let (answered, events) = state.questions.answer(id, answer, for_all, values)?;
        // The question is closed: a completion still listing for it has nothing left to tell.
        if let Some(running) = state.navigation.completion.take() {
            running.cancel();
        }
        state.agent.answered.extend(kept);
        for event in events {
            state.queue(event);
        }
        // The run is cancelled before its asker wakes, so a woken run sees its token cancelled.
        let cancelled = answer == AnswerKey::Cancel;
        let mut remembered = None;
        let mut launch = None;
        let mut listing = None;
        let mut named = None;
        let mut opening = None;
        match answered.asker() {
            Asker::Operation(id) => {
                if cancelled {
                    operations::cancel_asker(&state, *id);
                }
            }
            Asker::Action(_) | Asker::Program(_) => {
                if cancelled && let Some(action) = &state.action {
                    action.cancel();
                }
            }
            Asker::Mask(ask) => {
                if let Some(reply) = answered.reply() {
                    remembered = apply_mask(&mut state, ask, reply);
                }
            }
            Asker::FilterMask(ask) => {
                if let Some(reply) = answered.reply() {
                    remembered = navigation::apply_filter_mask(&mut state, ask, reply);
                    check_availability(&self.inner.registry, &mut state);
                }
            }
            Asker::Compare(ask) => {
                if let Some(reply) = answered.reply() {
                    apply_compare(&mut state, ask, reply);
                }
            }
            Asker::Quit => {
                if let Some(reply) = answered.reply() {
                    apply_quit(&mut state, reply);
                }
            }
            Asker::SaveList(ask) => {
                if let Some(reply) = answered.reply() {
                    launch = apply_save(&mut state, ask, reply);
                }
            }
            Asker::GoTo(ask) => {
                if let Some(reply) = answered.reply() {
                    listing = navigation::go_to::apply_go_to(&mut state, ask, reply);
                }
            }
            Asker::Favourite(ask) => {
                named = answered.reply().and_then(|reply| navigation::favourites::answered(ask, reply));
            }
            Asker::OpenAddress(ask) => {
                if answered.reply().is_some_and(|reply| reply.answer == AnswerKey::Confirm) {
                    viewer::begin_opening(&mut state);
                    opening = Some(ask.clone());
                }
            }
        }
        answered.wake();
        drop(state);
        self.inner.send_events();
        if let Some(launch) = launch {
            operations::launch(&self.inner, launch);
        }
        if let Some(listing) = listing {
            spawn_prepared(&self.inner, listing);
        }
        if let Some(ask) = opening {
            viewer::open_answered(&self.inner, ask);
        }
        // A failed save keeps the lists in memory and says nothing: it loses none of the user's files.
        if let Some(lists) = remembered {
            let _ = self.inner.ports.recent.save(&lists);
        }
        // The name is saved once the dialog closed: its refusal is the answer's, for the UI to show.
        match named {
            Some((ask, name)) => navigation::favourites::apply_name(&self.inner, &ask, &name),
            None => Ok(()),
        }
    }

    /// Whether the agent may give `answer` to the shown question `id` in `place` (`agent_may_answer` with the
    /// question's asker): a read, no event. `UnknownQuestion` when `id` is not shown.
    pub fn agent_may(&self, id: QuestionId, answer: AnswerKey, place: AgentPlace) -> Result<bool, CommandError> {
        agent::may(&self.inner, id, answer, place)
    }

    /// The menu's check of "Let an agent control this window": the app calls it once its socket listens (`true`) or is
    /// gone (`false`). Off ends a session (`AgentDisconnected`). `MenuChanged` when the check changes.
    pub fn set_agent_listening(&self, on: bool) -> Result<(), CommandError> {
        agent::set_listening(&self.inner, on)
    }

    /// A session begins: `AgentConnected` with its view. `ControlOff` while not listening, `AgentConnected` (the error)
    /// while one is open.
    pub fn agent_connected(&self, place: AgentPlace) -> Result<AgentSessionId, CommandError> {
        agent::connected(&self.inner, place)
    }

    /// The session ends, whoever ends it (the agent, Disconnect, the switch, the quit): `AgentDisconnected`; a session
    /// already ended does nothing. Its open question stays shown, for the user; a running operation runs on.
    pub fn agent_disconnected(&self, session: AgentSessionId) {
        agent::disconnected(&self.inner, session);
    }

    /// Lists one command of `session` in the window: numbered, `AgentCommand`; the oldest line goes past
    /// `AGENT_LINES`; each detail kept as `agent_text` cuts it. `NoAgent` for a session that is not the open one.
    pub fn agent_note(
        &self,
        session: AgentSessionId,
        tool: Text,
        details: Vec<String>,
        outcome: AgentOutcome,
    ) -> Result<(), CommandError> {
        agent::note(&self.inner, session, tool, details, outcome)
    }

    /// The journal's switch (`Ports.journal`): `MenuChanged` when the check changes; `JournalUnreadable` when the
    /// folder cannot be made.
    pub fn set_debug_journal(&self, on: bool) -> Result<(), CommandError> {
        // The journal's own lock is taken outside the state's: a run may hold it while it writes a line.
        let journal = &self.inner.ports.journal;
        journal.set_on(on).map_err(journal_refused)?;
        let now = journal.is_on();
        let mut state = self.inner.state.lock()?;
        if state.agent.journal != now {
            state.agent.journal = now;
            let menu = menu_bar_of(&self.inner.registry, &state);
            state.queue(Event::MenuChanged { menu });
        }
        drop(state);
        self.inner.send_events();
        Ok(())
    }

    /// A page of the journal.
    pub fn journal(&self, read: JournalRead) -> Result<JournalPage, CommandError> {
        self.inner.ports.journal.read(read).map_err(journal_refused)
    }

    /// `count` rows of `panel`'s listing from `first`, `count` clamped to `1..=MAX_WINDOW`; a `first` past the
    /// listing gives no row. The panel's window, its cursor and its events do not change.
    pub fn rows(&self, panel: PanelId, first: u32, count: u32) -> Result<RowWindow, CommandError> {
        let state = self.inner.state.lock()?;
        Ok(state.panels.get(panel).rows_from(first, count))
    }

    /// The engine's shared part, for the unit tests that reach into the state.
    #[cfg(test)]
    pub(crate) fn inner(&self) -> &Arc<Inner> {
        &self.inner
    }

    /// Waits until no thread of the engine runs, at most `limit`.
    #[cfg(test)]
    pub(crate) fn wait_idle(&self, limit: Duration) -> bool {
        self.inner.workers.wait(limit)
    }

    /// Cancels every running piece of work and waits for it at most 5 s; a second call does nothing.
    pub fn shutdown(&self) {
        {
            let mut state = self.inner.state.lock_lenient();
            if state.shut_down {
                return;
            }
            // The last session, put before nothing more is remembered; it is written once the lock is released.
            self.inner.session.put(kept::session_of(&state));
            state.shut_down = true;
            for running in std::mem::take(&mut state.listings).into_values() {
                running.cancel();
            }
            state.last_listings.clear();
            for (_, running) in std::mem::take(&mut state.list_reads).into_values() {
                running.cancel();
            }
            for running in std::mem::take(&mut state.sizings).into_values().flatten() {
                running.cancel();
            }
            if let Some(open) = &state.breakdown {
                open.cancel();
            }
            state.viewers.end();
            viewer::end_quick_view(&self.inner.registry, &mut state);
            if let Some(open) = &state.navigation.picker {
                open.cancel();
            }
            if let Some(running) = state.navigation.completion.take() {
                running.cancel();
            }
            operations::shut_down(&mut state);
            state.questions.shut_down();
            if let Some(running) = state.action.take() {
                running.cancel();
            }
            // An act that waits for the system ends without a word: macOS may still do it.
            for running in std::mem::take(&mut state.zone_acts) {
                running.cancel();
            }
        }
        // Before any wait: on the main thread it is closed right here.
        viewer::settle_quick_look(&self.inner);
        self.inner.session.close();
        self.inner.zone_wakes.close();
        self.inner.workers.close();
        // One limit for every wait below: the threads and the session's last write together.
        let deadline = Instant::now().checked_add(self.inner.limits.shutdown).unwrap_or_else(Instant::now);
        // A look that hangs is left to the process's end, and its thread with it.
        if self.inner.workers.wait(self.inner.limits.shutdown) {
            let worker = self.zones_worker.lock().unwrap_or_else(PoisonError::into_inner).take();
            if let Some(worker) = worker {
                let _ = worker.join();
            }
        }
        // A write that hangs is left to the process's end, as a look at the zones is.
        let session = self.session_worker.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some((ended, thread)) = session
            && !matches!(
                ended.recv_timeout(deadline.saturating_duration_since(Instant::now())),
                Err(RecvTimeoutError::Timeout)
            )
        {
            let _ = thread.join();
        }
    }

    fn change_panel(
        &self,
        panel: PanelId,
        change: impl FnOnce(&mut Panel) -> Result<(), CommandError>,
    ) -> Result<(), CommandError> {
        let mut state = self.inner.state.lock()?;
        change(state.panels.get_mut(panel))?;
        state.queue_panel(panel);
        drop(state);
        self.inner.send_events();
        Ok(())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// The merged dictionary of `locale`; `UnknownLocale` for one that is not shipped.
pub(crate) fn dictionary_of(inner: &Inner, locale: &Locale) -> Result<Dictionary, CommandError> {
    let registry = &inner.registry;
    if !registry.shipped().contains(locale) {
        return Err(CommandError::UnknownLocale { locale: String::from(locale.clone()) });
    }
    let core = core_dictionary(locale).map_err(|_| CommandError::Internal)?;
    merged(core, registry.translation(locale), registry.english()).map_err(|_| CommandError::Internal)
}

/// The snapshot sent to the UI: the availability its bar is built with, and its button bar, become the ones last
/// sent, so no older bar follows it.
fn sent_snapshot(registry: &Registry, state: &mut State) -> Snapshot {
    let snapshot = snapshot_of(registry, state);
    state.menus.at = availability(state);
    state.menus.buttons = Some(snapshot.buttons.clone());
    snapshot
}

/// The snapshot, the state unchanged.
fn snapshot_of(registry: &Registry, state: &State) -> Snapshot {
    let buttons = buttons_view(registry, state);
    let actions = registry.actions(&state.keys.panels.bindings);
    Snapshot {
        left: state.panel_view(PanelId::Left),
        right: state.panel_view(PanelId::Right),
        active: state.panels.active(),
        zones: state.zones.views(),
        keymap: state.keys.panels.bindings.clone(),
        viewer_keymap: state.keys.viewer.bindings.clone(),
        file_command_kinds: file_command_kinds(),
        actions,
        locale: state.settings.locale(&shipped_locales()),
        theme: state.settings.theme(),
        question: state.questions.view(),
        operation: state.operation.as_ref().map(operations::RunningOperation::view),
        function_keys: state.function_keys,
        menu: menu_bar_of(registry, state),
        buttons,
        breakdown: state.breakdown.as_ref().map(Breakdown::view),
        picker: state.navigation.picker.as_ref().map(|open| open.view(state)),
        viewer: state.viewers.view(),
        quick_view: state.viewers.quick_view(),
        linked: state.navigation.linked,
        agent: state.agent.session.as_ref().map(Session::view),
        favourites: navigation::favourites::view_of(state),
    }
}

/// Reads `Zones::list`, refreshes the table, drops the last listings of the gone zones, moves the panels that show a
/// gone zone home and lists those again whose zone answers again (`prepare_answered`). One that only waits for an
/// open of a gone zone keeps its folder: the open runs on and ends in words of its own (`end_listing`). Queues
/// `ZonesChanged` only when a `ZoneView` differs, and `PanelChanged` for the panels on a zone whose space changed or
/// that does not answer any more. Called by `commander-zones` alone, with no lock held, so the newest list is the
/// last one taken.
fn look_at_zones(inner: &Arc<Inner>) {
    let Some((listings, came)) = refresh_table(inner) else {
        return;
    };
    inner.send_events();
    for prepared in listings {
        spawn_prepared(inner, prepared);
    }
    viewer::settle_quick_look(inner);
    if !came.is_empty() {
        navigation::favourites::look(inner, Some(&came));
    }
}

/// Takes the list into the table under the state lock; returns the listings to start once the lock is released and
/// the zones that came (`Refreshed.came`), for the favourites' look; `None` when the list was not taken, as after
/// shutdown.
fn refresh_table(inner: &Inner) -> Option<(Vec<Prepared>, Vec<ZoneId>)> {
    let listed = inner.ports.zones.list();
    let mut guard = inner.state.lock().ok()?;
    let state = &mut *guard;
    if state.shut_down {
        return None;
    }
    let spaces = PANELS.map(|panel| state.panel_space(panel));
    let favourites = navigation::favourites::view_of(state);
    let refreshed = state.zones.refresh(listed, &mut state.zone_ids).ok()?;
    let (gone, came) = (refreshed.gone, refreshed.came);
    state.last_listings.retain(|zone, _| !gone.contains(zone));
    if refreshed.changed {
        operations::zones_gone(state, &gone);
        state.queue(Event::ZonesChanged { zones: state.zones.views() });
        breakdown::zones_changed(state);
        viewer::zones_changed(&inner.registry, state);
        navigation::pickers::zones_changed(state);
    }
    navigation::favourites::zones_changed(state, &favourites);
    let startup = state.zones.startup_disk();
    let mut listings = Vec::new();
    for (panel, space) in PANELS.into_iter().zip(spaces) {
        let shown = state.panels.get(panel);
        if !gone.contains(&shown.location().zone) {
            let was_stale = shown.is_stale();
            if let Some(again) = prepare_answered(state, panel) {
                listings.push(again);
            } else if state.panel_space(panel) != space || state.panels.get(panel).is_stale() != was_stale {
                state.queue_panel(panel);
            }
            continue;
        }
        let home = startup.map(|zone| Location { zone, path: inner.home.clone() });
        if let Some(going_home) = home.and_then(|home| prepare(state, panel, home, Arrival::ZoneGone)) {
            listings.push(going_home);
        } else {
            // No startup disk is left to go home to: the panel says its zone is gone.
            if let Some(running) = state.listings.remove(&panel) {
                running.cancel();
            }
            state.panels.get_mut(panel).failed(SourceError::Gone);
            state.queue_panel(panel);
            apply_waiting(state, panel);
        }
    }
    Some((listings, came))
}

/// The folder `open_zone` lists for `zone` in `panel` (decision 11), under the lock; `UnknownZone`: the other panel's
/// folder (the one it shows, or the one it is going to) when that is in `zone`; otherwise the home folder on the startup
/// disk, and the zone's root on another zone.
pub(crate) fn zone_location(state: &State, panel: PanelId, zone: ZoneId) -> Result<Location, CommandError> {
    let root = state.zones.info(zone).ok_or(CommandError::UnknownZone { zone })?.root.clone();
    let other = state.panels.get(panel.other()).heading_to();
    if other.zone == zone {
        Ok(other.clone())
    } else {
        Ok(state.home().filter(|home| home.zone == zone).unwrap_or(Location { zone, path: root }))
    }
}

/// The journal's refusal as the engine's: a run not kept is named by its number.
fn journal_refused(error: JournalError) -> CommandError {
    match error {
        JournalError::Unreadable { detail } => CommandError::JournalUnreadable { detail },
        JournalError::NoRun { run } => CommandError::JournalUnreadable { detail: format!("run {run} is not kept") },
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Sender, channel};

    use commander_core::{
        ByteSize, Capabilities, FolderSource, ListingSink, ListingState, Space, ZoneFiles, ZoneInfo, ZoneKey, ZoneKind,
        ZoneState, ZoneView, ZonesWatcher,
    };
    use commander_testing::{FakeFolderSource, FakeZones, Gate, Node, startup_disk};

    use super::*;
    use crate::testing::{
        Setup, TestModule, descriptor, engine_on, engine_over_zones, engine_with_shutdown_limit, next_event, root,
    };

    const GUARD: Duration = Duration::from_secs(10);

    fn volume() -> ZoneInfo {
        ZoneInfo {
            key: ZoneKey::new("/Volumes/Stick"),
            kind: ZoneKind::Volume,
            name: "Stick".to_owned(),
            root: "/Volumes/Stick".into(),
            space: None,
            state: ZoneState::Ready,
            parts: None,
            epoch: 0,
            volume: None,
        }
    }

    /// Adds `volume()` read through `source`, and returns its id once the zones are published.
    fn add_volume(setup: &Setup, source: Arc<dyn FolderSource>) -> ZoneId {
        setup.zones.add(volume(), source);
        let Event::ZonesChanged { zones } = next_event(&setup.events, |e| matches!(e, Event::ZonesChanged { .. }))
        else {
            unreachable!("only zones are awaited")
        };
        assert!(setup.engine.wait_idle(GUARD));
        zones.into_iter().find(|zone: &ZoneView| zone.kind == ZoneKind::Volume).unwrap().id
    }

    fn both_ready(setup: &Setup) {
        for _ in PANELS {
            next_event(
                &setup.events,
                |e| matches!(e, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
            );
        }
        assert!(setup.engine.inner.workers.wait(GUARD));
    }

    /// Tells when a listing has begun, then waits on its gate whatever the cancel says.
    struct Stubborn {
        entered: Mutex<Sender<()>>,
        gate: Gate,
    }

    impl FolderSource for Stubborn {
        fn capabilities(&self) -> Capabilities {
            Capabilities::none()
        }

        fn list(&self, _: &Path, _: &CancelToken, _: &mut dyn ListingSink) -> Result<(), SourceError> {
            self.entered.lock().unwrap().send(()).unwrap();
            self.gate.wait_or_cancel(&CancelToken::new());
            Ok(())
        }
    }

    type Act = Box<dyn FnOnce() + Send>;

    /// `FakeZones` whose `list` reads the zones and only then does what the test put in `acts`, one a call, before it
    /// answers what it read.
    #[derive(Default)]
    struct ActingZones {
        zones: FakeZones,
        acts: Mutex<VecDeque<Act>>,
        lists: AtomicUsize,
    }

    impl ActingZones {
        fn next_list(&self, act: impl FnOnce() + Send + 'static) {
            self.acts.lock().unwrap().push_back(Box::new(act));
        }

        /// The next `list` answers only once the returned gate opens, whatever is cancelled.
        fn hold_next_list(&self) -> Arc<Gate> {
            let gate = Arc::new(Gate::new());
            let held = Arc::clone(&gate);
            self.next_list(move || {
                held.wait_or_cancel(&CancelToken::new());
            });
            gate
        }

        fn lists(&self) -> usize {
            self.lists.load(Ordering::SeqCst)
        }
    }

    impl Zones for ActingZones {
        fn list(&self) -> Vec<ZoneInfo> {
            let listed = self.zones.list();
            self.lists.fetch_add(1, Ordering::SeqCst);
            let act = self.acts.lock().unwrap().pop_front();
            if let Some(act) = act {
                act();
            }
            listed
        }

        fn source(&self, zone: &ZoneKey) -> Option<Arc<dyn FolderSource>> {
            self.zones.source(zone)
        }

        fn files(&self, zone: &ZoneKey) -> Option<Arc<dyn ZoneFiles>> {
            self.zones.files(zone)
        }

        fn look_again(&self, zone: &ZoneKey) {
            self.zones.look_again(zone);
        }

        fn watch(&self, watcher: ZonesWatcher) {
            self.zones.watch(watcher);
        }
    }

    /// The startup disk alone, read through `source`.
    fn acting_zones(source: FakeFolderSource) -> Arc<ActingZones> {
        let zones = FakeZones::new().with(startup_disk(&root(), "Disk"), Arc::new(source));
        Arc::new(ActingZones { zones, ..ActingZones::default() })
    }

    /// An engine over a startup disk with `home/docs`, nothing left to do, its events from here on, and its zones.
    fn idle_over_zones(limit: Duration) -> (Engine, Receiver<Event>, Arc<ActingZones>) {
        let zones = acting_zones(FakeFolderSource::new(&root(), &[Node::Folder("home/docs")]).unwrap());
        let (engine, events) = engine_over_zones(Arc::clone(&zones) as _, limit);
        assert!(engine.wait_idle(GUARD));
        while events.try_recv().is_ok() {}
        (engine, events, zones)
    }

    fn named(name: &str) -> ZoneInfo {
        let root = Path::new("/Volumes").join(name);
        ZoneInfo { key: ZoneKey::new(root.to_string_lossy()), name: name.to_owned(), root, ..volume() }
    }

    /// Plugs a volume in, which calls the watcher on this thread.
    fn plug(zones: &ActingZones, name: &str) {
        let info = named(name);
        let source = FakeFolderSource::new(&info.root, &[Node::File("photo.jpg", 9)]).unwrap();
        zones.zones.add(info, Arc::new(source));
    }

    fn zone_names(engine: &Engine) -> Vec<String> {
        engine.snapshot().unwrap().zones.into_iter().map(|zone| zone.name).collect()
    }

    fn is_ready(event: &Event) -> bool {
        matches!(event, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready)
    }

    fn open_docs(engine: &Engine) {
        let left = engine.snapshot().unwrap().left;
        let docs = left.rows.entries.iter().find(|entry| entry.name == "docs").unwrap().id;
        engine.open_entry(PanelId::Left, docs).unwrap();
    }

    mod negative {
        use super::*;

        #[test]
        fn shutdown_ends_a_worker_that_waits() {
            let (engine, _events, _zones) = idle_over_zones(GUARD);
            // The worker's `Weak` is the only one: it goes with its thread.
            assert_eq!(Arc::weak_count(engine.inner()), 1);

            engine.shutdown();

            assert_eq!(Arc::weak_count(engine.inner()), 0);
        }

        #[test]
        fn a_wake_after_shutdown_does_nothing() {
            let (engine, events, zones) = idle_over_zones(GUARD);
            engine.shutdown();
            let lists = zones.lists();

            plug(&zones, "Stick");

            assert_eq!((engine.inner().workers.running(), zones.lists()), (0, lists));
            assert_eq!(zone_names(&engine), ["Disk"]);
            assert_eq!(events.try_iter().collect::<Vec<_>>(), []);
        }

        #[test]
        fn shutdown_gives_up_on_a_look_that_hangs() {
            let (engine, events, zones) = idle_over_zones(Duration::from_millis(10));
            let gate = zones.hold_next_list();
            plug(&zones, "Stick");
            assert!(gate.wait_until_reached());

            engine.shutdown();
            assert_eq!(engine.inner().workers.running(), 1);

            gate.open();
            assert!(engine.wait_idle(GUARD));
            assert_eq!(zone_names(&engine), ["Disk"], "the late look changes nothing");
            assert_eq!(events.try_iter().collect::<Vec<_>>(), []);
        }

        #[test]
        fn a_list_that_panics_does_not_end_the_worker() {
            let (engine, events, zones) = idle_over_zones(GUARD);
            zones.next_list(|| std::panic::resume_unwind(Box::new("an adapter that breaks")));
            plug(&zones, "One");
            assert!(engine.wait_idle(GUARD));
            assert_eq!(zone_names(&engine), ["Disk"]);

            plug(&zones, "Two");

            next_event(&events, |event| matches!(event, Event::ZonesChanged { zones } if zones.len() == 3));
        }

        #[test]
        fn a_watcher_called_under_the_state_lock_returns() {
            let (engine, events, zones) = idle_over_zones(GUARD);
            let state = engine.inner().state.lock_lenient();

            plug(&zones, "Stick");

            drop(state);
            next_event(&events, |event| matches!(event, Event::ZonesChanged { zones } if zones.len() == 2));
        }

        #[test]
        fn the_watcher_does_not_keep_the_engine_alive() {
            let (engine, _events, zones) = idle_over_zones(GUARD);
            let inner = Arc::downgrade(engine.inner());

            drop(engine);

            assert!(inner.upgrade().is_none());
            // The adapter outlives the engine and still has its watcher.
            let lists = zones.lists();
            plug(&zones, "Stick");
            assert_eq!(zones.lists(), lists);
        }

        #[test]
        fn a_look_at_the_zones_asks_for_no_space() {
            let (engine, events, zones) = idle_over_zones(GUARD);
            let looks = zones.zones.looks();

            let space = Space { free: ByteSize::new(3), total: ByteSize::new(8) };
            zones.zones.set_space(&ZoneKey::new(root().to_string_lossy()), Some(space));
            plug(&zones, "Stick");

            next_event(
                &events,
                |event| matches!(event, Event::ZonesChanged { zones } if zones[0].space == Some(space)),
            );
            assert!(engine.wait_idle(GUARD));
            assert_eq!(zones.zones.looks(), looks, "else a changed space would ask for the next one without an end");
        }

        #[test]
        fn a_listing_with_unchanged_zones_sends_no_zones_changed() {
            let (engine, events, zones) = idle_over_zones(GUARD);
            let lists = zones.lists();

            open_docs(&engine);

            assert!(engine.wait_idle(GUARD));
            assert_eq!(zones.lists(), lists + 1);
            // The barrier sends what the look may have queued without sending it.
            engine.activate_panel(PanelId::Right).unwrap();
            next_event(
                &events,
                |event| matches!(event, Event::PanelChanged { panel: PanelId::Left, view } if view.listing == ListingState::Ready),
            );
            let rest: Vec<_> = events.try_iter().filter(|event| !matches!(event, Event::MenuChanged { .. })).collect();
            assert_eq!(rest, [Event::ActivePanelChanged { panel: PanelId::Right }]);
        }

        #[test]
        fn a_listing_that_ends_after_its_volume_was_pulled_is_shown_and_then_goes_home() {
            let (engine, events, zones) = idle_over_zones(GUARD);
            let disk = engine.snapshot().unwrap().left.zone;
            let info = named("Stick");
            let (held, listing) = FakeFolderSource::new(&info.root, &[Node::File("photo.jpg", 9)]).unwrap().held();
            zones.zones.add(info.clone(), Arc::new(held));
            assert!(engine.wait_idle(GUARD));
            let stick = engine.snapshot().unwrap().zones.iter().find(|zone| zone.name == "Stick").unwrap().id;
            engine.open_zone(PanelId::Left, stick).unwrap();
            assert!(listing.wait_until_reached());

            let look = zones.hold_next_list();
            zones.zones.remove(&info.key);
            assert!(look.wait_until_reached());
            listing.open();
            let Event::PanelChanged { view, .. } = next_event(&events, is_ready) else {
                unreachable!("only panels are awaited")
            };
            assert_eq!(view.zone, stick);

            look.open();
            let Event::PanelChanged { panel, view } = next_event(&events, is_ready) else {
                unreachable!("only panels are awaited")
            };
            assert_eq!((panel, view.zone, view.status.key().as_str()), (PanelId::Left, disk, "core.panel.zone-gone"));
            assert_eq!(zone_names(&engine), ["Disk"]);
        }

        #[test]
        fn shutdown_gives_up_on_a_listing_that_does_not_stop() {
            let setup = engine_with_shutdown_limit(&[Node::Folder("home")], Duration::from_millis(10));
            both_ready(&setup);
            let (entered, began) = channel();
            let stubborn = Arc::new(Stubborn { entered: Mutex::new(entered), gate: Gate::new() });
            let zone = add_volume(&setup, Arc::clone(&stubborn) as Arc<dyn FolderSource>);
            setup.engine.open_zone(PanelId::Left, zone).unwrap();
            began.recv_timeout(GUARD).unwrap();

            setup.engine.shutdown();
            assert_eq!(setup.engine.inner.workers.running(), 1);

            stubborn.gate.open();
            assert!(setup.engine.inner.workers.wait(GUARD));
        }
    }

    mod positive {
        use super::*;

        /// Drains what was sent so far: the next `ActivePanelChanged` comes after it.
        fn settled(setup: &Setup) {
            setup.engine.activate_panel(PanelId::Left).unwrap();
            next_event(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));
        }

        #[test]
        fn a_read_between_a_change_and_its_sending_loses_no_menu_change() {
            let setup = engine_on(&[Node::Folder("home"), Node::File("home/a.txt", 1)], Vec::new());
            both_ready(&setup);
            setup.engine.hello(&[]).unwrap();
            settled(&setup);
            let rows = setup.engine.peek().unwrap().left.rows.entries;
            let file = rows.iter().find(|entry| entry.name == "a.txt").unwrap().id;
            let mut state = setup.engine.inner.state.lock_lenient();
            assert!(!availability(&state).cursor);
            state.panels.get_mut(PanelId::Left).move_cursor(&CursorMove::To { entry: file }).unwrap();
            state.queue_panel(PanelId::Left);
            drop(state);

            // An agent's reads come before the change is sent.
            assert_eq!(setup.engine.agent_session(), Ok(None));
            assert!(setup.engine.peek().unwrap().menu.menus.iter().any(|menu| !menu.items.is_empty()));
            setup.engine.inner.send_events();

            setup.engine.activate_panel(PanelId::Left).unwrap();
            let next = next_event(&setup.events, |event| {
                matches!(event, Event::MenuChanged { .. } | Event::ActivePanelChanged { .. })
            });
            assert!(matches!(next, Event::MenuChanged { .. }), "{next:?}");
        }

        #[test]
        fn activating_the_panel_again_tells_the_active_one_and_changes_nothing() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            both_ready(&setup);
            setup.engine.activate_panel(PanelId::Right).unwrap();
            next_event(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));

            setup.engine.activate_panel_again().unwrap();

            let next = next_event(&setup.events, |event| matches!(event, Event::ActivePanelChanged { .. }));
            assert_eq!(next, Event::ActivePanelChanged { panel: PanelId::Right });
            assert_eq!(setup.engine.peek().unwrap().active, PanelId::Right);
        }

        #[test]
        fn shutdown_cancels_a_running_action_and_reports_nothing() {
            let (module, _gate) = TestModule::held(descriptor("demo", &[("demo.peek", None)]));
            let setup = engine_on(&[Node::Folder("home")], vec![Box::new(module)]);
            both_ready(&setup);
            setup.engine.run_action(&ActionId::parse("demo.peek").unwrap(), PanelId::Left).unwrap();

            setup.engine.shutdown();
            assert_eq!(setup.engine.inner.workers.running(), 0);
            assert!(!setup.events.try_iter().any(|event| matches!(event, Event::ActionFailed { .. })));
            assert_eq!(setup.engine.run_action(&ActionId::parse("demo.peek").unwrap(), PanelId::Left), Ok(()));
            assert_eq!(setup.engine.inner.workers.running(), 0);
        }

        #[test]
        fn a_changed_space_is_sent_after_the_next_listing() {
            let setup = engine_on(&[Node::Folder("home/docs")], Vec::new());
            both_ready(&setup);
            let space = Space { free: ByteSize::new(3), total: ByteSize::new(8) };
            setup.zones.set_space(&ZoneKey::new(root().to_string_lossy()), Some(space));
            let left = setup.engine.snapshot().unwrap().left;
            let docs = left.rows.entries.iter().find(|entry| entry.name == "docs").unwrap().id;
            setup.engine.open_entry(PanelId::Left, docs).unwrap();

            next_event(
                &setup.events,
                |e| matches!(e, Event::PanelChanged { view, .. } if view.listing == ListingState::Ready),
            );
            let next = || setup.events.recv_timeout(GUARD).unwrap();
            let Event::ZonesChanged { zones } = next() else { unreachable!("the zones follow the ready panel") };
            assert_eq!(zones[0].space, Some(space));
            for panel in PANELS {
                let Event::PanelChanged { panel: changed, view } = next() else {
                    unreachable!("the panels follow the zones")
                };
                assert_eq!((changed, view.space), (panel, Some(space)));
            }
            // No second `ZonesChanged`: the next event is the barrier's.
            setup.engine.activate_panel(PanelId::Right).unwrap();
            assert_eq!(next(), Event::ActivePanelChanged { panel: PanelId::Right });
        }

        #[test]
        fn shutdown_joins_every_listing() {
            let setup = engine_on(&[Node::Folder("home")], Vec::new());
            both_ready(&setup);
            let (held, _gate) = FakeFolderSource::new(Path::new("/Volumes/Stick"), &[]).unwrap().held();
            let held = Arc::new(held);
            let zone = add_volume(&setup, Arc::clone(&held) as Arc<dyn FolderSource>);
            setup.engine.open_zone(PanelId::Left, zone).unwrap();

            setup.engine.shutdown();
            assert_eq!(setup.engine.inner.workers.running(), 0);
            assert_eq!(setup.engine.open_zone(PanelId::Right, zone), Ok(()));
            assert_eq!(setup.engine.inner.workers.running(), 0);
        }

        #[test]
        fn a_ready_panel_is_sent_while_the_zones_are_still_read() {
            let (engine, events, zones) = idle_over_zones(GUARD);
            let gate = zones.hold_next_list();

            open_docs(&engine);

            let Event::PanelChanged { panel, view } = next_event(&events, is_ready) else {
                unreachable!("only panels are awaited")
            };
            assert_eq!((panel, view.folder.segments), (PanelId::Left, vec!["home".to_owned(), "docs".to_owned()]));
            assert!(gate.wait_until_reached(), "and the zones are read after it");
            gate.open();
        }

        #[test]
        fn a_change_during_a_look_is_seen_by_the_next() {
            let (engine, _events, zones) = idle_over_zones(GUARD);
            let lists = zones.lists();
            let gate = zones.hold_next_list();
            plug(&zones, "One");
            assert!(gate.wait_until_reached());

            // The look under way has read the list already: it does not know the second.
            plug(&zones, "Two");
            gate.open();

            assert!(engine.wait_idle(GUARD));
            assert_eq!(zone_names(&engine), ["Disk", "One", "Two"]);
            assert_eq!(zones.lists(), lists + 2);
        }

        #[test]
        fn a_zone_that_came_before_the_watch_is_seen() {
            // No listing ends, so none asks for the look.
            let (held, _listings) = FakeFolderSource::new(&root(), &[Node::Folder("home")]).unwrap().held();
            let zones = acting_zones(held);
            let late = Arc::downgrade(&zones);
            // After the engine's first list was read and before it watches.
            zones.next_list(move || plug(&late.upgrade().unwrap(), "Stick"));
            let look = zones.hold_next_list();

            let (engine, events) = engine_over_zones(Arc::clone(&zones) as _, GUARD);

            assert!(look.wait_until_reached());
            look.open();
            next_event(&events, |event| matches!(event, Event::ZonesChanged { zones } if zones.len() == 2));
            assert_eq!(zone_names(&engine), ["Disk", "Stick"]);
        }
    }
}
