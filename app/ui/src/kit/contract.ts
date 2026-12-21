import type { ComponentType, ReactNode } from 'react';

import type {
  ActionModel,
  AgentLineModel,
  BreakdownModel,
  ButtonBarModel,
  DividerModel,
  EntryModel,
  FavouriteTabModel,
  FilterBarModel,
  KeyEditorModel,
  ModuleViewModel,
  OutcomeModel,
  PaletteModel,
  PanelModel,
  PickerModel,
  QuestionModel,
  QuickSearchModel,
  SettingsScreenModel,
  UserCommandsModel,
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
  readonly views: ReactNode;
};

export type KeyEditorProps = { readonly model: KeyEditorModel };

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
  /** The filter bar, drawn above the rows; `null`: no bar. */
  readonly filterBar: ReactNode;
  readonly panel: PanelModel;
  /** The quick search's text, drawn over the panel's foot; `null`: none typed (only the active panel has one). */
  readonly quickSearch: ReactNode;
  readonly zoneTabs: ReactNode;
};

/** The picker, drawn by a kit's `Panel` in place of its rows; its keys are the model's: a kit binds none. */
export type PickerProps = { readonly model: PickerModel };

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
  readonly Frame: ComponentType<FrameProps>;
  readonly KeyEditor: ComponentType<KeyEditorProps>;
  readonly ModuleView: ComponentType<ModuleViewProps>;
  readonly name: ThemeName;
  readonly Outcome: ComponentType<OutcomeProps>;
  readonly OutcomeDialog: ComponentType<OutcomeProps>;
  readonly Palette: ComponentType<PaletteProps>;
  readonly Panel: ComponentType<PanelProps>;
  readonly Picker: ComponentType<PickerProps>;
  readonly Progress: ComponentType<ProgressProps>;
  readonly Question: ComponentType<QuestionProps>;
  readonly QuickSearch: ComponentType<QuickSearchProps>;
  readonly SettingsScreen: ComponentType<SettingsScreenProps>;
  readonly StatusBar: ComponentType<StatusBarProps>;
  readonly ZoneTabs: ComponentType<ZoneTabsProps>;
};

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
