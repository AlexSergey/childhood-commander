import type {
  AppInfo,
  Dictionary,
  ModuleView,
  OperationId,
  OperationKind,
  OperationOutcome,
  OperationProgress,
  OutcomeDisplay,
  QuestionId,
  QuestionView,
  Refusal,
  SettingsView,
  Snapshot,
  Text,
  ViewId,
} from '../ipc/bindings.generated';

/** What the core answered to `complete_folder` for `text`: the folders, and the start they share. */
type Completions = {
  readonly common: null | string;
  readonly items: readonly string[];
  readonly question: QuestionId;
  readonly text: string;
};

/** The most lines a session keeps, as the core's `AGENT_LINES` keeps them. */
export const AGENT_LINES = 500;

// The client's view of the core: everything here came from the core; the UI adds nothing of its own.
export type CoreState = {
  /** The window's title. */
  readonly appInfo: AppInfo | null;
  /** The folders that complete the text of the shown Go to folder question, as the core last answered. */
  readonly completions: Completions | null;
  readonly dictionary: Dictionary | null;
  /** How the last operation ended, until the next one starts. */
  readonly lastOutcome: null | OperationEnd;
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

/** The running operation; `progress` is `null` until its first progress. */
export type RunningOperation = {
  readonly id: OperationId;
  readonly kind: OperationKind;
  readonly progress: null | OperationProgress;
  readonly title: Text;
};

/** An operation's end, with the core's sentence for it. */
type OperationEnd = {
  readonly display: OutcomeDisplay;
  readonly id: OperationId;
  readonly outcome: OperationOutcome;
  readonly summary: Text;
};

export const initialState: CoreState = {
  appInfo: null,
  completions: null,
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
