import type { SelectedPart } from './text-selection';

/** The two ways the bytes are drawn: as pairs of hex digits and as characters. */
export type HexPane = 'bytes' | 'text';

/** The pointer over the rows of bytes. */
export type HexPoint = {
  /** The byte under it, or the nearest one. */
  readonly byte: number;
  /** The end between two bytes nearest to it in each pane: a drag stays in the one it began in. */
  readonly ends: Readonly<Record<HexPane, number>>;
  readonly pane: HexPane;
};

/** The bytes from where the selection began to where it was taken, in either order, and the pane it was made in. */
export type HexSelection = { readonly from: number; readonly pane: HexPane; readonly to: number };

/** What is selected in the bytes of a file: all of them or a part. */
export type SelectedBytes = HexSelection | { readonly all: true };

/** How many bytes a row has. */
const HEX_ROW = 16;

/** Where the row that holds the byte `offset` starts; no bit is counted, as an offset may have more than 32. */
export const hexRowOf = (offset: number): number => Math.floor(offset / HEX_ROW) * HEX_ROW;

export const isSameHex = (one: HexSelection, other: HexSelection): boolean =>
  one.from === other.from && one.to === other.to && one.pane === other.pane;

/** What a press selects: nothing yet, the byte under it, or its row. */
export const hexPressed = ({ byte, ends, pane }: HexPoint, clicks: number): HexSelection => {
  if (clicks < 2) {
    return { from: ends[pane], pane, to: ends[pane] };
  }
  const from = clicks > 2 ? hexRowOf(byte) : byte;

  return { from, pane, to: clicks > 2 ? from + HEX_ROW : from + 1 };
};

/** The selection `now` with its end taken to a point, in its own pane; after all it begins at the start of the file. */
export const hexTaken = (now: null | SelectedBytes, { ends, pane }: HexPoint): HexSelection => {
  if (now === null) {
    return { from: ends[pane], pane, to: ends[pane] };
  }

  return 'all' in now ? { from: 0, pane, to: ends[pane] } : { ...now, to: ends[now.pane] };
};

/** The bytes of a row that are selected, counted from its first one; `null` for none. */
export const bytesSelected = (
  { bytes, offset }: { readonly bytes: readonly number[]; readonly offset: number },
  selection: null | SelectedBytes,
): null | Pick<SelectedPart, 'from' | 'to'> => {
  if (selection === null) {
    return null;
  }
  const [first, last] =
    'all' in selection
      ? [0, bytes.length]
      : [Math.min(selection.from, selection.to) - offset, Math.max(selection.from, selection.to) - offset];
  const from = Math.max(first, 0);
  const to = Math.min(last, bytes.length);

  return from < to ? { from, to } : null;
};
