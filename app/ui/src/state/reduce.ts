import type { AppInfo, Dictionary, Event, Refusal, Snapshot, Text } from '../ipc/bindings.generated';

import { type CoreState, type OpenView } from './core-state';

export type Action =
  | Event
  | { readonly before: null | Text; readonly type: 'command-done' }
  | { readonly dictionary: Dictionary; readonly type: 'dictionary-loaded' }
  | { readonly info: AppInfo; readonly type: 'app-info-loaded' }
  | { readonly refusal: Refusal; readonly type: 'command-refused' }
  // `before` is the notice when the command was sent: a notice set while it ran (an event that came before the reply)
  // is newer than the command and stays.
  | { readonly snapshot: Snapshot; readonly type: 'snapshot-loaded' };

const withSnapshot = (state: CoreState, change: (snapshot: Snapshot) => Snapshot): CoreState =>
  state.snapshot === null ? state : { ...state, snapshot: change(state.snapshot) };

const showView = (views: readonly OpenView[], view: OpenView): readonly OpenView[] =>
  views.some((open) => open.id === view.id)
    ? views.map((open) => (open.id === view.id ? view : open))
    : [...views, view];

/** The next state after an action; pure. An event before the snapshot is ignored: the snapshot that follows holds it. */
export const reduce = (state: CoreState, action: Action): CoreState => {
  switch (action.type) {
    case 'action-failed':
      return { ...state, notice: action.reason };
    case 'active-panel-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, active: action.panel }));
    case 'app-info-loaded':
      return { ...state, appInfo: action.info };
    case 'command-done':
      return { ...state, notice: state.notice === action.before ? null : state.notice, refusal: null };
    case 'command-refused':
      return { ...state, notice: action.refusal.text, refusal: action.refusal };
    case 'dictionary-loaded':
      return { ...state, dictionary: action.dictionary };
    case 'locale-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, locale: action.locale }));
    case 'module-shows':
      return {
        ...state,
        views: showView(state.views, { content: action.content, id: action.view, module: action.module }),
      };
    case 'operation-finished':
      return { ...state, lastOutcome: action.outcome, operation: null };
    case 'operation-progress':
      return { ...state, operation: { id: action.operation, progress: action.progress } };
    case 'panel-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, [action.panel]: action.view }));
    case 'setting-changed':
      // Settings are read with `getSettings`; the state holds none.
      return state;
    case 'snapshot-loaded':
      return { ...state, snapshot: action.snapshot };
    case 'theme-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, theme: action.theme }));
    case 'view-closed':
      return state.views.some((view) => view.id === action.view)
        ? { ...state, views: state.views.filter((view) => view.id !== action.view) }
        : state;
    case 'zones-changed':
      return withSnapshot(state, (snapshot) => ({ ...snapshot, zones: action.zones }));
  }
};
