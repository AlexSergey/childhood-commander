import type { ComponentType, ReactNode } from 'react';

import type { Tone } from '../ipc/bindings.generated';
import type { ActionModel, EntryModel, ModuleViewModel, PanelModel, ZoneTabModel } from '../logic/models';
import type { ThemeName } from './theme-name';

export type ActionBarProps = { readonly actions: readonly ActionModel[] };

export type ConfirmProps = {
  readonly confirm: string;
  readonly items: readonly string[];
  readonly onCancel: () => void;
  readonly onConfirm: () => void;
  readonly question: string;
  readonly tone: Tone;
};

export type DialogProps = { readonly children: ReactNode; readonly onClose: () => void; readonly title: string };

export type EntryRowProps = {
  readonly entry: EntryModel;
  readonly onOpen: () => void;
  readonly onPoint: () => void;
  readonly panelActive: boolean;
};

/** The kit lays out the screen; every slot is drawn. */
export type FrameProps = {
  readonly actionBar: ReactNode;
  readonly left: ReactNode;
  /** The core's text of a refused command or a failed action, drawn by every kit. */
  readonly notice: null | string;
  readonly operation: ReactNode;
  readonly right: ReactNode;
  /** The app's name and version. */
  readonly title: string;
  readonly views: ReactNode;
};

/** A module view draws its own dialog: the screen mounts `ModuleView` alone, never inside `Dialog`. */
export type ModuleViewProps = { readonly view: ModuleViewModel };

export type PanelProps = { readonly panel: PanelModel; readonly zoneTabs: ReactNode };

export type ProgressProps = {
  readonly done: number;
  readonly label: string;
  readonly onCancel: (() => void) | null;
  readonly total: null | number;
};

export type StatusBarProps = { readonly text: string };

/**
 * Every component a theme provides. A kit is complete in itself: its `Panel` draws rows with its own `EntryRow`,
 * its `ModuleView` draws a `confirm` body with its own `Confirm` and a `progress` body with its own `Progress`.
 */
export type ThemeKit = {
  readonly ActionBar: ComponentType<ActionBarProps>;
  readonly Confirm: ComponentType<ConfirmProps>;
  readonly Dialog: ComponentType<DialogProps>;
  readonly EntryRow: ComponentType<EntryRowProps>;
  readonly Frame: ComponentType<FrameProps>;
  readonly ModuleView: ComponentType<ModuleViewProps>;
  readonly name: ThemeName;
  readonly Panel: ComponentType<PanelProps>;
  readonly Progress: ComponentType<ProgressProps>;
  readonly StatusBar: ComponentType<StatusBarProps>;
  readonly ZoneTabs: ComponentType<ZoneTabsProps>;
};

export type ZoneTabsProps = { readonly freeSpace: null | string; readonly tabs: readonly ZoneTabModel[] };
