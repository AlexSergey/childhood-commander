import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

import type { RowRange } from '../../kit';

import { scrollToShow, visibleRange } from '../../kit';
import { ROW_HEIGHT } from './list-metrics';
import { isTooTall, sheetOf } from './tall-sheet';

/** The rows of a table or of a tree, as their model gives them. */
type RowsModel = {
  /** The place of the row with the cursor. */
  readonly cursor: null | number;
  readonly moves: number;
  readonly showRows: (first: number, count: number) => void;
  readonly top: number;
  readonly total: number;
};

/** The rows seen, and how far below its place among the rows each is drawn on the sheet, in px. */
type RowsView = RowRange & { readonly shift: number };

/**
 * The rows that `scroller` shows below its head, `head` high: it begins at the row at the top, tells the model which
 * rows are seen and scrolls the cursor into view as it moves. More rows than a sheet can hold are drawn shifted
 * (`tall-sheet.ts`), and stay where they are as their number changes.
 */
export const useRowsView = (
  { cursor, moves, showRows, top, total }: RowsModel,
  head: number,
  scroller: RefObject<HTMLElement | null>,
): RowsView => {
  const [rows, setRows] = useState<RowsView>({ count: 0, first: 0, shift: 0 });
  // The cursor is brought into sight by a move, not as the rows are drawn: it goes on where it was.
  const movesRef = useRef(moves);
  const [begins] = useState({ at: cursor, top, total });
  const placeRef = useRef<null | { readonly place: number; readonly total: number }>(null);

  const measure = useCallback((): void => {
    const element = scroller.current;

    if (element === null) {
      return;
    }
    const viewportHeight = element.clientHeight - head;
    const place = sheetOf(total, viewportHeight).placeOf(element.scrollTop);
    const range = visibleRange({ overscan: 0, rowHeight: ROW_HEIGHT, scrollTop: place, total, viewportHeight });
    const next = { ...range, shift: element.scrollTop - place };

    placeRef.current = { place, total };
    setRows((before) =>
      before.count === next.count && before.first === next.first && before.shift === next.shift ? before : next,
    );
  }, [head, scroller, total]);

  useLayoutEffect(() => {
    const element = scroller.current;

    if (element === null) {
      return;
    }
    const scrollTop = begins.top * ROW_HEIGHT;
    const viewportHeight = element.clientHeight - head;
    const { scrollOf } = sheetOf(begins.total, viewportHeight);

    element.scrollTop = scrollOf(scrollTop);
    // A cursor that an edge of the view would cut is seen whole.
    if (begins.at !== null && Math.abs(begins.at * ROW_HEIGHT - scrollTop) < viewportHeight) {
      element.scrollTop = scrollOf(
        scrollToShow({ index: begins.at, rowHeight: ROW_HEIGHT, scrollTop, viewportHeight }) ?? scrollTop,
      );
    }
  }, [begins, head, scroller]);

  useLayoutEffect(() => {
    const element = scroller.current;

    if (element === null) {
      return;
    }
    const { current: before } = placeRef;

    // Only then: a scroll that is written loses steps of the wheel.
    if (before !== null && before.total !== total && (isTooTall(before.total) || isTooTall(total))) {
      element.scrollTop = sheetOf(total, element.clientHeight - head).scrollOf(before.place);
    }
    measure();
    element.addEventListener('scroll', measure, { passive: true });
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure);
    observer?.observe(element);

    return (): void => {
      element.removeEventListener('scroll', measure);
      observer?.disconnect();
    };
  }, [head, measure, scroller, total]);

  useLayoutEffect(() => {
    const element = scroller.current;

    if (element === null || cursor === null || movesRef.current === moves) {
      return;
    }
    movesRef.current = moves;
    const viewportHeight = element.clientHeight - head;
    const { placeOf, scrollOf } = sheetOf(total, viewportHeight);
    const scrollTop = placeOf(element.scrollTop);
    const down = scrollToShow({ index: cursor, rowHeight: ROW_HEIGHT, scrollTop, viewportHeight });

    if (down !== null) {
      element.scrollTop = scrollOf(down);
    }
    measure();
  }, [cursor, head, measure, moves, scroller, total]);

  const { count, first } = rows;

  useEffect(() => {
    if (count > 0) {
      showRows(first, count);
    }
  }, [count, first, showRows]);

  return rows;
};
