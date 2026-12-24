import { type RefObject, useCallback, useLayoutEffect, useRef, useState } from 'react';

import type { RowRange } from '../../kit';
import type { TableModel } from '../../logic/models';

import { type ColumnPlaces, type ColumnRange, HEAD_HEIGHT, scrollToColumn, visibleColumns } from './table-columns';
import { useRowsView } from './use-rows-view';

type View = { readonly columns: ColumnRange; readonly rows: RowRange };

/**
 * The rows and the columns that `scroller` shows, below the names and beside the numbers, which are `numbers` wide:
 * the rows by `useRowsView`, and the cell with the cursor is scrolled into view as it moves.
 */
export const useTableView = (
  { cursor, moves, showRows, top, total }: TableModel,
  places: ColumnPlaces,
  numbers: number,
  scroller: RefObject<HTMLElement | null>,
): View => {
  const rows = useRowsView({ cursor: cursor?.at ?? null, moves, showRows, top, total }, HEAD_HEIGHT, scroller);
  const [columns, setColumns] = useState<ColumnRange>({ end: 0, first: 0 });
  const movesRef = useRef(moves);

  const measure = useCallback((): void => {
    const element = scroller.current;

    if (element === null) {
      return;
    }
    const next = visibleColumns(places, element.scrollLeft, element.clientWidth - numbers);

    setColumns((before) => (before.end === next.end && before.first === next.first ? before : next));
  }, [numbers, places, scroller]);

  useLayoutEffect(() => {
    const element = scroller.current;

    if (element === null) {
      return;
    }
    measure();
    element.addEventListener('scroll', measure, { passive: true });
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure);
    observer?.observe(element);

    return (): void => {
      element.removeEventListener('scroll', measure);
      observer?.disconnect();
    };
  }, [measure, scroller]);

  useLayoutEffect(() => {
    const element = scroller.current;

    if (element === null || cursor === null || movesRef.current === moves) {
      return;
    }
    movesRef.current = moves;
    const across =
      cursor.column === null
        ? 0
        : scrollToColumn(places, cursor.column, element.scrollLeft, element.clientWidth - numbers);

    if (across !== null) {
      element.scrollLeft = across;
    }
    measure();
  }, [cursor, measure, moves, numbers, places, scroller]);

  return { columns, rows };
};
