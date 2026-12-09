import type { ComponentType, ReactNode } from 'react';

import type {
  ActionModel,
  DividerModel,
  EntryModel,
  ModuleViewModel,
  OutcomeModel,
  PanelModel,
  QuestionModel,
  SettingsScreenModel,
  ZoneTabModel,
} from '../logic/models';
import type { ThemeName } from './theme-name';

export type ActionBarProps = { readonly actions: readonly ActionModel[] };

export type DialogProps = {
  /** `aria-busy` while an answer is in flight. */
  readonly busy?: boolean;
  readonly children: ReactNode;
  /** The ids of the message and the danger (`aria-describedby`). */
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
  readonly onOpen: () => void;
  readonly onPoint: () => void;
  readonly panelActive: boolean;
  /** The row's place in the listing, from 1. */
  readonly position: number;
  /** How many rows the listing has. */
  readonly setSize: number;
};

/** The kit lays out the screen; every slot is drawn. */
export type FrameProps = {
  readonly actionBar: ReactNode;
  /** The development build's banner, drawn by every kit under the window's strip; null in a release build. */
  readonly banner: null | string;
  /** The divider between the panels; `null` until the settings are loaded, then the panels split in half. */
  readonly divider: DividerModel | null;
  readonly left: ReactNode;
  /** The core's text of a refused command or a failed action, drawn by every kit. */
  readonly notice: null | string;
  /** The progress while an operation runs, else the last outcome, else null. */
  readonly operation: ReactNode;
  /** The shown question or an outcome's dialog, drawn over everything; `null` when none. */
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

/** A module view draws its own dialog: the screen mounts `ModuleView` alone, never inside `Dialog`. */
export type ModuleViewProps = { readonly view: ModuleViewModel };

/**
 * How the last operation ended, until it is closed or the next one starts: `Outcome` draws it in the frame's operation
 * slot, `OutcomeDialog` in a modal dialog with one OK button (Enter and Escape close it) when the core says so.
 */
export type OutcomeProps = { readonly outcome: OutcomeModel };

export type PanelProps = { readonly panel: PanelModel; readonly zoneTabs: ReactNode };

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

export type SettingsScreenProps = { readonly model: SettingsScreenModel };

export type StatusBarProps = { readonly text: string };

/**
 * Every component a theme provides. A kit is complete in itself: its `Panel` draws rows with its own `EntryRow`,
 * its `ModuleView` draws a `progress` body with its own `Progress`, its `Question` is drawn inside its own `Dialog`.
 */
export type ThemeKit = {
  readonly ActionBar: ComponentType<ActionBarProps>;
  readonly Dialog: ComponentType<DialogProps>;
  readonly EntryRow: ComponentType<EntryRowProps>;
  readonly Frame: ComponentType<FrameProps>;
  readonly ModuleView: ComponentType<ModuleViewProps>;
  readonly name: ThemeName;
  readonly Outcome: ComponentType<OutcomeProps>;
  readonly OutcomeDialog: ComponentType<OutcomeProps>;
  readonly Panel: ComponentType<PanelProps>;
  readonly Progress: ComponentType<ProgressProps>;
  readonly Question: ComponentType<QuestionProps>;
  readonly SettingsScreen: ComponentType<SettingsScreenProps>;
  readonly StatusBar: ComponentType<StatusBarProps>;
  readonly ZoneTabs: ComponentType<ZoneTabsProps>;
};

export type ZoneTabsProps = { readonly freeSpace: null | string; readonly tabs: readonly ZoneTabModel[] };
