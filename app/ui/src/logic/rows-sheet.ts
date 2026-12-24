import type { HeldEnds, RowPlace, SeenRows } from './sliding-rows';

/** The first line of a mark: how far under the top of its row and how high, in pixels. */
export type LaidMark = { readonly height: number; readonly inRow: number };

/** The rows held as they are laid out; `height` is theirs with the edge around them. */
export type LaidRows = { readonly height: number; readonly rows: readonly LaidRow[] };

/** The rows as a kit lays them out: it draws, measures and scrolls, and decides nothing. All is in pixels. */
export type RowsArea = {
  readonly draw: (drawing: SheetDrawing) => void;
  readonly laid: () => LaidRows;
  /** The height of a line. */
  readonly line: () => number;
  /** Where the found place is drawn; `null` when it is not. */
  readonly mark: () => LaidMark | null;
  /** To the start or the end of the widest row in sight, or to the found place when it is out of sight. */
  readonly scrollAcross: (to: 'end' | 'mark' | 'start') => void;
  readonly scrollTo: (y: number) => void;
  readonly scrollTop: () => number;
  /** The height of the view. */
  readonly view: () => number;
};

/** The rows held on their sheet: where they lie on it, and what is seen of them. */
export type RowsSheet = {
  /**
   * Other rows were drawn, or the same ones anew: the row of `place` stays where it is, and nothing scrolls. But where
   * the sheet has no room left above, the rows and the view go down it together, by one scroll that is written: only
   * after 250 000 pixels or more up without a rest, or when rows above came to be higher and no rest came since.
   */
  readonly keep: (place: RowPlace, ends: HeldEnds) => void;
  /** The rows may be laid out otherwise from now on, those above the ones held too: a rest brings the rows back. */
  readonly layAnew: () => void;
  /** What is seen now; `null` without a row or a height. */
  readonly measure: () => null | SeenRows;
  /** Scrolls to `place`. */
  readonly put: (place: RowPlace, ends: HeldEnds) => void;
  /**
   * Has the `mark` in the row at `offset`, or the start of the row, seen: a third from the top if it is not yet, or if
   * the text `isMoved` anyway.
   */
  readonly reveal: (offset: number, mark: LaidMark | null, ends: HeldEnds, isMoved: boolean) => void;
  readonly scroll: (step: SheetStep) => void;
  /** To be called at rest only, as it scrolls: brings the rows back from the edge of the sheet. Nothing is seen of it. */
  readonly settle: () => void;
};

/** Where the kit draws the sheet and the rows on it. */
export type SheetDrawing = {
  /** How far under the top of the sheet the rows lie. */
  readonly above: number;
  readonly height: number;
  /** The rows never go below the top of the view: they begin with the first one of the file. */
  readonly stops: boolean;
};

/** One step of a key through the rows. */
export type SheetStep = 'line-down' | 'line-up' | 'page-down' | 'page-up';

/** A row as it lies among those held: how far from their top and how high, in pixels. */
type LaidRow = { readonly height: number; readonly offset: number; readonly top: number };

/** Where the rows of a jump lie, and how much sheet is left under the last ones: no wheel comes to an end of it. */
export const MIDDLE = 1_000_000;

// Nearer to the top of the sheet than this the rows are brought back; browsers count exactly up to 33 million.
const NEAR = 250_000;
const MOST = 8_000_000;

const NOTHING: LaidRows = { height: 0, rows: [] };

/** The index of the last row `is` holds for, which it does for the first ones; the first row without any. */
const lastWhere = (rows: readonly LaidRow[], is: (row: LaidRow) => boolean): number => {
  let low = 0;
  let high = rows.length - 1;

  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    const row = rows[middle];

    if (row !== undefined && is(row)) {
      low = middle;
    } else {
      high = middle - 1;
    }
  }

  return low;
};

const rowOf = (rows: readonly LaidRow[], offset: number): LaidRow | undefined =>
  rows[lastWhere(rows, (row) => row.offset <= offset)];

/** The row that starts at `offset`, if it is held. */
const rowAt = (rows: readonly LaidRow[], offset: number): LaidRow | undefined => {
  const row = rowOf(rows, offset);

  return row?.offset === offset ? row : undefined;
};

/** How far `y` is through a row, 0 to 1. */
const partOf = ({ height, top }: LaidRow, y: number): number =>
  height === 0 ? 0 : Math.min(Math.max((y - top) / height, 0), 1);

/**
 * Rows on a tall sheet, on which a row stays where it lies while others come and go above and below it. So a slide
 * scrolls nothing: a scroll that is written takes away the steps of the wheel that came meanwhile, as the web view
 * scrolls by itself.
 */
