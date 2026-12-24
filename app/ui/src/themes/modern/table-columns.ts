import { ROW_HEIGHT } from './list-metrics';

/**
 * The room of a character, of a digit of the numbers, of the space on both sides of a cell and of the sign of the sort
 * beside a name, in px.
 */
const CHARACTER = 8;
const DIGIT = 9;
const SPACE = 24;
const SIGN = 16;

/** The columns drawn beyond each edge of the view. */
const BESIDE = 1;

/** The height of the names over the rows: that of a row. */
export const HEAD_HEIGHT = ROW_HEIGHT;

/** Where the columns lie, in px from the first one. */
export type ColumnPlaces = {
  readonly all: number;
  readonly starts: readonly number[];
  readonly widths: readonly number[];
};

export type ColumnRange = { readonly end: number; readonly first: number };

export const placesOf = (characters: readonly number[]): ColumnPlaces => {
  const widths = characters.map((count) => count * CHARACTER + SPACE + SIGN);
  const starts: number[] = [];
  let all = 0;

  for (const width of widths) {
    starts.push(all);
    all += width;
  }

  return { all, starts, widths };
};

/** How wide the column of the numbers is, for `total` rows under `name`. */
export const numbersWidth = (total: number, name: string): number =>
  Math.max(String(total).length, name.length) * DIGIT + SPACE;

/** The columns a view `width` wide shows at this scroll, and one more on each side. */
export const visibleColumns = ({ starts, widths }: ColumnPlaces, scrollLeft: number, width: number): ColumnRange => {
  if (width <= 0) {
    return { end: 0, first: 0 };
  }
  const isSeen = (start: number, index: number): boolean =>
    start + (widths[index] ?? 0) > scrollLeft && start < scrollLeft + width;
  const first = starts.findIndex(isSeen);
  const last = starts.findLastIndex(isSeen);

  return first < 0
    ? { end: 0, first: 0 }
    : { end: Math.min(last + 1 + BESIDE, starts.length), first: Math.max(first - BESIDE, 0) };
};

/** The scroll that brings a column into a view `width` wide, its start first; `null` when it is in it. */
export const scrollToColumn = (
  { starts, widths }: ColumnPlaces,
  column: number,
  scrollLeft: number,
  width: number,
): null | number => {
  const start = starts[column] ?? 0;
  const end = start + (widths[column] ?? 0);

  if (start < scrollLeft || end - start > width) {
    return start === scrollLeft ? null : start;
  }

  return end > scrollLeft + width ? end - width : null;
};
