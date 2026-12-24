import { type MouseEvent, type ReactElement, useId, useMemo, useRef } from 'react';

import type { TableProps } from '../../kit';
import type { TableColumnModel, TableCursor } from '../../logic/models';

import { useI18n } from '../../i18n';
import { keepFocus, pressOnce } from './column-button';
import { Icon } from './icons';
import { OVERSCAN, ROW_HEIGHT } from './list-metrics';
import { type ColumnPlaces, numbersWidth, placesOf } from './table-columns';
import { useTableView } from './use-table-view';

/** The cell under a press: its row and its column, `null` for the number of the row. */
const cellAt = (target: EventTarget): null | TableCursor => {
  const cell = target instanceof Element ? target.closest<HTMLElement>('[data-at]') : null;

  if (cell === null) {
    return null;
  }
  const { at, column } = cell.dataset;

  return { at: Number(at), column: column === undefined ? null : Number(column) };
};

type NameProps = {
  readonly column: TableColumnModel;
  readonly index: number;
  readonly places: ColumnPlaces;
  readonly shift: number;
};

/**
 * The rows of a table under the names of its columns, both kept in sight as the number of each row is. Only the rows
 * and the columns in view are drawn. A press in a cell chooses it, one on a number the whole row.
 */
export function Table({ model }: TableProps): ReactElement {
  const { t } = useI18n();
  const id = useId();
  const scrollerRef = useRef<HTMLDivElement>(null);
  const { all, columns, cursor, label, point, rowAt, said, total } = model;
  const places = useMemo(() => placesOf(columns.map(({ width }) => width)), [columns]);
  const rowName = t('ui.viewer.table.row');
  const shift = numbersWidth(total, rowName);
  const { columns: across, rows } = useTableView(model, places, shift, scrollerRef);
  const width = shift + places.all;

  const first = Math.max(rows.first - OVERSCAN, 0);
  const end = rows.count === 0 ? 0 : Math.min(rows.first + rows.count + OVERSCAN, total);
  const drawn = Array.from({ length: Math.max(end - first, 0) }, (_, index) => first + index);
  const drawnColumns = columns.slice(across.first, across.end).map((column, index) => ({
    column,
    index: across.first + index,
  }));
  const isCursorDrawn =
    cursor !== null &&
    cursor.at >= first &&
    cursor.at < end &&
    (cursor.column === null || (cursor.column >= across.first && cursor.column < across.end));

  const onMouseDown = (event: MouseEvent): void => {
    const cell = event.button === 0 ? cellAt(event.target) : null;

    if (cell !== null) {
      point(cell.at, cell.column);
    }
  };

  return (
    <div className="mk-text">
      <div className="mk-text-area">
        <div
          aria-activedescendant={isCursorDrawn ? `${id}-cursor` : undefined}
          aria-colcount={columns.length + 1}
          aria-label={label}
          aria-multiselectable="true"
          aria-rowcount={total + 1}
          className="mk-table"
          onMouseDown={onMouseDown}
          ref={scrollerRef}
          role="grid"
          tabIndex={0}
        >
          <div className="mk-table-head" role="rowgroup" style={{ width }}>
            <div aria-rowindex={1} className="mk-table-row" role="row">
              <span aria-colindex={1} className="mk-table-number" role="columnheader" style={{ width: shift }}>
                {rowName}
              </span>
              {drawnColumns.map(({ column, index }) => (
                <Name column={column} index={index} key={index} places={places} shift={shift} />
              ))}
            </div>
          </div>
          <div className="mk-table-sheet" role="rowgroup" style={{ height: total * ROW_HEIGHT, width }}>
            {drawn.map((at) => {
              const row = rowAt(at);
              const isCursorRow = cursor?.at === at;
              const isWhole = all || (isCursorRow && cursor.column === null);

              return (
                <div
                  aria-rowindex={at + 2}
                  aria-selected={isWhole}
                  className="mk-table-row"
                  data-cursor={isCursorRow || undefined}
                  data-marked={row?.marked === true || undefined}
                  key={at}
                  role="row"
                  style={{ top: at * ROW_HEIGHT }}
                >
                  <span
                    aria-colindex={1}
                    aria-selected={isWhole}
                    className="mk-table-number"
                    data-at={at}
                    id={isCursorRow && cursor.column === null ? `${id}-cursor` : undefined}
                    role="rowheader"
                    style={{ width: shift }}
                  >
                    {row?.number}
                  </span>
                  {drawnColumns.map(({ column, index }) => {
                    const isChosen = isCursorRow && cursor.column === index;

                    return (
                      <span
                        aria-colindex={index + 2}
                        aria-selected={isWhole || isChosen}
                        className="mk-table-cell"
                        data-at={at}
                        data-chosen={isChosen || undefined}
                        data-column={index}
                        data-numeric={column.numeric || undefined}
                        id={isChosen ? `${id}-cursor` : undefined}
                        key={index}
                        role="gridcell"
                        style={{ left: shift + (places.starts[index] ?? 0), width: places.widths[index] }}
                      >
                        {row?.cells[index]}
                      </span>
                    );
                  })}
                </div>
              );
            })}
          </div>
        </div>
      </div>
      <div className="mk-text-foot mk-hex-foot">
        <span aria-live="polite" className="mk-text-said">
          {said}
        </span>
      </div>
    </div>
  );
}

function Name({ column, index, places, shift }: NameProps): ReactElement {
  const { name, numeric, sort, sortBy } = column;

  return (
    <span
      aria-colindex={index + 2}
      aria-sort={sort ?? undefined}
      className="mk-table-cell"
      data-numeric={numeric || undefined}
      role="columnheader"
      style={{ left: shift + (places.starts[index] ?? 0), width: places.widths[index] }}
    >
      <button
        className="mk-column"
        onClick={sortBy}
        onKeyDown={pressOnce}
        onMouseDown={keepFocus}
        title={name}
        type="button"
      >
        <span className="mk-table-name">{name}</span>
        {sort === null ? null : <Icon name={sort === 'ascending' ? 'chevron-up' : 'chevron-down'} />}
      </button>
    </span>
  );
}
