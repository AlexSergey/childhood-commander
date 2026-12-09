import type {
  AnswerKey,
  DeleteMode,
  EntryKind,
  LineKind,
  OutcomeDisplay,
  PanelId,
  Tone,
  Why,
  ZoneKind,
} from '../ipc/bindings.generated';

export type ActionModel = {
  readonly description: string;
  readonly id: string;
  /** The action's first key as written on a keyboard: `F2`, `⇧F6`; `null` when it has none. */
  readonly key: null | string;
  readonly name: string;
  readonly run: () => void;
};

/** An always-asked question's row: it has nothing to change. */
export type AlwaysControl = { readonly kind: 'always'; readonly text: string };

/** One answer of the shown question. */
export type AnswerModel = {
  readonly choose: () => void;
  /** The core's default: Enter chooses it; the kit marks it `data-default` and focuses it. */
  readonly default: boolean;
  readonly key: AnswerKey;
  readonly label: string;
  /** The resolved letter (`core.answer.<key>.key`); `null` for Cancel and a form's confirm. */
  readonly letter: null | string;
  readonly tone: Tone;
};

export type ChoiceControl = {
  readonly choose: (value: string) => void;
  readonly disabled: boolean;
  readonly kind: 'choice';
  readonly options: readonly { readonly label: string; readonly value: string }[];
  readonly value: string;
};

export type DividerModel = {
  /** Writes the place once, when the drag or the key is released. */
  readonly commit: (fraction: number) => void;
  /** Where the divider is, of the width of the panels. */
  readonly fraction: number;
  readonly label: string;
  /** The farthest the divider goes, of the width of the panels. */
  readonly max: number;
  readonly min: number;
  /** The places the divider takes across the width (per mille): the panels' columns are whole steps of it. */
  readonly steps: number;
};

export type EntryModel = {
  readonly atCursor: boolean;
  /** The part of a file's name after its last dot; `''` when none. */
  readonly extension: string;
  readonly hidden: boolean;
  readonly id: number;
  readonly kind: EntryKind;
  /** The last change as a short date and time; `''` when unknown. */
  readonly modified: string;
  readonly name: string;
  readonly selected: boolean;
  readonly size: string;
};

/** One field of the shown question, with what is typed or chosen so far. */
export type FieldModel = FieldCore &
  (
    | { readonly change: (value: string) => void; readonly kind: 'secret'; readonly value: string }
    | {
        readonly change: (value: string) => void;
        readonly kind: 'text';
        readonly placeholder: null | string;
        /** What is selected when the dialog opens: the core's `selection` as `[start, end]`; the UI computes none. */
        readonly selection: readonly [number, number];
        readonly value: string;
      }
    | {
        readonly choose: (value: string) => void;
        readonly kind: 'choice';
        readonly options: readonly { readonly label: string; readonly value: string }[];
        readonly selected: string;
      }
    | { readonly kind: 'check'; readonly on: boolean; readonly toggle: () => void }
  );

/** One of the two items of a conflict. */
export type ItemModel = {
  readonly kind: EntryKind;
  readonly modified: string;
  readonly name: string;
  readonly newer: boolean;
  readonly size: string;
};

export type ModuleViewModel = {
  readonly body: ViewBodyModel;
  readonly close: () => void;
  readonly id: number;
  readonly title: string;
};

export type OperationModel = {
  readonly cancel: () => void;
  /** The item being handled, its display name; null between items and while planning. */
  readonly current: null | string;
  /** `ui.operation.planning` while planning; else the bytes or the items done, with the time left when known. */
  readonly detail: string;
  readonly done: number;
  /** The core's title of the operation (`OperationStarted.title`), resolved. */
  readonly title: string;
  readonly total: null | number;
};

export type OutcomeModel = {
  readonly close: () => void;
  /** The core's choice: the strip, or a dialog when nothing was done and there is a reason. */
  readonly display: OutcomeDisplay;
  /** `core.operation.dry-run`, resolved, for a dry run's report; null otherwise. */
  readonly dryRun: null | string;
  /** The report's lines, resolved, in the core's order; `label` names the line's kind (`ui.outcome.kind.*`). */
  readonly lines: readonly { readonly kind: LineKind; readonly label: string; readonly text: string }[];
  /** The lines are shown without a click: a failure's or a refusal's reason is never hidden. */
  readonly linesOpen: boolean;
  /** The core's summary, resolved; a failure's or a refusal's reason is the first of `lines`. */
  readonly summary: string;
  readonly tone: OutcomeTone;
};

export type OutcomeTone = 'cancelled' | 'done' | 'failed' | 'refused' | 'warning';

export type PanelModel = {
  readonly activate: () => void;
  readonly active: boolean;
  /** The index of the cursor's row in the listing; `null` without a cursor. */
  readonly cursorIndex: null | number;
  /** No entry besides the parent row. */
  readonly empty: boolean;
  /** The listing could not be read and the panel has no earlier one to show. */
  readonly failed: boolean;
  /** The zone's space as `ui.panel.free-space`, when the zone knows it. */
  readonly freeSpace: null | string;
  readonly id: PanelId;
  readonly loading: boolean;
  readonly moveCursorTo: (entry: number) => void;
  readonly open: (entry: number) => void;
  readonly openParent: () => void;
  /** The zone's name and each folder below its root, or the home folder and each folder below it; each opens it. */
  readonly path: readonly PathSegmentModel[];
  /** The row at `index` of the listing; `null` outside the window the core sent. */
  readonly rowAt: (index: number) => EntryModel | null;
  /** Asks the core for `count` rows from `first`. */
  readonly showRows: (first: number, count: number) => void;
  readonly status: string;
  readonly toggleSelect: (entry: number) => void;
  /** How many rows the listing has. */
  readonly total: number;
};

