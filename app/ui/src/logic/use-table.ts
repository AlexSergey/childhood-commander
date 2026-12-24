import { useCallback, useMemo } from 'react';

import type { CopyWhat, ViewerView } from '../ipc/bindings.generated';
import type { AskNumbers } from './ask-numbers';
import type { TableModel, TableRowModel } from './models';

import { send } from '../state/connect';
import { createHeldTable, type HeldTable } from './held-table';
import { shownText } from './shown-text';
import { useHeldRows } from './use-held-rows';
import { useCoreStore } from './use-send';
import { askStep, showRowsOf } from './viewer-step';

/**
 * The table shown, `null` while there is none, where a search in it begins, and what is copied of it. The rows about
 * the view are held, the others asked for as they are seen. The cursor and the place are kept while the file is the
 * same one, whatever its mode. `numbers` are those of the file's requests. The keys are taken wherever the focus is in
 * the viewer, but not while it is `paused`.
 */
export const useTable = (
  view: null | ViewerView,
  paused: boolean,
  numbers: AskNumbers,
): Pick<HeldTable, 'beginFind' | 'endWait'> & {
  /** The cell or the row with the cursor. */
  readonly chosen: () => CopyWhat | null;
  readonly model: null | Omit<TableModel, 'all' | 'label' | 'said'>;
} => {
  const store = useCoreStore();
  const viewer = view?.viewer ?? null;
  const body = view?.body.kind === 'table' ? view.body : null;
  const { held: table, shown } = useHeldRows(
    () =>
      createHeldTable(
        {
          show: showRowsOf(store, viewer),
          sort: async (column, asked) =>
            viewer !== null &&
            (await send(store, () => askStep({ asked, column, kind: 'sort-table', viewer }))) === null,
        },
        numbers,
      ),
    numbers,
    body,
    view?.find ?? null,
    paused,
  );

  const chosen = useCallback((): CopyWhat | null => {
    const at = table.cursorInFile();

    if (at === null) {
      return null;
    }

    return at.column === null ? { kind: 'row', row: at.row } : { column: at.column, kind: 'cell', row: at.row };
  }, [table]);
  const model = useMemo((): ReturnType<typeof useTable>['model'] => {
    if (shown === null) {
      return null;
    }
    const { columns, sort, total } = shown.body;

    return {
      columns: columns.map(({ name, numeric, width }, index) => ({
        name: shownText(name),
        numeric,
        sort: sort?.column === index ? (sort.descending ? 'descending' : 'ascending') : null,
        sortBy: (): void => {
          table.sortBy(index);
        },
        width,
      })),
      cursor: shown.cursor,
      moves: shown.moves,
      point: table.point,
      rowAt: (at): null | TableRowModel => {
        const row = shown.rows.get(at);

        return row === undefined ? null : { cells: row.cells.map(shownText), marked: row.marked, number: row.row + 1 };
      },
      showRows: table.showRows,
      top: shown.top,
      total,
    };
  }, [shown, table]);

  return { beginFind: table.beginFind, chosen, endWait: table.endWait, model: body === null ? null : model };
};
