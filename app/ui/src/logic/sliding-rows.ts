import type { ViewerPlace } from '../ipc/bindings.generated';

/** A place the rows are asked about; where a line starts is the core's to find. */
export type FilePlace = Exclude<ViewerPlace, { kind: 'line' | 'row' }>;

/** A place found in the file: the row it is in and the UTF-16 units before it there. */
export type FoundPlace = { readonly column: number; readonly offset: number };

/** Whether the first and the last row of the file are held: nothing is scrolled beyond them. */
export type HeldEnds = { readonly isEnd: boolean; readonly isStart: boolean };

/** The row to put at the top, scrolled past by `past` pixels and `part` of its height, as far as the rows allow. */
export type RowPlace = { readonly offset: number; readonly part: number; readonly past: number };

/** The rows of a file about the row at `anchor`; each starts where the one before ends. */
export type RowsWindow = { readonly anchor: number; readonly rows: readonly Row[]; readonly size: number };

/** The rows the kit has seen by their offsets: how much of the first is above the view and of the last within it. */
export type SeenRows = {
  readonly bottom: number;
  /** The part of the last row down to the view's edge, 0 to 1. */
  readonly bottomPart: number;
  /** How far the first row is scrolled past, in pixels; less than none where the view begins above it. */
  readonly past: number;
  readonly top: number;
  /** The same as a part of the first row's height, 0 to 1. */
  readonly topPart: number;
};

/** Where the thumb starts and how much it covers, each 0 to 1. */
export type Thumb = { readonly from: number; readonly length: number };

type Row = { readonly end: number; readonly offset: number };

/** The most rows before the one asked for that are wished for. */
const ROWS_BEFORE = 96;

/** The whole of `Fraction`. */
export const WHOLE = 10_000;

// More pixels than any window of rows has.
const FAR = 1_000_000_000;

/** The index of the row that holds the byte `offset`: the first one before all of them, the last one after. */
const rowAt = (rows: readonly Row[], offset: number): number => {
  let low = 0;
  let high = rows.length - 1;

  while (low < high) {
    const middle = Math.ceil((low + high) / 2);

    if ((rows[middle]?.offset ?? 0) <= offset) {
      low = middle;
    } else {
      high = middle - 1;
    }
  }

  return low;
};

/** The byte that a part of the file, of 10 000, starts at. */
const byteOf = (of: number, size: number): number => Math.floor((size * of) / WHOLE);

const startOf = ({ rows }: RowsWindow): number => rows[0]?.offset ?? 0;
const endOf = ({ rows, size }: RowsWindow): number => rows.at(-1)?.end ?? size;

/** Whether the first and the last row of the file are among them. */
export const endsOf = (shown: RowsWindow): HeldEnds => ({
  isEnd: endOf(shown) >= shown.size,
  isStart: startOf(shown) === 0,
});

/** Whether the rows hold the byte `offset`. */
export const holds = (shown: RowsWindow, offset: number): boolean => offset >= startOf(shown) && offset < endOf(shown);

/** Whether the rows hold the place, so that it need not be asked for. */
export const startsInside = (shown: RowsWindow, place: FilePlace): boolean => {
  switch (place.kind) {
    case 'end': {
      return endOf(shown) >= shown.size;
    }
    case 'fraction': {
      return holds(shown, byteOf(place.of, shown.size));
    }
    case 'offset': {
      return holds(shown, place.offset);
    }
    case 'start': {
      return startOf(shown) === 0;
    }
  }
};

/** Where the rows are put for a jump to `place`: its row at the top, the file's end at the bottom. */
export const placeOf = (shown: RowsWindow, place: FilePlace): RowPlace => {
  const at = (offset: number): Row => shown.rows[rowAt(shown.rows, offset)] ?? { end: 0, offset: 0 };

  switch (place.kind) {
    case 'end': {
      return { offset: at(shown.size).offset, part: 0, past: FAR };
    }
    case 'fraction': {
      const byte = byteOf(place.of, shown.size);
      const { end, offset } = at(byte);

      return { offset, part: end === offset ? 0 : Math.min(Math.max((byte - offset) / (end - offset), 0), 1), past: 0 };
    }
    case 'offset': {
      return { offset: at(place.offset).offset, part: 0, past: 0 };
    }
    case 'start': {
      return { offset: startOf(shown), part: 0, past: -FAR };
    }
  }
};

