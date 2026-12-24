import type { ComponentType, ReactNode } from 'react';

import type {
  ActionModel,
  AgentLineModel,
  BreakdownModel,
  ButtonBarModel,
  DividerModel,
  DocumentModel,
  EntryModel,
  FavouriteTabModel,
  FilterBarModel,
  FindBarModel,
  HexRowsModel,
  KeyEditorModel,
  ModuleViewModel,
  OutcomeModel,
  PageModel,
  PaletteModel,
  PanelModel,
  PickerModel,
  PictureModel,
  QuestionModel,
  QuickSearchModel,
  SettingsScreenModel,
  TableModel,
  TextRowsModel,
  TreeModel,
  UserCommandsModel,
  ViewerFactModel,
  ViewerModel,
  ZoneTabModel,
} from '../logic/models';
import type { MenuPoint } from '../logic/use-native-menu';
import type { ThemeName } from './theme-name';

export type ActionBarProps = { readonly actions: readonly ActionModel[] };

/** The list of what the agent did, under the panels: the header (a button that folds it) and the lines. */
export type AgentLogProps = {
  readonly dropped: null | string;
  readonly folded: boolean;
  readonly lines: readonly AgentLineModel[];
  readonly onToggle: () => void;
};

/** The mark while an agent is connected: its words and icon, and Disconnect. Drawn by `Frame` in the title bar. */
export type AgentMarkProps = { readonly onDisconnect: () => void };

/** The breakdown, drawn by a kit's `Panel` in place of its rows; its list takes the focus when it is drawn. */
export type BreakdownProps = { readonly model: BreakdownModel };

export type ButtonBarProps = { readonly model: ButtonBarModel };

export type CommandsEditorProps = { readonly model: UserCommandsModel };

export type DialogProps = {
  /** `aria-busy` while an answer is in flight. */
  readonly busy?: boolean;
  readonly children: ReactNode;
  /** The ids of the message, the notes and the danger (`aria-describedby`). */
  readonly describedBy?: string;
  /** Escape (not prevented by `onKeyDown`), the `cancel` event and the close button. */
  readonly onClose: () => void;
  /** Called on every key inside the dialog before the dialog's own Escape; a handled key calls `preventDefault`. */
  readonly onKeyDown?: (event: KeyboardEvent) => void;
  /** `alertdialog` when the question states a danger; `dialog` by default. */
  readonly role?: 'alertdialog' | 'dialog';
  readonly title: string;
};

export type EntryRowProps = {
  readonly entry: EntryModel;
  /** A right-click on the row, at the pointer (the page's coordinates). */
  readonly onMenu: (point: MenuPoint) => void;
  readonly onOpen: () => void;
  readonly onPoint: () => void;
  readonly panelActive: boolean;
  /** The row's place in the listing, from 1. */
  readonly position: number;
  /** How many rows the listing has. */
  readonly setSize: number;
};

/**
 * The filter bar over a panel's rows: the quick filter's field (named by `fieldLabel`, carrying `data-filter-field`,
 * through which the logic gives it the focus), the mask's chip with its × and the bar's × (both named by `clearLabel`),
 * and how many rows are not shown.
 */
export type FilterBarProps = { readonly model: FilterBarModel };

/**
 * The bar over a text that searches in it, or goes to a place of it (`search` is `null`: the field alone and the button
 * that closes). Its field has `data-find-field`, by which the keys typed in it are told from the viewer's, takes at most
 * 1 024 characters, and is focused with its text selected when the model asks. `state` is a polite live region that is
 * there before its words are, but silent while they pass; for a place it is under the field.
 */
export type FindBarProps = { readonly model: FindBarModel };

