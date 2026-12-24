import { ROW_HEIGHT } from './list-metrics';

/** The highest sheet, in px: a browser draws nothing below about 33 500 000. */
export const SHEET_LIMIT = 32_000_000;

/** How high the sheet of `total` rows is, in px. */
export const heightOf = (total: number): number => Math.min(total * ROW_HEIGHT, SHEET_LIMIT);

type Sheet = {
  /** The place in the rows, in px from the first, that is at the top once the sheet is scrolled by `scrollTop`. */
  readonly placeOf: (scrollTop: number) => number;
  /** The way back. */
  readonly scrollOf: (place: number) => number;
};

/** Whether `total` rows are higher than a sheet, so that the same scroll is another place for another number of them. */
export const isTooTall = (total: number): boolean => total * ROW_HEIGHT > SHEET_LIMIT;

const same = (value: number): number => value;

/** The sheet of `total` rows in a view `viewHeight` high: rows that are higher than it go by faster than it scrolls. */
export const sheetOf = (total: number, viewHeight: number): Sheet => {
  if (!isTooTall(total)) {
    return { placeOf: same, scrollOf: same };
  }
  const furthest = total * ROW_HEIGHT - viewHeight;
  const ratio = furthest / (SHEET_LIMIT - viewHeight);

  return {
    placeOf: (scrollTop) => Math.min(Math.max(scrollTop * ratio, 0), furthest),
    scrollOf: (place) => place / ratio,
  };
};