/**
 * Where the rows of a new window are put: at the place of the jump they answer; else with the row at the top where it was
 * `before`, or the row that holds its place now, or else the row asked for.
 */
export const placeIn = (shown: RowsWindow, before: null | RowPlace, jump: FilePlace | null): RowPlace => {
  if (jump !== null) {
    return placeOf(shown, jump);
  }
  if (before !== null && holds(shown, before.offset)) {
    const row = shown.rows[rowAt(shown.rows, before.offset)];

    return row === undefined || row.offset === before.offset ? before : { offset: row.offset, part: 0, past: 0 };
  }

  return placeOf(
    shown,
    before === null && shown.anchor === 0 ? { kind: 'start' } : { kind: 'offset', offset: shown.anchor },
  );
};

/** How many rows of a window like this one are left for each side of those seen; at least one. */
const spareOf = ({ rows }: RowsWindow, seen: SeenRows): number =>
  Math.max(Math.floor((rows.length - (rowAt(rows, seen.bottom) - rowAt(rows, seen.top) + 1)) / 2), 1);

/** Whether the last row is seen and the file goes on after it: the rows may not fill the view. */
const endsInView = (shown: RowsWindow, seen: SeenRows): boolean =>
  seen.bottom === shown.rows.at(-1)?.offset && endOf(shown) < shown.size;

/**
 * How many rows to wish for above the one asked for: the more rows are seen, the fewer, as the rest of the window must
 * fill the view and go on below it. Only one where the rows about the top one did not fill it.
 */
export const beforeOf = (shown: null | RowsWindow, seen: null | SeenRows): number => {
  if (shown === null || seen === null) {
    return ROWS_BEFORE;
  }

  return seen.top === shown.anchor && endsInView(shown, seen) ? 1 : Math.min(spareOf(shown, seen), ROWS_BEFORE);
};

/**
 * The same for a slide. Where the view went above the first row held it waits for those: for as many as leave the rows
 * that are seen, and for half a window at least.
 */
export const beforeSlide = (shown: RowsWindow, seen: SeenRows): number => {
  const { length } = shown.rows;

  return seen.past < 0 && seen.top === startOf(shown) && startOf(shown) > 0
    ? Math.max(length - rowAt(shown.rows, seen.bottom) - 2, Math.floor(length / 2), 1)
    : beforeOf(shown, seen);
};

/**
 * The top row to ask the rows about, or `null` while enough are left on both sides: half of what a new window has there,
 * so that the next row does not ask again. Only for a window that brings rows on the side that is short: those about the
 * row at `anchor` are here already, so the top row must have moved from it towards that side, or give up rows above it
 * for more below. The same window would be asked for for ever.
 */
export const slideFrom = (shown: RowsWindow, seen: SeenRows): null | number => {
  if (shown.rows.length === 0) {
    return null;
  }
  const margin = Math.max(Math.floor(spareOf(shown, seen) / 2), 1);
  const above = rowAt(shown.rows, seen.top);
  const below = shown.rows.length - 1 - rowAt(shown.rows, seen.bottom);
  const bringsAbove = above === 0 || seen.top < shown.anchor;
  const bringsBelow = seen.top > shown.anchor || beforeOf(shown, seen) < above;
  const isShort =
    (above < margin && startOf(shown) > 0 && bringsAbove) ||
    (below < margin && endOf(shown) < shown.size && bringsBelow);

  return isShort ? seen.top : null;
};

/** The thumb, by the bytes of the file that are seen. */
export const thumbOf = (shown: RowsWindow, seen: SeenRows): Thumb => {
  if (shown.rows.length === 0 || shown.size === 0) {
    return { from: 0, length: 1 };
  }
  const byteAt = (offset: number, part: number): number => {
    const row = shown.rows[rowAt(shown.rows, offset)];

    return row === undefined ? 0 : row.offset + (row.end - row.offset) * part;
  };
  const from = byteAt(seen.top, seen.topPart) / shown.size;

  return { from, length: Math.max(byteAt(seen.bottom, seen.bottomPart) / shown.size - from, 0) };
};