/** The kit lays out the screen; every slot is drawn. */
export type FrameProps = {
  readonly actionBar: ReactNode;
  /** The agent's mark; `null` while no agent is connected. */
  readonly agent: AgentSlots | null;
  /** The development build's banner, drawn by every kit under the window's strip; null in a release build. */
  readonly banner: null | string;
  /** The button bar, drawn above the panels; `null` while it is hidden. */
  readonly buttonBar: ReactNode;
  /** The divider between the panels; `null` until the settings are loaded, then the panels split in half. */
  readonly divider: DividerModel | null;
  readonly left: ReactNode;
  /** The core's text of a refused command or a failed action, drawn by every kit. */
  readonly notice: null | string;
  /** The progress while an operation runs, else the last outcome, else null. */
  readonly operation: ReactNode;
  /** The shown question, an outcome's dialog or the command palette, drawn over everything; `null` when none. */
  readonly question: ReactNode;
  readonly right: ReactNode;
  /** The settings screen while it is open, drawn in place of the panels and the action bar; `null` while closed. */
  readonly settings: ReactNode;
  /** The gear at the right end of the window's strip: shown pressed while the settings are open. */
  readonly settingsButton: { readonly label: string; readonly press: () => void; readonly pressed: boolean };
  /** The app's name and version. */
  readonly title: string;
  /** The viewer while it is open, drawn in place of the panels and the action bar; `null` while closed. */
  readonly viewer: ReactNode;
  readonly views: ReactNode;
};

/**
 * The rows of the bytes of a file in a document of its own, as those of a text that is not wrapped: each its offset,
 * which is not read out, the bytes as pairs of hex digits in two groups of eight, and a character for each. A short
 * last row leaves the columns where they are. What the search found is marked in both panes, the current place apart;
 * so is what is selected, weaker in the pane it was not made in. The kit tells the model the byte under the pointer and
 * the ends between two bytes nearest to it. What came of a copy is a polite live region.
 */
export type HexRowsProps = { readonly model: HexRowsModel };

/**
 * An HTML file as its page: one frame at the page's `address`, a new one for each, inside a document named by the file
 * (`role="document"`), which has the focus. The frame's `sandbox` is `PAGE_SANDBOX`, with no word added, and it sends no
 * referrer. The keys stay the viewer's, by `usePageFocus`. The ground under it is white, as a page expects.
 */
export type HtmlPageProps = { readonly model: PageModel };

export type KeyEditorProps = { readonly model: KeyEditorModel };

/**
 * A Markdown file as a finished document (`role="document"`, named by the file): typed blocks, never markup, so what is
 * written in the file is drawn as text. Its headings begin a level lower, as the viewer has a heading of its own. A kit
 * may draw it step by step as it is scrolled; a `target` further down draws up to it first, and what was drawn stays. It
 * begins at its `place`, and keeps it as it scrolls. The colours of a code block are asked for while it is in view. A
 * picture without an address, or one that fails, is its words in a frame. A link is words in the role of one and has
 * no address anywhere, not in an `href` nor in a title: `goTo` its `here`, else `follow` its number, by `useLinkPress`.
 * While the outline is there it has the focus.
 */
export type MarkdownPageProps = { readonly model: DocumentModel };

/** A module view draws its own dialog: the screen mounts `ModuleView` alone, never inside `Dialog`. */
export type ModuleViewProps = { readonly view: ModuleViewModel };

/**
 * How the last operation ended, until it is closed or the next one starts: `Outcome` draws it in the frame's operation
 * slot, `OutcomeDialog` in a modal dialog with one OK button (Enter and Escape close it) when the core says so.
 */
export type OutcomeProps = { readonly outcome: OutcomeModel };

export type PaletteProps = { readonly model: PaletteModel };

/**
 * The panel's root element carries `data-panel` (the panel's id, `left` or `right`): the logic finds where a menu pops
 * up through it, never through a kit's class name. The last part of a stale panel's path is a button too: it lists the
 * folder again (`ui.panel.list-again`). Each zone tab carries `data-zone` (the zone's id): the keymap's context menu key
 * on a tab pops up that tab's menu, found through it.
 */
