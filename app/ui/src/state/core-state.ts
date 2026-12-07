import type {
  AppInfo,
  Dictionary,
  ModuleView,
  OperationId,
  OperationOutcome,
  OperationProgress,
  QuestionView,
  Refusal,
  SettingsView,
  Snapshot,
  Text,
  ViewId,
} from '../ipc/bindings.generated';

// The client's view of the core: everything here came from the core; the UI adds nothing of its own.
export type CoreState = {
  /** The window's title. */
  readonly appInfo: AppInfo | null;
  readonly dictionary: Dictionary | null;
  readonly lastOutcome: null | OperationOutcome;
  /**
   * What the UI must tell the user: a refused command's text or a failed action's reason (`action-failed`); cleared
   * by the next successful command unless it was set while that command ran. The screen draws it.
   */
  readonly notice: null | Text;
  readonly operation: null | RunningOperation;
  /** The question the core shows now; plan 03 draws it. */
  readonly question: null | QuestionView;
  /** The last refused command, until the next command succeeds. */
  readonly refusal: null | Refusal;
  /** The settings as the core reports them; `null` until loaded. */
  readonly settings: null | SettingsView;
  /** Panels, zones, keymap, actions, locale and theme. */
  readonly snapshot: null | Snapshot;
  /** The module views, in the order shown. */
  readonly views: readonly OpenView[];
};

export type OpenView = { readonly content: ModuleView; readonly id: ViewId; readonly module: string };

export type RunningOperation = { readonly id: OperationId; readonly progress: OperationProgress };

export const initialState: CoreState = {
  appInfo: null,
  dictionary: null,
  lastOutcome: null,
  notice: null,
  operation: null,
  question: null,
  refusal: null,
  settings: null,
  snapshot: null,
  views: [],
};
