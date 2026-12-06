import type { EntryKind, PanelId, Tone, ZoneKind } from '../ipc/bindings.generated';

export type ActionModel = {
  readonly description: string;
  readonly id: string;
  /** The action's key as written on a keyboard: `F2`, `⇧F6`. */
  readonly key: null | string;
  readonly name: string;
  readonly run: () => void;
};

export type ChoiceControl = {
  readonly choose: (value: string) => void;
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
  /** The zone's name, then each folder below its root; each opens that folder. */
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

export type SettingRowModel = {
  readonly control: ChoiceControl | ToggleControl;
  readonly key: string;
  readonly label: string;
  /** What is wrong with the stored value, in the core's words; `null` when nothing. */
  readonly problem: null | string;
};

export type ToggleControl = {
  readonly kind: 'toggle';
  readonly set: (value: boolean) => void;
  readonly value: boolean;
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