export type PanelProps = {
  /**
   * What is drawn over the whole panel; the panel stays mounted and laid out below, `inert` and hidden. `null`: none.
   */
  readonly cover: ReactNode;
  /** The filter bar, drawn above the rows; `null`: no bar. */
  readonly filterBar: ReactNode;
  readonly panel: PanelModel;
  /** The quick search's text, drawn over the panel's foot; `null`: none typed (only the active panel has one). */
  readonly quickSearch: ReactNode;
  readonly zoneTabs: ReactNode;
};

/** The picker, drawn by a kit's `Panel` in place of its rows; its keys are the model's: a kit binds none. */
export type PickerProps = { readonly model: PickerModel };

export type PictureProps = { readonly model: PictureModel };

export type ProgressProps = {
  /** The item being handled; null when none. */
  readonly current: null | string;
  /** The amount done and the time left, or the planning; null when the bar says it all. */
  readonly detail: null | string;
  readonly done: number;
  readonly label: string;
  readonly onCancel: (() => void) | null;
  readonly total: null | number;
};

/** The message of the body `address` is drawn whole, never cut, from left to right (`dir="ltr"`), and as text. */
export type QuestionProps = { readonly question: QuestionModel };

/** The quick search's text over a panel's foot, in a polite live region named by `label`; a text not found is said. */
export type QuickSearchProps = { readonly model: QuickSearchModel };

export type SettingsScreenProps = {
  /** Drawn on the page after its rows: the section's editor; `null` for a section without one. */
  readonly editor: ReactNode;
  readonly model: SettingsScreenModel;
};

/**
 * `stale`: `ui.panel.not-current` is written before the text, in an element of its own, a polite live region that is
 * there before the words are.
 */
export type StatusBarProps = { readonly stale: boolean; readonly text: string };

/**
 * A table: a grid with the names of the columns, each a button that sorts, and the rows in the order the model gives.
 * The first column is the number of a row in the file and chooses the whole row. A kit may draw only what is in view:
 * it says which rows are seen (`showRows`), and draws a row that is not held yet as an empty one. It begins at the row
 * `top` and brings the cursor into sight each time `moves` changes. Its keys are the model's; a cell is a text on one
 * line. What came of a copy is a polite live region.
 */
export type TableProps = { readonly model: TableModel };

/**
 * The rows of a text in a document of its own that takes the focus and scrolls, each with the number of its line beside
 * it, which is not read out, the bar of the place in the whole file, and under them how the text is read. Rows that are
 * not wrapped scroll to the side: a bar shows it while they are wider than the view, and their place there stays when
 * other rows of the file come. What the search found is marked, the current place apart. Its keys are the model's: a
 * kit binds none but Escape in the list of the encodings, which gives the focus back to the rows.
 *
 * What is selected is drawn as the model says, over any number of rows, and the web view's own selection is stopped and
 * not seen. The kit tells the model where the pointer is in the text (`pointer`): a press, a drag, which goes on outside
 * the window until the button is let go, and past an edge scrolls the rows. What came of a copy is a polite live region.
 */
export type TextRowsProps = { readonly model: TextRowsModel };

/**
 * Every component a theme provides. A kit is complete in itself: its `Panel` draws rows with its own `EntryRow`,
 * its `ModuleView` draws a `progress` body with its own `Progress`, its `Question` is drawn inside its own `Dialog`.
 */
