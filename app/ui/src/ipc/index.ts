import { Channel, invoke } from '@tauri-apps/api/core';

import type {
  AnswerKey,
  AppInfo,
  CursorMove,
  Dictionary,
  EntryId,
  Event,
  FieldAnswer,
  Locale,
  MaskMode,
  OperationId,
  PanelId,
  QuestionId,
  SettingsView,
  SettingUpdate,
  Snapshot,
  ViewId,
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

export const updateSetting = (update: SettingUpdate): Promise<void> => call('updateSetting', { update });

export const openZone = (panel: PanelId, zone: ZoneId): Promise<void> => call('openZone', { panel, zone });

export const openEntry = (panel: PanelId, entry: EntryId): Promise<void> => call('openEntry', { entry, panel });

export const openParent = (panel: PanelId): Promise<void> => call('openParent', { panel });

export const openAncestor = (panel: PanelId, depth: number): Promise<void> => call('openAncestor', { depth, panel });

export const moveCursor = (panel: PanelId, to: CursorMove): Promise<void> => call('moveCursor', { panel, to });

export const showRows = (panel: PanelId, first: number, count: number): Promise<void> =>
  call('showRows', { count, first, panel });

export const toggleSelect = (panel: PanelId, entry: EntryId): Promise<void> => call('toggleSelect', { entry, panel });

export const selectByMask = (panel: PanelId, mode: MaskMode): Promise<void> => call('selectByMask', { mode, panel });

export const activatePanel = (panel: PanelId): Promise<void> => call('activatePanel', { panel });

export const runAction = (action: string, panel: PanelId): Promise<void> => call('runAction', { action, panel });

export const closeView = (view: ViewId): Promise<void> => call('closeView', { view });

export const cancelOperation = (operation: OperationId): Promise<void> => call('cancelOperation', { operation });

export const answerQuestion = (
  id: QuestionId,
  answer: AnswerKey,
  forAll: boolean,
  values: readonly FieldAnswer[],
): Promise<void> => call('answerQuestion', { answer, forAll, id, values });
