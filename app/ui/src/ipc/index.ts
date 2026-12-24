import { Channel, invoke } from '@tauri-apps/api/core';

import type {
  AnswerKey,
  AppInfo,
  BreakdownRequest,
  CursorMove,
  Dictionary,
  EntryId,
  Event,
  FavouriteEdit,
  FavouriteId,
  FieldAnswer,
  FilterRequest,
  KeyEditorView,
  KeymapEdit,
  Locale,
  MaskMode,
  MenuItem,
  NativeMenu,
  NativeMenuBar,
  OperationId,
  PaletteEntry,
  PanelId,
  PickerRequest,
  PickTarget,
  Place,
  QuestionId,
  SelectRequest,
  SettingsView,
  SettingUpdate,
  SizeScope,
  Snapshot,
  SortKey,
  UserCommandId,
  UserCommandsEdit,
  UserCommandsView,
  ViewerId,
  ViewerRequest,
  ViewId,
  ZoneAct,
  ZoneId,
} from './bindings.generated';

import { type CommandKey, COMMANDS } from './commands';
import { asRefusal, CommandRefused } from './refusal';

// The only module that talks to the Rust core: every command is typed here, components never call `invoke`.

export { type CommandKey, COMMANDS } from './commands';
export { asRefusal, CommandRefused } from './refusal';

const call = async <T>(command: CommandKey, args?: Record<string, unknown>): Promise<T> => {
  try {
    return await invoke<T>(COMMANDS[command], args);
  } catch (rejection) {
    throw new CommandRefused(asRefusal(rejection));
  }
};

export const getAppInfo = (): Promise<AppInfo> => call('appInfo');

/** Starts the stream of the core's events; they arrive in the order the core sent them. */
export const subscribe = (onEvent: (event: Event) => void): Promise<void> => {
  const channel = new Channel<Event>(onEvent);

  return call('subscribe', { channel });
};

export const hello = (languages: readonly string[]): Promise<Snapshot> => call('hello', { languages });

export const getDictionary = (locale: Locale): Promise<Dictionary> => call('getDictionary', { locale });

export const getSettings = (): Promise<SettingsView> => call('getSettings');

export const getKeyEditor = (): Promise<KeyEditorView> => call('getKeyEditor');

export const editKeymap = (edit: KeymapEdit): Promise<void> => call('editKeymap', { edit });

/** The commands' page: the user commands and the placeholders with their labels. */
export const getUserCommands = (): Promise<UserCommandsView> => call('getUserCommands');

/** Saves, removes or moves a user command. */
export const editUserCommands = (edit: UserCommandsEdit): Promise<void> => call('editUserCommands', { edit });

/** Hands the worded menu bar to the shell, which builds it natively. */
export const setMenu = (menu: NativeMenuBar): Promise<void> => call('setMenu', { menu });

/**
 * Pops `menu`'s items up at the point (`x`, `y`) of the window, in logical pixels; a choice comes back as
 * `menu-activated`.
 */
export const popupMenu = (menu: NativeMenu, x: number, y: number): Promise<void> => call('popupMenu', { menu, x, y });

export const updateSetting = (update: SettingUpdate): Promise<void> => call('updateSetting', { update });

export const openZone = (panel: PanelId, zone: ZoneId): Promise<void> => call('openZone', { panel, zone });

/** Ejects, unmounts or mounts `zone`; the system's refusal comes as `zone-act-failed`. */
export const actOnZone = (zone: ZoneId, act: ZoneAct): Promise<void> => call('actOnZone', { act, zone });

export const openEntry = (panel: PanelId, entry: EntryId): Promise<void> => call('openEntry', { entry, panel });

export const openParent = (panel: PanelId): Promise<void> => call('openParent', { panel });

export const openAncestor = (panel: PanelId, depth: number): Promise<void> => call('openAncestor', { depth, panel });

/** Lists the folder `panel` showed before, by its history. */
export const goBack = (panel: PanelId): Promise<void> => call('goBack', { panel });

/** Lists again the folder Back left in `panel`. */
export const goForward = (panel: PanelId): Promise<void> => call('goForward', { panel });

/** Asks Go to folder for `panel`; the dialog is a question of the core's, answered through `answerQuestion`. */
export const goToFolder = (panel: PanelId): Promise<void> => call('goToFolder', { panel });

/** Asks the core for the folders that complete `text` in the Go to folder question `question`: `folder-completions`. */
export const completeFolder = (question: QuestionId, text: string): Promise<void> =>
  call('completeFolder', { question, text });

/** Opens, filters, picks from or closes the picker; the view comes by `picker-changed`. */
export const picker = (request: PickerRequest): Promise<void> => call('picker', { request });

/** Opens the favourite `favourite` from `panel`'s tab row, in that panel or the other; a both-panels one sets both. */
export const openFavourite = (panel: PanelId, favourite: FavouriteId, target: PickTarget): Promise<void> =>
  call('openFavourite', { favourite, panel, target });

/** Changes the favourites: an add or a rename asks the name; the tabs come by `favourites-changed`. */
export const editFavourites = (edit: FavouriteEdit): Promise<void> => call('editFavourites', { edit });

/** The menu of a favourite's tab in `panel`'s row. */
export const favouriteMenu = (panel: PanelId, favourite: FavouriteId): Promise<MenuItem[]> =>
  call('favouriteMenu', { favourite, panel });

