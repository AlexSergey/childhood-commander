import type { EntryKind, PanelId, Tone, ZoneKind } from '../ipc/bindings.generated';

export type ActionModel = {
  readonly description: string;
  readonly id: string;
  /** The action's key as written on a keyboard: `F2`, `⇧F6`. */
  readonly key: null | string;
  readonly name: string;
  readonly run: () => void;
};

export type EntryModel = {
  readonly atCursor: boolean;
  readonly id: number;
  readonly kind: EntryKind;
  readonly name: string;
  readonly selected: boolean;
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
  readonly done: number;
  /** `ui.operation.running` with the items done and their total. */
  readonly label: string;
  readonly total: null | number;
};

export type PanelModel = {
  readonly activate: () => void;
  readonly active: boolean;
  readonly entries: readonly EntryModel[];
  /** The zone's space as `ui.panel.free-space`, when the zone knows it. */
  readonly freeSpace: null | string;
  readonly id: PanelId;
  readonly loading: boolean;
  readonly moveCursorTo: (entry: number) => void;
  readonly open: (entry: number) => void;
  readonly path: readonly string[];
  readonly status: string;
  readonly toggleSelect: (entry: number) => void;
};

export type ViewBodyModel =
  | {
      readonly answer: () => void;
      readonly confirm: string;
      readonly items: readonly string[];
      readonly kind: 'confirm';
      readonly question: string;
      readonly tone: Tone;
    }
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
