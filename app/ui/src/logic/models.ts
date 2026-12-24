import type {
  AgentOutcome,
  AnswerKey,
  Block,
  ButtonSymbol,
  DeleteMode,
  Document,
  EntryId,
  EntryKind,
  FavouriteId,
  FavouriteKind,
  KeyContext,
  LineKind,
  OpenedBy,
  OutcomeDisplay,
  Output,
  PanelId,
  PickerItemId,
  PlaceState,
  SectionEditor,
  SortDirection,
  SortKey,
  TextPoint,
  Tone,
  TreeKind,
  UserCommandId,
  ViewerMode,
  VolumeKind,
  Why,
  ZoneKind,
  ZoneParts,
} from '../ipc/bindings.generated';
import type { HexPane, HexPoint } from './hex-selection';
import type { SlidingText } from './sliding-text';
import type { SelectedPart } from './text-selection';
import type { MenuPoint } from './use-native-menu';

export type ActionModel = {
  readonly description: string;
  readonly id: string;
  /** The action's first key as written on a keyboard: `F2`, `⇧F6`; `null` when it has none. */
  readonly key: null | string;
  readonly name: string;
  readonly run: () => void;
};

/** One command of the agent, worded. */
export type AgentLineModel = {
  /** Its details joined by " · "; empty when it has none. */
  readonly details: string;
  /** The outcome's kind, for its look; the words say it. */
  readonly kind: AgentOutcome['kind'];
  readonly number: number;
  /** `ui.agent.done`, `ui.agent.refused` with the reason resolved, `ui.agent.running` or `ui.agent.not-reached`. */
  readonly outcome: string;
  /** The tool's words (`core.agent.tool.*`, resolved). */
  readonly tool: string;
};