export type ThemeKit = {
  readonly ActionBar: ComponentType<ActionBarProps>;
  readonly AgentLog: ComponentType<AgentLogProps>;
  readonly AgentMark: ComponentType<AgentMarkProps>;
  readonly Breakdown: ComponentType<BreakdownProps>;
  readonly ButtonBar: ComponentType<ButtonBarProps>;
  readonly CommandsEditor: ComponentType<CommandsEditorProps>;
  readonly Dialog: ComponentType<DialogProps>;
  readonly EntryRow: ComponentType<EntryRowProps>;
  readonly FilterBar: ComponentType<FilterBarProps>;
  readonly FindBar: ComponentType<FindBarProps>;
  readonly Frame: ComponentType<FrameProps>;
  readonly HexRows: ComponentType<HexRowsProps>;
  readonly HtmlPage: ComponentType<HtmlPageProps>;
  readonly KeyEditor: ComponentType<KeyEditorProps>;
  readonly MarkdownPage: ComponentType<MarkdownPageProps>;
  readonly ModuleView: ComponentType<ModuleViewProps>;
  readonly name: ThemeName;
  readonly Outcome: ComponentType<OutcomeProps>;
  readonly OutcomeDialog: ComponentType<OutcomeProps>;
  readonly Palette: ComponentType<PaletteProps>;
  readonly Panel: ComponentType<PanelProps>;
  readonly Picker: ComponentType<PickerProps>;
  readonly Picture: ComponentType<PictureProps>;
  readonly Progress: ComponentType<ProgressProps>;
  readonly Question: ComponentType<QuestionProps>;
  readonly QuickSearch: ComponentType<QuickSearchProps>;
  readonly SettingsScreen: ComponentType<SettingsScreenProps>;
  readonly StatusBar: ComponentType<StatusBarProps>;
  readonly Table: ComponentType<TableProps>;
  readonly TextRows: ComponentType<TextRowsProps>;
  readonly Tree: ComponentType<TreeProps>;
  readonly Viewer: ComponentType<ViewerProps>;
  readonly ViewerInfo: ComponentType<ViewerInfoProps>;
  readonly ZoneTabs: ComponentType<ZoneTabsProps>;
};

/**
 * A tree of the values of a file: each row under the one it is in, moved in by its depth, with its name and its value,
 * and what opens or folds it, named by `ui.viewer.expand` and `ui.viewer.collapse`. A kit may draw only what is in view,
 * as for a table. It begins at the row `top` and brings the cursor into sight each time `moves` changes. Its keys are
 * the model's: the tree has the focus and names the row with the cursor. What came of a copy is a polite live region.
 */
export type TreeProps = { readonly model: TreeModel };

/**
 * The facts of a file, as terms and their values; nothing when there are none. Then the picture at `preview`, the
 * system's thumbnail of the file, which comes after the facts and moves none of them. Its text is empty: the facts name
 * the file. Between them the button `ui.viewer.quick-look`, unless `quickLook` is `null`; a held key presses it once.
 */
export type ViewerInfoProps = {
  readonly facts: readonly ViewerFactModel[];
  readonly preview: null | string;
  readonly quickLook: (() => void) | null;
};

/**
 * The viewer of one file: the way back to the file whose link led here, its name, its place among the pictures of its
 * folder, what stops a slideshow, the tabs of its modes, its notes, what the mode shows and, in a polite live region,
 * what came of the last act (`said`). Its body has the focus when
 * it is drawn, and Tab keeps the focus inside it.
 *
 * A `quick` model is the quick view, drawn over a panel: a region that carries `data-quick-view`, by which the logic
 * keeps the keys out of it, named by `ui.viewer.quick` (`ui.viewer.quick-empty` without a file). It draws the tabs of
 * the modes, the notes and the body alone, nothing in it takes the focus and a press in it is prevented.
 */
export type ViewerProps = { readonly model: ViewerModel };

/** The places, the favourites, then `+`; a favourite dropped at `index` among the favourites is `onMove`. */
export type ZoneTabsProps = {
  readonly addLabel: string;
  readonly favourites: readonly FavouriteTabModel[];
  /** The favourites cannot be changed: `+` and the drags are off. */
  readonly favouritesReadOnly: boolean;
  readonly freeSpace: null | string;
  readonly onAdd: () => void;
  readonly onMove: (favourite: number, index: number) => void;
  readonly tabs: readonly ZoneTabModel[];
};

/** What the frame draws while an agent is connected. */
type AgentSlots = { readonly log: ReactNode; readonly mark: ReactNode };
