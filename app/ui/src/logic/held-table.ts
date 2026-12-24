import type { TableBody, TableRow } from '../ipc/bindings.generated';
import type { AskNumbers } from './ask-numbers';
import type { TableCursor } from './models';
import type { PlaceAsked } from './viewer-step';

import { createHeldRows, type HeldRows } from './held-rows';

/** The table of one file: the rows held about those seen, and the cursor in them. */
export type HeldTable = Omit<
  HeldRows<TableBody, TableRow, TableCursor>,
  'change' | 'cursorInFile' | 'point' | 'reachedBy'
> & {
  /** The number in the file of the row with the cursor, and its column; `null` until the row is held. */
  readonly cursorInFile: () => null | { readonly column: null | number; readonly row: number };
  /** Whether the key, pressed with ⌥ or with no modifier, is one of the table's. */
  readonly onKey: (key: string, withOption: boolean) => boolean;
  /** The user chose a cell, or a row. */
  readonly point: (at: number, column: null | number) => void;
  /** The table is sorted by a column, the way that comes after the one it is sorted by. */
  readonly sortBy: (column: number) => void;
};

type Ask = {
  /** `false` when it was refused. */
  readonly show: (rows: PlaceAsked) => Promise<boolean>;
  readonly sort: (column: number, asked: number) => Promise<boolean>;
};

/** The table of one file: a sort puts its rows in another order. */
export const createHeldTable = ({ show, sort }: Ask, numbers: AskNumbers): HeldTable => {
  const { change, cursorInFile, point, reachedBy, ...held } = createHeldRows<TableRow, TableBody, TableCursor>(
    { begins: { at: 0, column: 0 }, numberOf: ({ row }) => row, orderOf: (body) => JSON.stringify(body.sort) },
    show,
    numbers,
  );

  /** Where a key takes the cursor; `null` for one that is none of the table's. */
  const moved = (key: string): null | TableCursor => {
    const shown = held.shown();

    if (shown === null) {
      return null;
    }
    const { at, column } = shown.cursor ?? { at: 0, column: 0 };

    switch (key) {
      case 'ArrowLeft': {
        return { at, column: column === null || column === 0 ? null : column - 1 };
      }
      case 'ArrowRight': {
        return { at, column: column === null ? 0 : Math.min(column + 1, shown.body.columns.length - 1) };
      }
      default: {
        const to = reachedBy(key);

        return to === null ? null : { at: to, column };
      }
    }
  };

  return {
    ...held,
    cursorInFile: (): ReturnType<HeldTable['cursorInFile']> => {
      const known = cursorInFile();

      return known === null ? null : { column: known.cursor.column, row: known.row };
    },
    onKey: (key, withOption): boolean => {
      const to = withOption ? null : moved(key);

      if (to === null) {
        return false;
      }
      point(to);

      return true;
    },
    point: (at, column): void => {
      point({ at, column });
    },
    sortBy: (column): void => {
      change((asked) => sort(column, asked), true);
    },
  };
};