export type PathSegmentModel = {
  readonly name: string;
  /** Lists this folder of the path in the panel. */
  readonly open: () => void;
};

/** What the question is about; the size is in the question's `message`, `more` is the core's text resolved. */
export type QuestionBodyModel =
  | { readonly existing: ItemModel; readonly incoming: ItemModel; readonly kind: 'conflict' }
  | { readonly item: string; readonly kind: 'error'; readonly reason: string }
  | { readonly item: string; readonly kind: 'protected'; readonly why: Why }
  | {
      readonly kind: 'delete';
      readonly mode: DeleteMode;
      readonly more: null | string;
      readonly names: readonly string[];
    }
  | { readonly kind: 'form' }
  | {
      readonly kind: 'transfer';
      readonly more: null | string;
      /** "and N more that cannot be written there", resolved; `null` when every refused item is listed. */
      readonly moreRefused: null | string;
      readonly names: readonly string[];
      /** The notes (the conflicts, the space), resolved, in the core's order. */
      readonly notes: readonly string[];
      readonly refused: readonly RefusedModel[];
    };

/** The question the core shows, its texts resolved and its answers bound. */
export type QuestionModel = {
  /** The answers drawn as buttons: Cancel is left out when the core shows it as no button (`close-only`). */
  readonly answers: readonly AnswerModel[];
  readonly body: QuestionBodyModel;
  /** Escape and the dialog's own cancel: the Cancel answer. */
  readonly cancel: () => void;
  readonly danger: null | string;
  readonly fields: readonly FieldModel[];
  /** The core's `forAll`, its label and letter resolved; `null` when the core offers none. */
  readonly forAll: null | {
    readonly label: string;
    readonly letter: string;
    readonly on: boolean;
    readonly toggle: () => void;
  };
  readonly id: number;
  readonly message: null | string;
  /** Answers each key the question takes; the kit attaches it to the dialog (`event.nativeEvent`). */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  /** An answer was sent and not yet settled: the answers and fields are disabled. */
  readonly pending: boolean;
  readonly title: string;
};

/** An item the destination refuses, with its reason resolved. */
export type RefusedModel = { readonly name: string; readonly reason: string };

export type SettingRowModel = {
  readonly control: AlwaysControl | ChoiceControl | ToggleControl;
  /** One unmarked part when no query is active. */
  readonly description: readonly TextPart[];
  readonly key: string;
  readonly label: readonly TextPart[];
  /** What is wrong with the stored value, in the core's words; `null` when nothing. */
  readonly problem: null | string;
};

export type SettingsNoticeModel = { readonly text: string; readonly title: string };

export type SettingsPageModel = {
  readonly description: string;
  readonly id: string;
  /** While a query is active: the matching rows only, or all of them when the section is listed by its title alone. */
  readonly rows: readonly SettingRowModel[];
  readonly title: readonly TextPart[];
};

export type SettingsScreenModel = {
  readonly close: () => void;
  readonly notice: null | SettingsNoticeModel;
  readonly page: null | SettingsPageModel;
  readonly search: SettingsSearchModel;
  /** Only the matching ones while a query is active. */
  readonly sections: readonly SettingsSectionModel[];
  readonly title: string;
};

export type SettingsSectionModel = {
  readonly current: boolean;
  readonly id: string;
  readonly kind: 'core' | 'module';
  /** While a query is active: its matching settings (0 when listed by its title alone); `null` otherwise. */
  readonly matches: null | number;
  /** Makes it current; the query stays. */
  readonly open: () => void;
  readonly title: string;
};

/** A run of a text; `mark` when the settings search found it. */
export type TextPart = { readonly mark: boolean; readonly text: string };

export type ToggleControl = {
  readonly disabled: boolean;
  readonly kind: 'toggle';
  readonly set: (value: boolean) => void;
  readonly value: boolean;
};

export type ViewBodyModel =
  | { readonly done: number; readonly kind: 'progress'; readonly label: string; readonly total: null | number }
  | { readonly items: readonly string[]; readonly kind: 'list' }
  | { readonly kind: 'text'; readonly text: string };

export type ZoneTabModel = {
  readonly current: boolean;
  readonly id: number;
  readonly kind: ZoneKind;
  readonly name: string;
  readonly open: () => void;
};

type FieldCore = {
  readonly hint: null | string;
  readonly id: string;
  readonly label: string;
  readonly problem: null | string;
};

type SettingsSearchModel = {
  /** The trimmed query is not blank. */
  readonly active: boolean;
  readonly change: (query: string) => void;
  /** "Esc clears the search." while active; `null` otherwise. */
  readonly hint: null | string;
  /** "Nothing matches “x”" when nothing matches; `null` otherwise. */
  readonly nothing: null | string;
  readonly query: string;
};