export const createRowsSheet = (area: RowsArea): RowsSheet => {
  let above = 0;
  let ends: HeldEnds = { isEnd: true, isStart: true };
  /** Whether the first row of the file would lie at the top of the sheet: it stops the scroll there by itself. */
  let isExact = true;
  let laid = NOTHING;

  /** At the end of the file rows that do not fill the view with one to spare: any of them can be at the top. */
  const isShort = (): boolean =>
    ends.isEnd && !ends.isStart && laid.height - (laid.rows[1]?.top ?? laid.height) < area.view();

  const heightOf = (): number => {
    const last = laid.rows.at(-1);
    const edge = last === undefined ? 0 : laid.height - last.top - last.height;
    const below = !ends.isEnd ? MIDDLE : isShort() ? area.view() - edge - area.line() : 0;

    return above + Math.max(laid.height + below, area.view());
  };

  const draw = (): void => {
    area.draw({ above, height: heightOf(), stops: ends.isStart });
  };

  const scrollTo = (y: number): void => {
    area.scrollTo(Math.max(Math.min(y, heightOf() - area.view()), ends.isStart ? above : 0));
  };

  /** Moves the rows and the view together. */
  const shift = (by: number): void => {
    const from = area.scrollTop();

    above += by;
    draw();
    scrollTo(from + by);
  };

  const lay = (): void => {
    laid = area.laid();
  };

  const put = ({ offset, part, past }: RowPlace, held: HeldEnds): void => {
    ends = held;
    lay();
    isExact = ends.isStart;
    above = ends.isStart ? 0 : MIDDLE;
    draw();
    const row = rowOf(laid.rows, offset);

    if (row === undefined) {
      return;
    }
    const y = row.top + part * row.height + past;
    // The rows above the end would be asked for at once if the first one were seen, and may not go to the end.
    const isEnd = isShort() && y > laid.height;

    scrollTo(above + (isEnd ? (laid.rows[1]?.top ?? 0) : y));
  };

  return {
    keep: (place, held): void => {
      const { rows } = laid;
      const before = rowAt(rows, place.offset);

      lay();
      const now = rowAt(laid.rows, place.offset);

      if (before === undefined || now === undefined) {
        put(place, held);

        return;
      }
      ends = held;
      isExact &&= rows.every(({ height, offset }) => (rowAt(laid.rows, offset)?.height ?? height) === height);
      above =
        now.height === before.height
          ? above + before.top - now.top
          : area.scrollTop() - Math.min(place.past, 0) - place.part * now.height - now.top;
      if (above < 0) {
        shift(ends.isStart ? -above : MIDDLE - above);
      } else {
        draw();
      }
    },
    layAnew: (): void => {
      // Nothing is above the first row of the file.
      isExact &&= ends.isStart;
    },
    measure: (): null | SeenRows => {
      const { rows } = laid;
      const from = area.scrollTop();
      const view = area.view();

      // The view went above the first row of the file, which stayed at its top: so does its place.
      if (ends.isStart && from < above) {
        above = Math.max(from, 0);
        draw();
      }
      const top = rows[lastWhere(rows, (row) => above + row.top <= from)];
      const bottom = rows[lastWhere(rows, (row) => above + row.top < from + view)];

      return top === undefined || bottom === undefined || view === 0
        ? null
        : {
            bottom: bottom.offset,
            bottomPart: partOf(bottom, from + view - above),
            past: from - above - top.top,
            top: top.offset,
            topPart: partOf(top, from - above),
          };
    },
    put,
    reveal: (offset, mark, held, isMoved): void => {
      lay();
      const row = rowAt(laid.rows, offset);

      if (row === undefined) {
        return;
      }
      const { height, inRow } = mark ?? { height: area.line(), inRow: 0 };
      const from = above + row.top + inRow - area.scrollTop();

      if (isMoved || from < 0 || from + height > area.view()) {
        put({ offset, part: 0, past: inRow - area.view() / 3 }, held);
      }
    },
    scroll: (step): void => {
      const line = area.line();
      // Not over rows that no window holds together with those seen.
      const [first, last] = [laid.rows[0], laid.rows.at(-1)];
      const held = first === undefined || last === undefined ? 0 : last.top + last.height - first.top;
      const page = Math.max(Math.min(area.view(), held) - line, line);
      const by = { 'line-down': line, 'line-up': -line, 'page-down': page, 'page-up': -page }[step];

      scrollTo(area.scrollTop() + by);
    },
    settle: (): void => {
      if (ends.isStart) {
        isExact = true;
        if (above > 0) {
          shift(-above);
        }
      } else if (above > MOST || (!isExact && above < NEAR)) {
        isExact = false;
        shift(MIDDLE - above);
      }
    },
  };
};
