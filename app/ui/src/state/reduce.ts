import type {
  AgentLine,
  AppInfo,
  Dictionary,
  Event,
  QuestionId,
  Refusal,
  SettingsView,
  SettingValue,
  Snapshot,
  Text,
} from '../ipc/bindings.generated';

import { AGENT_LINES, type CoreState, type OpenView } from './core-state';

export type Action =
  | Event
  | { readonly before: null | Text; readonly type: 'command-done' }
  | { readonly dictionary: Dictionary; readonly type: 'dictionary-loaded' }
  | { readonly info: AppInfo; readonly type: 'app-info-loaded' }
  | { readonly refusal: Refusal; readonly type: 'command-refused' }
  | { readonly settings: SettingsView; readonly type: 'settings-loaded' }
  // `before` is the notice when the command was sent: a notice set while it ran (an event that came before the reply)
  // is newer than the command and stays.
  | { readonly snapshot: Snapshot; readonly type: 'snapshot-loaded' };

const withSnapshot = (state: CoreState, change: (snapshot: Snapshot) => Snapshot): CoreState =>
  state.snapshot === null ? state : { ...state, snapshot: change(state.snapshot) };

const showView = (views: readonly OpenView[], view: OpenView): readonly OpenView[] =>
  views.some((open) => open.id === view.id)
    ? views.map((open) => (open.id === view.id ? view : open))
    : [...views, view];

// The agent's lines with `line` at the end; past `AGENT_LINES` the oldest goes and is counted, as the core keeps them.
const withAgentLine = (snapshot: Snapshot, line: AgentLine): Snapshot => {
  const { agent } = snapshot;

  if (agent === null) {
    return snapshot;
  }

  const lines = [...agent.lines, line];
  const over = Math.max(0, lines.length - AGENT_LINES);

  return { ...snapshot, agent: { ...agent, dropped: agent.dropped + over, lines: lines.slice(over) } };
};

// A setting the core changed takes its new value and loses its problem; settings not loaded yet, or a key the core
// did not list, change nothing.
const withSetting = (state: CoreState, key: string, value: SettingValue): CoreState => {
  const { settings } = state;

  if (settings === null) {
    return state;
  }

  if (!settings.settings.some((setting) => setting.key === key)) {
    return state;
  }

  return {
    ...state,
    settings: {
      ...settings,
      settings: settings.settings.map((setting) =>
        setting.key === key ? { ...setting, problem: null, value } : setting,
      ),
    },
  };
};

/** The completions of a question, once the snapshot is in. */
const withCompletions = (state: CoreState, action: Extract<Action, { type: 'folder-completions' }>): CoreState =>
  state.snapshot === null
    ? state
    : {
        ...state,
        completions: { common: action.common, items: action.items, question: action.question, text: action.text },
      };

/** The shown question closed with its completions; any other question changes nothing. */
const withoutQuestion = (state: CoreState, question: QuestionId): CoreState =>
  state.question?.id === question
    ? { ...state, completions: state.completions?.question === question ? null : state.completions, question: null }
    : state;

/** The next state after an action; pure. An event before the snapshot is ignored: the snapshot that follows holds it. */
export const reduce = (state: CoreState, action: Action): CoreState => {
  switch (action.type) {
    case 'action-failed':
      return { ...state, notice: action.reason };
    case 'active-panel-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, active: action.panel }));
    case 'agent-command':
      return withSnapshot(state, (snapshot) => withAgentLine(snapshot, action.line));
    case 'agent-connected':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, agent: action.agent }));
    case 'agent-disconnected':
      return withSnapshot(state, (snapshot) =>
        snapshot.agent?.session === action.session ? { ...snapshot, agent: null } : snapshot,
      );
    case 'app-info-loaded':
      return { ...state, appInfo: action.info };
    case 'breakdown-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, breakdown: action.breakdown }));
    case 'buttons-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, buttons: action.buttons }));
    case 'command-done':
      return { ...state, notice: state.notice === action.before ? null : state.notice, refusal: null };
    case 'command-refused':
      // A refused field is said under the field in its dialog; the notice line does not say it again.
      return {
        ...state,
        notice: action.refusal.code === 'invalid-fields' ? state.notice : action.refusal.text,
        refusal: action.refusal,
      };
    case 'dictionary-loaded':
      return { ...state, dictionary: action.dictionary };
    case 'favourites-changed': {
      const changed = withSnapshot(state, (snapshot) => ({ ...snapshot, favourites: action.favourites }));

      return action.removed === null ? changed : { ...changed, notice: action.removed };
    }
    case 'folder-completions':
      return withCompletions(state, action);
    case 'function-keys-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, functionKeys: action.functionKeys }));
    case 'keymap-changed':
      return withSnapshot(state, (snapshot) => ({
        ...snapshot,
        actions: action.actions,
        keymap: action.keymap,
        menu: action.menu,
        viewerKeymap: action.viewerKeymap,
      }));
    case 'linked-changed': {
      const linked = withSnapshot(state, (snapshot) => ({ ...snapshot, linked: action.linked }));

      return action.reason === null ? linked : { ...linked, notice: action.reason };
    }
    case 'locale-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, locale: action.locale }));
    case 'menu-activated':
      // A signal for the keymap (`CoreStore.listen`), not state.
      return state;
    case 'menu-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, menu: action.menu }));
    case 'module-shows':
      return {
        ...state,
        views: showView(state.views, { content: action.content, id: action.view, module: action.module }),
      };
    case 'open-failed':
      return { ...state, notice: action.reason };
    case 'operation-finished':
      // A refused request has no start: the running operation, if any, is another one and stays.
      return {
        ...state,
        lastOutcome: {
          display: action.display,
          id: action.operation,
          outcome: action.outcome,
          summary: action.summary,
        },
        operation: state.operation?.id === action.operation ? null : state.operation,
      };
    case 'operation-progress':
      // A progress with no start of its id is ignored: a UI that connects mid-run takes the operation from the snapshot.
      return state.operation?.id === action.operation
        ? { ...state, operation: { ...state.operation, progress: action.progress } }
        : state;
    case 'operation-started':
      return {
        ...state,
        lastOutcome: null,
        operation: { id: action.operation, kind: action.kind, progress: null, title: action.title },
      };
    case 'panel-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, [action.panel]: action.view }));
    case 'picker-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, picker: action.picker }));
    case 'program-failed':
      return { ...state, notice: action.reason };
    case 'question-asked':
      return state.snapshot === null ? state : { ...state, question: action.question };
    case 'question-closed':
      return withoutQuestion(state, action.question);
    case 'quick-view-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, quickView: action.quickView }));
    case 'quit-confirmed':
      // The shell ends the app on it; nothing to show.
      return state;
    case 'setting-changed':
      return withSetting(state, action.key, action.value);
    case 'settings-loaded':
      return { ...state, settings: action.settings };
    case 'snapshot-loaded':
      return {
        ...state,
        operation: action.snapshot.operation,
        question: action.snapshot.question,
        snapshot: action.snapshot,
      };
    case 'theme-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, theme: action.theme }));
    case 'view-closed':
      return state.views.some((view) => view.id === action.view)
        ? { ...state, views: state.views.filter((view) => view.id !== action.view) }
        : state;
    case 'viewer-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, viewer: action.viewer }));
    case 'zone-act-failed':
      return { ...state, notice: action.reason };
    case 'zones-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, zones: action.zones }));
  }
};