/** An agent's session as the window shows it; `null` while no agent is connected. */
export type AgentModel = {
  /** Ends the session (`disconnectAgent`); a refusal shows in the notice line. */
  readonly disconnect: () => void;
  /** The list, the newest last. */
  readonly log: {
    /** `ui.agent.dropped` with the core's `dropped`; null when none were dropped. */
    readonly dropped: null | string;
    /** Folded to its header; the UI's own, starts unfolded, gone with the session. */
    readonly folded: boolean;
    readonly lines: readonly AgentLineModel[];
    readonly toggle: () => void;
  };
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

/** `id`: the argument's place in the list, which is its identity while it is edited. */
export type ArgModel =
  | {
      readonly id: number;
      readonly kind: 'asked';
      readonly label: string;
      readonly prompt: DraftText;
      readonly remove: () => void;
    }
  | { readonly id: number; readonly kind: 'placeholder'; readonly label: string; readonly remove: () => void }
  | { readonly id: number; readonly kind: 'text'; readonly remove: () => void; readonly text: DraftText };

/** One argument a program receives, as the program question shows it. */
export type ArgumentModel = {
  /** The argument is the empty text: `text` is the dictionary's word for it, drawn apart from a real argument. */
  readonly empty: boolean;
  readonly text: string;
};

export type BreakdownLineModel = {
  readonly folder: boolean;
  readonly highlighted: boolean;
  readonly line: number;
  readonly name: string;
  /** Goes into the line's folder (a double click, as a panel row opens); `null` for a file's or a link's line. */
  readonly open: (() => void) | null;
  /** Highlights the line (a click). */
  readonly press: () => void;
  /** `ui.breakdown.share` with the share by `formatShare`; empty while the line is still counted. */
  readonly share: string;
  /** The share in per mille, for the bar. */
  readonly shareValue: number;
  /** `sizeText` of the line's size. */
  readonly size: string;
};

/**
 * The open breakdown. Its keys (↑ ↓ clamped, Home, End, Enter into a folder's line, Backspace back, Escape close) are
 * taken by `useBreakdown` on the window, wherever the focus is but a text field or a dialog: a kit binds no key.
 */
export type BreakdownModel = {
  /** Back a folder; `null` at the first one. */
  readonly back: (() => void) | null;
  readonly close: () => void;
  /** A new value with each view the core sends: a kit gives its list the focus back when it changes. */
  readonly focusKey: object;
  readonly lines: readonly BreakdownLineModel[];
  /** The core's word for a folder with no line (empty, or unreadable); `null` otherwise. */
  readonly note: null | string;
  readonly others: BreakdownOthersModel | null;
  /** The core's title, resolved. */
  readonly title: string;
  /** `ui.breakdown.counting` while counting, else `ui.breakdown.total` with the whole by `sizeText`. */
  readonly total: string;
};

export type BreakdownOthersModel = {
  readonly name: string;
  readonly share: string;
  readonly shareValue: number;
  readonly size: string;
};

export type ButtonBarModel = {
  readonly arrangeHint: string;
  readonly arrangeLabel: string;
  readonly arranging: boolean;
  readonly buttons: readonly ButtonModel[];
  readonly doneLabel: string;
  readonly label: string;
  /** `editUserCommands({ kind: 'move-button', id, to })`; a refusal goes to the frame's notice. */
  readonly move: (id: number, to: number) => void;
  readonly startArranging: () => void;
  readonly stopArranging: () => void;
};

/** One button in the commands' section; `problems` by field id (`runs`) from an `invalid-fields` refusal. */
export type ButtonDraftModel = {
  readonly down: () => void;
  readonly id: null | number;
  readonly label: string;
  readonly problems: Readonly<Record<string, string>>;
  /** Nothing for a new one. */
  readonly remove: () => void;
  /** The key of the chosen line of `runnable`: JSON of its `KeyCommand`. */
  readonly runnable: readonly { readonly key: string; readonly title: string }[];
  readonly runs: string;
  readonly save: () => void;
  readonly setLabel: (label: string) => void;
  readonly setRuns: (key: string) => void;
  readonly setSymbol: (symbol: ButtonSymbol | null) => void;
  readonly symbol: ButtonSymbol | null;
  readonly symbols: readonly { readonly label: string; readonly symbol: ButtonSymbol }[];
  readonly up: () => void;
};

export type ButtonModel = {
  readonly enabled: boolean;
  readonly id: number;
  /** The user's label, or the command's title when the label is empty. */
  readonly label: string;
  /** Runs the command through `runCommand`; does nothing when not enabled or while arranging. */
  readonly run: () => void;
  readonly symbol: ButtonSymbol | null;
  /** The command's title: the tooltip. */
  readonly title: string;
};

export type ChoiceControl = {
  readonly choose: (value: string) => void;
  readonly disabled: boolean;
  readonly kind: 'choice';
  readonly options: readonly { readonly label: string; readonly value: string }[];
  readonly value: string;
};

export type ChordModel = {
  /** The chord as macOS writes it: `F2`, `⇧⌘N`. */
  readonly label: string;
  /** Frees the chord. */
  readonly remove: () => void;
  /** What a screen reader says of the remove button: `ui.keys.remove` with the label. */
  readonly removeLabel: string;
  /** The core's warning on the chord (a reserved one), resolved; `null` when none. */
  readonly warning: null | string;
};

/** A block of code in a document. */
export type CodeBlock = Extract<Block, { readonly kind: 'code' }>;

/** A run of a row that the language of the text names: from, to in UTF-16 units of the row, and what it is. */
export type CodeRunModel = { readonly classes: string; readonly from: number; readonly to: number };

/** One column header of a panel. */
export type ColumnModel = {
  readonly id: SortKey;
  readonly label: string;
  /** Sends `sort_by`: the core decides the direction. */
  readonly sort: () => void;
  /** The way the panel is sorted by this column; `null` when it is not. */
  readonly sorted: null | SortDirection;
};

export type CommandDraftModel = {
  readonly addText: () => void;
  readonly args: readonly ArgModel[];
  /** The core's problem under the arguments (a blank prompt). */
  readonly argsProblem: null | string;
  readonly cancel: () => void;
  readonly folder: {
    readonly choice: FolderChoice;
    readonly choose: (choice: FolderChoice) => void;
    readonly path: DraftText;
  };
  readonly group: DraftText;
  readonly name: DraftText;
  readonly output: Output;
  /** Every placeholder of the core's page, each adding itself to the arguments. */
  readonly placeholders: readonly { readonly add: () => void; readonly label: string }[];
  readonly program: DraftText;
  readonly save: () => void;
  readonly setOutput: (output: Output) => void;
};

/** What the core answered to a completion of the field's current text. */
export type Completions = {
  /** The start the folders share, when it is longer than the text. */
  readonly common: null | string;
  readonly items: readonly string[];
  /** Asked for the current text and not answered yet. */
  readonly pending: boolean;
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

/** The colours of the code of a document, which come block by block once a block is in view. */
export type DocumentColours = {
  /** Asks for those of a block in view, until what is returned is called. */
  readonly ask: (block: CodeBlock) => () => void;
  /** The runs of a block in the units of its text, in their order; none while it is plain. */
  readonly runsOf: (block: CodeBlock) => readonly CodeRunModel[];
  readonly subscribe: (changed: () => void) => () => void;
};

/** A Markdown file as a finished document. The kit draws it, from its start on as far as it is scrolled. */
export type DocumentModel = {
  /** Whether all of it is selected. */
  readonly all: boolean;
  readonly colours: DocumentColours;
  /** The same one for as long as it is the same document. */
  readonly document: Document;
  /** Follows the link of that number; `null` where none is followed, and a link is text. */
  readonly follow: ((link: number) => void) | null;
  /**
   * Goes to the heading a link of the document names, its `here`; to the start for none. `null` where no link is
   * followed.
   */
  readonly goTo: ((anchor: string) => void) | null;
  /** Its name for VoiceOver: the file's. */
  readonly name: string;
  /** Its headings while they are shown, to go to one of them; `null` while they are not. */
  readonly outline: null | readonly OutlineItemModel[];
  /** Where it was scrolled to before another mode, or the file of a link, was shown. */
  readonly place: DocumentPlace;
  /** A press of the mouse in it: not all of it is selected any more. */
  readonly press: () => void;
  /** What came of a copy. */
  readonly said: null | string;
  /**
   * The block to go to, among the blocks at the top; another one each time it is asked for. `take` is true the first
   * time alone: who has it goes there, and nobody again.
   */
  readonly target: null | { readonly block: number; readonly take: () => boolean };
};

/** The place in a document: how much of it was drawn, in the kit's own steps, and the scroll, in px. */
export type DocumentPlace = {
  readonly keep: (place: { readonly drawn: number; readonly top: number }) => void;
  readonly now: () => { readonly drawn: number; readonly top: number };
};

/** A text the user edits, with the core's problem under it. */
export type DraftText = {
  readonly change: (value: string) => void;
  readonly problem: null | string;
  readonly value: string;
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

/** A favourite's tab: a folder, both panels' folders, or a group (its menu). */
export type FavouriteTabModel = {
  /** Its folder (both, for a both-panels one) is on a place listed and mounted; a group always is. */
  readonly available: boolean;
  /** The panel shows its folder. */
  readonly current: boolean;
  readonly id: FavouriteId;
  readonly kind: FavouriteKind;
  /** Pops its own menu up at the point. */
  readonly menu: (point: MenuPoint) => void;
  readonly name: string;
  /** Opens it in the panel; a group pops its folders up; a tab not available does nothing. */
  readonly open: (point: MenuPoint) => void;
};

/** The favourites of a panel's tab row: the tabs, `+` and a tab's drop. */
export type FavouriteTabsModel = {
  /** Adds the panel's folder, asking its name. */
  readonly add: () => void;
  /** `+`'s title. */
  readonly addLabel: string;
  /** Moves `favourite` to `index` among the favourites. */
  readonly move: (favourite: FavouriteId, index: number) => void;
  /** The list cannot be changed here: `add` and `move` do nothing. */
  readonly readOnly: boolean;
  readonly tabs: readonly FavouriteTabModel[];
};

/** One field of the shown question, with what is typed or chosen so far. */
export type FieldModel = FieldCore &
  (
    | {
        readonly change: (value: string) => void;
        /** Tab: the field's value becomes the start every folder in `completions` shares; null without one. */
        readonly complete: (() => void) | null;
        /** The folders for the text typed are still asked for: Tab waits for them. */
        readonly completing: boolean;
        /** The folders that complete the text, as the core wrote them whole, in its order. */
        readonly completions: readonly string[];
        readonly kind: 'text';
        readonly placeholder: null | string;
        /** What is selected when the dialog opens: the core's `selection` as `[start, end]`; the UI computes none. */
        readonly selection: readonly [number, number];
        /** The texts the user may pick instead of typing, in the core's order. */
        readonly suggestions: readonly string[];
        readonly value: string;
      }
    | { readonly change: (value: string) => void; readonly kind: 'secret'; readonly value: string }
    | {
        readonly choose: (value: string) => void;
        readonly kind: 'choice';
        readonly options: readonly { readonly label: string; readonly value: string }[];
        readonly selected: string;
      }
    | { readonly kind: 'check'; readonly on: boolean; readonly toggle: () => void }
  );

/** The filter bar over a panel's rows: the quick filter's field, the mask's chip and how many rows are not shown. */
export type FilterBarModel = {
  /** The bar's ×: clears the quick text and the mask (`clear-all`) and closes the bar. */
  readonly clear: () => void;
  /** `ui.filter.clear`. */
  readonly clearLabel: string;
  /** The mask chip's ×: `clear-mask`. */
  readonly clearMask: () => void;
  /** `ui.filter.field`. */
  readonly fieldLabel: string;
  /** `ui.filter.left-out` of the rows not shown; null when none is left out. */
  readonly leftOut: null | string;
  /** The mask's chip; null without one. */
  readonly mask: null | string;
  /** Every key typed in the field: the cursor's keys and Enter go to the panel, Escape closes. */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  readonly setText: (text: string) => void;
  readonly text: string;
};

/** The bar over a text: it searches in it, or goes to a place of it. Nothing is asked for before Enter or a button. */
export type FindBarModel = {
  readonly close: () => void;
  /** The name of the bar and of its field. */
  readonly label: string;
  /** Has `focus` called each time the field is asked for, at once if it is already, until what is returned is. */
  readonly onFocus: (focus: () => void) => () => void;
  /** Every key typed in the field. */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  /** What a search has beside its field; `null` where the field goes to a place. */
  readonly search: null | {
    readonly next: () => void;
    readonly previous: () => void;
    readonly switches: readonly FindSwitchModel[];
  };
  readonly setText: (text: string) => void;
  /**
   * What came of it: of a search, or why what is typed is no place. `isPassing` while a search goes on, which is not
   * said aloud.
   */
  readonly state: null | { readonly isPassing: boolean; readonly text: string };
  readonly text: string;
};

/** How the text is meant: one of the switches beside it. */
export type FindSwitchModel = {
  readonly id: 'bytes' | 'match-case' | 'regex' | 'whole-words';
  readonly label: string;
  readonly on: boolean;
  readonly toggle: () => void;
};

export type FolderChoice = 'active-folder' | 'fixed' | 'other-folder';

export type HexPointerModel = PointerModel<HexPoint>;

/** Sixteen bytes of a file, fewer at its end; the marks and what is selected count its bytes. */
export type HexRowModel = {
  readonly bytes: readonly number[];
  readonly marks: readonly TextMarkModel[];
  /** Of its first byte in the file. */
  readonly offset: number;
  readonly selected: null | Pick<SelectedModel, 'from' | 'to'>;
  /** One character a byte. */
  readonly text: string;
};

/** The rows of the bytes of a file and their place in it, which slide as those of a text do. */
export type HexRowsModel = Pick<SlidingText, 'bar' | 'onArea' | 'onDrawn' | 'onResized' | 'onScrolled'> & {
  /** How many hex digits each offset is written with. */
  readonly digits: number;
  /** Its name for VoiceOver: the file's. */
  readonly label: string;
  /** Where the selection was made: a copy is of what that pane shows. The other one shows it weaker. */
  readonly pane: HexPane;
  readonly pointer: HexPointerModel;
  readonly rows: readonly HexRowModel[];
  /** What came of the last copy; told without a move of the focus. */
  readonly said: null | string;
};

/** One of the two items of a conflict. */
export type ItemModel = {
  readonly kind: EntryKind;
  readonly modified: string;
  readonly name: string;
  readonly newer: boolean;
  readonly size: string;
};

export type KeyEditorModel = {
  /** The dropped bindings, in the core's words. */
  readonly dropped: readonly string[];
  /** The function-key notice, in the core's words; `null` when none. */
  readonly notice: null | string;
  readonly query: string;
  /** Brings the preset's keys back. */
  readonly reset: () => void;
  readonly rows: readonly KeyRowModel[];
  readonly search: (query: string) => void;
  readonly stopRecording: () => void;
};

export type KeyRowModel = {
  readonly changed: boolean;
  readonly chords: readonly ChordModel[];
  /** Where the row's keys count. */
  readonly context: KeyContext;
  readonly description: readonly TextPart[];
  /** A stable id of the row: its command as JSON. */
  readonly id: string;
  /** The core's `key-taken` (or any refusal) under the row, in its words; `null` when none. */
  readonly problem: null | string;
  /** Starts listening for the chord to add. */
  readonly record: () => void;
  readonly recording: boolean;
  readonly title: readonly TextPart[];
};

export type ModuleViewModel = {
  readonly body: ViewBodyModel;
  readonly close: () => void;
  readonly id: number;
  readonly title: string;
};

/** A whole number from `min` to `max`. */
export type NumberControl = {
  readonly disabled: boolean;
  readonly kind: 'number';
  readonly max: number;
  readonly min: number;
  /** Asks for the number; done once the core has answered. */
  readonly set: (value: number) => Promise<void>;
  readonly value: number;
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

/** A heading in the outline: `go` shows it. */
export type OutlineItemModel = { readonly go: () => void; readonly level: number; readonly text: string };

/** An HTML file as its page: its address on the view channel and the name of the file. */
export type PageModel = {
  readonly address: string;
  /** Whether it is the quick view's: the page never takes the keys. */
  readonly quick: boolean;
  readonly title: string;
};

export type PaletteLineModel = {
  /** Runs the line when enabled (as Enter on it). */
  readonly choose: () => void;
  /** The chord as written on a keyboard (`keyLabel`), `null` without one. */
  readonly chord: null | string;
  readonly enabled: boolean;
  readonly highlighted: boolean;
  /** A stable key: the JSON of the line's command. */
  readonly key: string;
  /** The menu and submenu titles, outermost first. */
  readonly place: readonly string[];
  /** The title cut into parts, the matched ones marked. */
  readonly title: readonly TextPart[];
};

export type PaletteModel = {
  readonly close: () => void;
  /** `ui.palette.none` when the query matched nothing; `null` otherwise. */
  readonly empty: null | string;
  readonly lines: readonly PaletteLineModel[];
  /** ↑ ↓ (wrapping), Home, End, Enter, Escape; any other key types. */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  /** `ui.palette.placeholder`, also the dialog's label. */
  readonly placeholder: string;
  readonly query: string;
  readonly setQuery: (query: string) => void;
};

export type PanelModel = {
  readonly activate: () => void;
  readonly active: boolean;
  /** The breakdown open over this panel; `null` when none is. */
  readonly breakdown: BreakdownModel | null;
  /** The column headers in the order shown: name, extension, size, modified. */
  readonly columns: readonly ColumnModel[];
  /** Asks the core for the context menu of `entry` (`null`: the background) and pops it up at `point`. */
  readonly contextMenu: (entry: EntryId | null, point: MenuPoint) => void;
  /** The index of the cursor's row in the listing; `null` without a cursor. */
  readonly cursorIndex: null | number;
  /** No entry besides the parent row. */
  readonly empty: boolean;
  /** The listing could not be read and the panel has no earlier one to show. */
  readonly failed: boolean;
  /** The zone's space as `ui.panel.free-space`, when the zone knows it. */
  readonly freeSpace: null | string;
  readonly id: PanelId;
  /** The panels are linked: an open in one opens the same in the other. A kit says so in words. */
  readonly linked: boolean;
  readonly loading: boolean;
  /** A click on the row of `entry`; every click is told, a double click's two as well. */
  readonly moveCursorTo: (entry: number) => void;
  /** A double click that ended on the row of `entry`: opens it unless the first was seen on another. */
  readonly open: (entry: number) => void;
  readonly openParent: () => void;
  /** The zone's name and each folder below its root, or the home folder and each folder below it; each opens it. */
  readonly path: readonly PathSegmentModel[];
  /** The picker open over this panel; `null` when none is. */
  readonly picker: null | PickerModel;
  /** The row at `index` of the listing; `null` outside the window the core sent. */
  readonly rowAt: (index: number) => EntryModel | null;
  /** Asks the core for `count` rows from `first`. */
  readonly showRows: (first: number, count: number) => void;
  /** The rows may be out of date: the place does not answer. A kit says so in words, not by a colour alone. */
  readonly stale: boolean;
  readonly status: string;
  readonly toggleSelect: (entry: number) => void;
  /** How many rows the listing has. */
  readonly total: number;
};

export type PathSegmentModel = {
  readonly name: string;
  /** Lists this folder of the path in the panel; the last one only lists a stale panel again, else it does nothing. */
  readonly open: () => void;
};

/** The edits of the favourites picker while its list may be written; their keys are `usePicker`'s. */
export type PickerEditsModel = {
  /** A row dropped on another: into it when it is a group, else nothing. */
  readonly drop: (dragged: PickerItemId, on: PickerItemId) => void;
  /** `ui.picker.favourites-hint`: the edit keys, one line under the rows. */
  readonly hint: string;
  /** A right-click on a row: its favourite's menu popped up at the point. */
  readonly menu: (item: PickerItemId, point: MenuPoint) => void;
};

/** The picker open over a panel; its keys are taken by `usePicker` on the window: a kit binds no key. */
export type PickerModel = {
  readonly close: () => void;
  /** The favourites' edits while their list may be written; `null` otherwise. */
  readonly edits: null | PickerEditsModel;
  /** `ui.picker.empty` when no item is shown; `null` otherwise. */
  readonly empty: null | string;
  /** Picks the item for this panel (a click). */
  readonly pick: (id: PickerItemId) => void;
  /** `ui.picker.filter`, the field's placeholder and label. */
  readonly placeholder: string;
  readonly rows: readonly PickerRowModel[];
  /** The core's title, resolved. */
  readonly title: string;
  readonly typed: string;
};

/** One row of the open picker. */
export type PickerRowModel = {
  readonly current: boolean;
  /** Where it leads; `null` for a zone. */
  readonly detail: null | string;
  readonly highlighted: boolean;
  readonly id: PickerItemId;
  readonly label: string;
  /** The letter that picks it, drawn in a key cap. */
  readonly letter: null | string;
  readonly state: PlaceState;
  /** `ui.picker.state.missing` / `.zone-absent`; `null` for `here`. */
  readonly stateText: null | string;
};

/** A picture as the kit draws it: the kit draws, the logic moves it through the two elements it is given. */
export type PictureModel = {
  readonly address: string;
  /** Whether it could not be drawn. */
  readonly failed: boolean;
  /** Its words for VoiceOver: "Picture: a.png". */
  readonly label: string;
  /** Takes the element the picture lies in; returns what lets go of it. */
  readonly onArea: (element: HTMLElement | null) => (() => void) | undefined;
  readonly onFailed: () => void;
  readonly onImage: (element: HTMLImageElement | null) => void;
  readonly onLoaded: (image: HTMLImageElement) => void;
  /** Whether it has been waited for a moment and is not drawn yet. */
  readonly reading: boolean;
};

/** What the pointer does to the selection: the kit tells the place it is at, and draws nothing of its own. */
export type PointerModel<Point> = {
  /** The end of the selection is taken to `to`. */
  readonly onDrag: (to: Point) => void;
  /** The first button is pressed at `at` for the `clicks`-th time in a row; `extend`: with ⇧, which moves the end. */
  readonly onPress: (at: Point, clicks: number, extend: boolean) => void;
};

/** What the question is about; the size is in the question's `message`, `more` is the core's text resolved. */
export type QuestionBodyModel =
  | {
      /** Each argument as one line: a line break inside it is shown as ↵, an empty one by the dictionary's words. */
      readonly args: readonly ArgumentModel[];
      readonly folder: string;
      readonly kind: 'program';
      readonly name: string;
      /** The core's note, resolved. */
      readonly note: string;
      readonly program: string;
    }
  | { readonly by: OpenedBy; readonly kind: 'address' }
  | { readonly existing: ItemModel; readonly incoming: ItemModel; readonly kind: 'conflict' }
  | { readonly item: string; readonly kind: 'error'; readonly reason: string }
  | { readonly item: string; readonly kind: 'protected'; readonly why: Why }
  | {
      readonly kind: 'delete';
      readonly mode: DeleteMode;
      readonly more: null | string;
      readonly names: readonly string[];
      /** The notes, resolved, in the core's order. */
      readonly notes: readonly string[];
    }
  | { readonly kind: 'form' }
  | {
      readonly kind: 'notes';
      /** What to know before the fields are answered, resolved, in the core's order. */
      readonly notes: readonly string[];
    }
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
  /**
   * Only a press that is meant for this question answers it, but for Cancel: the kit gives its answers the handlers of
   * `useAnswerPress`.
   */
  readonly guarded: boolean;
  readonly id: number;
  readonly message: null | string;
  /** Answers each key the question takes; the kit attaches it to the dialog (`event.nativeEvent`). */
  readonly onKeyDown: (event: KeyboardEvent) => void;
  /** An answer was sent and not yet settled: the answers and fields are disabled. */
  readonly pending: boolean;
  readonly title: string;
};

/** The quick search's text over a panel's foot, and whether a shown name holds it. */
export type QuickSearchModel = {
  readonly found: boolean;
  /** `ui.quick-search.label`. */
  readonly label: string;
  /** `ui.quick-search.not-found` while no name holds the text; null while one does. */
  readonly notFound: null | string;
  readonly text: string;
};

/** An item the destination refuses, with its reason resolved. */
export type RefusedModel = { readonly name: string; readonly reason: string };

/** The part of a row that is selected, in UTF-16 units; it may be empty in a row whose end alone is. */
export type SelectedModel = SelectedPart;

export type SettingRowModel = {
  readonly control: AlwaysControl | ChoiceControl | NumberControl | ToggleControl;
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
  /** The editor the section shows after its rows; `null` for a section without one. */
  readonly editor: null | SectionEditor;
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

/** A column of a table: its name sorts by it. */
export type TableColumnModel = {
  readonly name: string;
  readonly numeric: boolean;
  readonly sort: 'ascending' | 'descending' | null;
  readonly sortBy: () => void;
  /** How wide it is wished, in characters. */
  readonly width: number;
};

/** The chosen cell; `column` is `null` for the whole row, chosen by its number. */
export type TableCursor = { readonly at: number; readonly column: null | number };

/** The rows of a table, of which the kit draws those in view. */
export type TableModel = {
  /** Whether all of it is selected. */
  readonly all: boolean;
  readonly columns: readonly TableColumnModel[];
  /** `null` for a table without a row. */
  readonly cursor: null | TableCursor;
  readonly label: string;
  /** How many times the cursor was moved: it is brought into sight each time, also where it was. */
  readonly moves: number;
  readonly point: (at: number, column: null | number) => void;
  /** The row at a place of the order shown; `null` while it is not held. */
  readonly rowAt: (at: number) => null | TableRowModel;
  /** What came of a copy. */
  readonly said: null | string;
  /** Says which rows are seen, `count` from `first`. */
  readonly showRows: (first: number, count: number) => void;
  /** The row at the top as the table is drawn anew. */
  readonly top: number;
  readonly total: number;
};

/** `number` is its number in the file, from 1. */
export type TableRowModel = {
  readonly cells: readonly string[];
  readonly marked: boolean;
  readonly number: number;
};

/** The line under a text: how it is read. */
export type TextFootModel = {
  readonly encoding: {
    /** `null` in the quick view, which has no list to choose from: the one chosen is only said. */
    readonly choose: ((value: string) => void) | null;
    readonly label: string;
    /** Has the list focused each time its key is pressed, until what is returned is called. */
    readonly onFocus: (focus: () => void) => () => void;
    /** To detect it first, then each one the text may be read in. */
    readonly options: readonly { readonly label: string; readonly value: string }[];
    readonly value: string;
  };
  /** How its lines end; `null` until it is known. */
  readonly endings: null | string;
  /** What came of the last copy; told without a move of the focus. */
  readonly said: null | string;
};

/** A run of a row that the search found, in UTF-16 units; `current` for the place it is at. */
export type TextMarkModel = { readonly current: boolean; readonly from: number; readonly to: number };

/** A run of a text; `mark` when the settings search found it. */
export type TextPart = { readonly mark: boolean; readonly text: string };

export type TextPointerModel = PointerModel<TextPoint>;

/** A row of a text as it is drawn; `line` is the number of the line it starts, once it is known. */
export type TextRowModel = {
  readonly code: readonly CodeRunModel[];
  readonly line: null | number;
  readonly marks: readonly TextMarkModel[];
  readonly offset: number;
  readonly selected: null | SelectedModel;
  readonly text: string;
};

/** The rows of a text and their place in the file: the kit draws, measures and scrolls them, the logic decides where. */
export type TextRowsModel = Pick<SlidingText, 'bar' | 'onArea' | 'onDrawn' | 'onResized' | 'onScrolled'> & {
  /** How many digits the column of the numbers has room for. */
  readonly digits: number;
  readonly foot: TextFootModel;
  /** Its name for VoiceOver: the file's. */
  readonly label: string;
  readonly pointer: TextPointerModel;
  readonly rows: readonly TextRowModel[];
  /** Whether a line wider than the view goes on below; else the rows scroll sideways. */
  readonly wrapped: boolean;
};

export type ToggleControl = {
  readonly disabled: boolean;
  readonly kind: 'toggle';
  readonly set: (value: boolean) => void;
  readonly value: boolean;
};

/** The rows of a tree, those that are not folded away, of which the kit draws those in view. */
export type TreeModel = {
  /** Whether all of it is selected. */
  readonly all: boolean;
  /** The place of the chosen row. */
  readonly cursor: number;
  readonly label: string;
  /** How many times the cursor was moved: it is brought into sight each time, also where it was. */
  readonly moves: number;
  readonly point: (at: number) => void;
  /** The row at a place among those shown; `null` while it is not held. */
  readonly rowAt: (at: number) => null | TreeRowModel;
  /** What came of a copy. */
  readonly said: null | string;
  /** Says which rows are seen, `count` from `first`. */
  readonly showRows: (first: number, count: number) => void;
  /** The row at the top as the tree is drawn anew. */
  readonly top: number;
  readonly total: number;
};

export type TreeRowModel = {
  /** Its place among the children of the node it is in, from 1, and how many there are. */
  readonly at: number;
  readonly children: number;
  /** How many nodes it is inside of. */
  readonly depth: number;
  /** What stands between the name and the value: an attribute's `=`, an element's space, else a colon. */
  readonly joint: string;
  readonly kind: TreeKind;
  readonly marked: boolean;
  /** An element's in its angle brackets; `null` for a node that has none, as the root of JSON and a text of XML. */
  readonly name: null | string;
  /** Its number in the file: the same whatever is folded. */
  readonly node: number;
  readonly of: number;
  readonly open: boolean;
  /** Opens it or folds it; `null` for a node without children. */
  readonly toggle: (() => void) | null;
  /**
   * As it is drawn: a text in its quotes, a comment between its marks, how many children a folded branch has; empty for
   * an open one.
   */
  readonly value: string;
};

export type UserCommandRowModel = {
  readonly edit: () => void;
  readonly group: null | string;
  readonly id: UserCommandId;
  /** `null` for the last one. */
  readonly moveDown: (() => void) | null;
  /** `null` for the first one. */
  readonly moveUp: (() => void) | null;
  readonly name: string;
  readonly program: string;
  readonly remove: () => void;
};

export type UserCommandsModel = {
  /** The stored buttons in order, then the new one being made. */
  readonly buttons: readonly ButtonDraftModel[];
  readonly commands: readonly UserCommandRowModel[];
  /** Opens an empty draft (`id: null`, the active folder, hidden output). */
  readonly create: () => void;
  /** The command being edited; `null` when none. */
  readonly draft: CommandDraftModel | null;
  /** Adds an empty button draft running the first line of `runnable`. */
  readonly newButton: () => void;
  /** A refusal not under a field (a read-only settings file, a command gone), in the core's words. */
  readonly problem: null | string;
};

export type ViewBodyModel =
  | { readonly done: number; readonly kind: 'progress'; readonly label: string; readonly total: null | number }
  | { readonly items: readonly string[]; readonly kind: 'list' }
  | { readonly kind: 'text'; readonly text: string };

export type ViewerBodyModel =
  | { readonly document: DocumentModel; readonly kind: 'markdown' }
  | { readonly kind: 'failed'; readonly reason: string }
  | { readonly kind: 'hex'; readonly rows: HexRowsModel }
  | { readonly kind: 'html'; readonly page: PageModel }
  | { readonly kind: 'image'; readonly picture: PictureModel }
  | {
      readonly kind: 'info';
      readonly preview: null | string;
      /** Opens the Quick Look panel of macOS on what is shown; `null` where it opens none. */
      readonly quickLook: (() => void) | null;
    }
  | { readonly kind: 'opening' }
  | { readonly kind: 'table'; readonly table: TableModel }
  | { readonly kind: 'text'; readonly rows: TextRowsModel }
  | { readonly kind: 'tree'; readonly tree: TreeModel };

/** One line of the info, worded. */
export type ViewerFactModel = { readonly label: string; readonly value: string };

/** The open viewer as the kit draws it. */
export type ViewerModel = {
  /** Shows the file whose link led to this one; `null` when none did. */
  readonly back: (() => void) | null;
  readonly body: ViewerBodyModel;
  readonly close: () => void;
  readonly facts: readonly ViewerFactModel[];
  /** The bar over a text while something is searched for in it. */
  readonly find: FindBarModel | null;
  readonly name: string;
  readonly notes: readonly string[];
  /** The place among the pictures of the folder, "2 of 7", and the word for a selected one; `null` for no picture. */
  readonly place: null | { readonly at: string; readonly marked: null | string };
  /** Whether it is the quick view, over one panel: looked at and used by the mouse, never by the keys. */
  readonly quick: boolean;
  /** What came of the last act, said aloud, where the body has no line of its own for it. */
  readonly said: null | string;
  /** There while the pictures are shown one after the other. */
  readonly slideshow: null | { readonly stop: () => void };
  readonly tabs: readonly ViewerTabModel[];
  /** The number of the file shown: what is kept for one file is dropped when it changes. */
  readonly viewer: number;
};

/** A mode the file has, as a tab. */
export type ViewerTabModel = {
  readonly label: string;
  readonly mode: ViewerMode;
  readonly select: () => void;
  readonly selected: boolean;
};

/** What a volume is, for its tab. */
export type VolumeModel = {
  readonly kind: VolumeKind;
  /** Whether it is mounted: one that is not is drawn muted, without the exclamation mark. */
  readonly mounted: boolean;
  readonly readOnly: boolean;
  /** Its kind in words. */
  readonly what: string;
};

export type ZoneTabModel = {
  readonly current: boolean;
  /** Ejects the place; `null` when it cannot be. `label` names it: "Eject CARD". */
  readonly eject: null | { readonly label: string; readonly run: () => void };
  readonly id: number;
  readonly kind: ZoneKind;
  /** Pops the place's own menu up at the point. */
  readonly menu: (point: MenuPoint) => void;
  readonly name: string;
  /** Why the place cannot be used now, in the core's words; `null` when it can. */
  readonly notice: null | string;
  readonly open: () => void;
  /** The halves of `name`, when the place is one storage of a device. */
  readonly parts: null | ZoneParts;
  /** What the volume is; `null` for the startup disk, a phone, a server. */
  readonly volume: null | VolumeModel;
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