/** Lists `place` in `panel`: the root of its zone, or a folder of the Mac's. */
export const openPlace = (panel: PanelId, place: Place): Promise<void> => call('openPlace', { panel, place });

/** Forgets both panels' back and forward and the recent folders. */
export const clearHistory = (): Promise<void> => call('clearHistory', {});

/** Lists in the other panel the folder under `panel`'s cursor (`..`: the parent). */
export const openInOther = (panel: PanelId): Promise<void> => call('openInOther', { panel });

/** Each panel lists the folder the other shows. */
export const swapPanels = (): Promise<void> => call('swapPanels', {});

/** The other panel lists `panel`'s folder. */
export const mirrorPanel = (panel: PanelId): Promise<void> => call('mirrorPanel', { panel });

export const moveCursor = (panel: PanelId, to: CursorMove): Promise<void> => call('moveCursor', { panel, to });

export const showRows = (panel: PanelId, first: number, count: number): Promise<void> =>
  call('showRows', { count, first, panel });

export const select = (panel: PanelId, request: SelectRequest): Promise<void> => call('select', { panel, request });

export const filter = (panel: PanelId, request: FilterRequest): Promise<void> => call('filter', { panel, request });

export const filterByMask = (panel: PanelId): Promise<void> => call('filterByMask', { panel });

/** Moves `panel`'s cursor to the first shown name that starts with `text`, else holds it; whether one did. */
export const quickSearch = (panel: PanelId, text: string): Promise<boolean> => call('quickSearch', { panel, text });

export const selectByMask = (panel: PanelId, mode: MaskMode): Promise<void> => call('selectByMask', { mode, panel });

export const sizeFolders = (panel: PanelId, which: SizeScope): Promise<void> => call('sizeFolders', { panel, which });

export const sortBy = (panel: PanelId, key: SortKey): Promise<void> => call('sortBy', { key, panel });

export const toggleFoldersFirst = (): Promise<void> => call('toggleFoldersFirst');

export const toggleHidden = (): Promise<void> => call('toggleHidden');

/** Links the panels, or unlinks them. */
export const toggleLinked = (): Promise<void> => call('toggleLinked', {});

export const cancelSizing = (panel: PanelId): Promise<void> => call('cancelSizing', { panel });

export const countEntries = (panel: PanelId): Promise<void> => call('countEntries', { panel });

/** Asks the compare form; the answer selects, in both panels, what the other one lacks or what differs. */
export const comparePanels = (): Promise<void> => call('comparePanels');

/** Reads the list file `entry` and selects in `panel` the entries it names. */
export const loadSelection = (panel: PanelId, entry: EntryId): Promise<void> => call('loadSelection', { entry, panel });

/** Asks the save form; the answer writes the selection of `panel` to a list file. */
export const saveSelection = (panel: PanelId): Promise<void> => call('saveSelection', { panel });

export const askQuit = (): Promise<void> => call('askQuit');

/** The menu of a zone's tab: what can be done to the place; nothing moves. */
export const zoneMenu = (zone: ZoneId): Promise<MenuItem[]> => call('zoneMenu', { zone });

/** The context menu of `entry` (`null`: the panel's background); the core moves the cursor to it first. */
export const contextMenu = (panel: PanelId, entry: EntryId | null): Promise<MenuItem[]> =>
  call('contextMenu', { entry, panel });

export const activatePanel = (panel: PanelId): Promise<void> => call('activatePanel', { panel });

export const runAction = (action: string, panel: PanelId): Promise<void> => call('runAction', { action, panel });

/** Runs a user command on what `panel` shows; returns once it has started. */
export const runUserCommand = (command: UserCommandId, panel: PanelId): Promise<void> =>
  call('runUserCommand', { command, panel });

/** Opens, enters, leaves or closes the breakdown; the view comes by `breakdown-changed`. */
export const breakdown = (request: BreakdownRequest): Promise<void> => call('breakdown', { request });

/** Opens, changes or closes the viewer; the view comes by `viewer-changed`. */
export const viewer = (request: ViewerRequest): Promise<void> => call('viewer', { request });

/** The whole text of the file `viewer` shows, when its body says it is `whole`; refused otherwise. */
export const readViewerText = (shown: ViewerId): Promise<string> => call('readViewerText', { viewer: shown });

/** Turns "Let an agent control this window" on or off for this launch. */
export const setAgentControl = (on: boolean): Promise<void> => call('setAgentControl', { on });

/** Ends the agent's session; letting an agent in stays on. */
export const disconnectAgent = (): Promise<void> => call('disconnectAgent');

/** Turns the debug journal on or off for this launch. */
export const setDebugJournal = (on: boolean): Promise<void> => call('setDebugJournal', { on });

/** The command palette's lines for `query`, best first (the core ranks and marks them). */
export const findCommands = (query: string): Promise<readonly PaletteEntry[]> => call('findCommands', { query });

export const closeView = (view: ViewId): Promise<void> => call('closeView', { view });

export const cancelOperation = (operation: OperationId): Promise<void> => call('cancelOperation', { operation });

export const answerQuestion = (
  id: QuestionId,
  answer: AnswerKey,
  forAll: boolean,
  values: readonly FieldAnswer[],
): Promise<void> => call('answerQuestion', { answer, forAll, id, values });
