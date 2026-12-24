import { fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { TableColumnModel, TableModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { withLayout } from '../../test/layout';
import { Table } from './table';

const columnOf = (name: string, over: Partial<TableColumnModel> = {}): TableColumnModel => ({
  name,
  numeric: false,
  sort: null,
  sortBy: vi.fn(),
  width: 10,
  ...over,
});

const modelOf = (over: Partial<TableModel> = {}): TableModel => ({
  all: false,
  columns: [columnOf('Name'), columnOf('Price', { numeric: true })],
  cursor: { at: 0, column: 0 },
  label: 'Table of a.csv',
  moves: 1,
  point: vi.fn(),
  rowAt: (at) => ({ cells: [`name ${String(at)}`, String(at)], marked: false, number: at + 1 }),
  said: null,
  showRows: vi.fn(),
  top: 0,
  total: 3,
  ...over,
});

const drawn = (model: TableModel): { readonly draw: (next: TableModel) => void } => {
  const { rerender } = render(<Table model={model} />, {
    wrapper: ({ children }) => (
      <I18nProvider core={dictionary} locale="en">
        {children}
      </I18nProvider>
    ),
  });

  return {
    draw: (next): void => {
      rerender(<Table model={next} />);
    },
  };
};

const grid = (): HTMLElement => screen.getByRole('grid', { name: 'Table of a.csv' });
const names = (): readonly (null | string)[] =>
  within(grid())
    .getAllByRole('columnheader')
    .map(({ textContent }) => textContent);
/** The rows drawn below the names, by their number in the table. */
const places = (): readonly number[] =>
  within(grid())
    .getAllByRole('row')
    .slice(1)
    .map((row) => Number(row.getAttribute('aria-rowindex')) - 2);

describe('Table', () => {
  let restore = (): void => undefined;

  beforeEach(() => {
    // The names and ten rows; the numbers and some 340 px beside them.
    restore = withLayout({ height: 264, width: 400 });
  });

  afterEach(() => {
    restore();
  });

  describe('negative cases', () => {
    it('a cell with markup is drawn as text', () => {
      const markup = '<img src=x onerror=alert(1)>';

      drawn(
        modelOf({
          columns: [columnOf(markup)],
          rowAt: () => ({ cells: [markup], marked: false, number: 1 }),
          total: 1,
        }),
      );

      expect(screen.getByRole('gridcell')).toHaveTextContent(markup);
      expect(screen.getByRole('button')).toHaveTextContent(markup);
      expect(screen.queryByRole('img')).not.toBeInTheDocument();
    });

    it('draws only the columns in view', () => {
      const columns = Array.from({ length: 1_000 }, (_, index) => columnOf(`c${String(index)}`));
      drawn(modelOf({ columns }));

      expect(grid()).toHaveAttribute('aria-colcount', '1001');
      expect(names()).toEqual(['Row', 'c0', 'c1', 'c2', 'c3']);

      grid().scrollLeft = 120 * 500;
      fireEvent.scroll(grid());

      expect(names()).toEqual(['Row', 'c499', 'c500', 'c501', 'c502', 'c503']);
    });

    it('draws only the rows in view, and a few about them', () => {
      const model = modelOf({ total: 1_000_000 });
      drawn(model);

      expect(grid()).toHaveAttribute('aria-rowcount', '1000001');
      expect(places()).toEqual(Array.from({ length: 18 }, (_, at) => at));
      expect(model.showRows).toHaveBeenLastCalledWith(0, 10);

      grid().scrollTop = 24 * 999_990;
      fireEvent.scroll(grid());

      expect(places()).toEqual(Array.from({ length: 18 }, (_, at) => 999_982 + at));
      expect(model.showRows).toHaveBeenLastCalledWith(999_990, 10);
    });

    it('a row that is not held is drawn empty', () => {
      drawn(modelOf({ rowAt: () => null, total: 1 }));

      expect(screen.getAllByRole('gridcell').map(({ textContent }) => textContent)).toEqual(['', '']);
    });

    it('an empty table has no active cell', () => {
      drawn(modelOf({ cursor: null, total: 0 }));

      expect(grid()).not.toHaveAttribute('aria-activedescendant');
      expect(screen.queryByRole('gridcell')).not.toBeInTheDocument();
    });

    it('as it is drawn it stays at its top, though the cursor is elsewhere', () => {
      drawn(modelOf({ cursor: { at: 0, column: 0 }, moves: 9, top: 500, total: 1_000 }));

      expect(grid().scrollTop).toBe(24 * 500);
      expect(grid()).not.toHaveAttribute('aria-activedescendant');
    });
  });

  describe('positive cases', () => {
    it('says the sort of a column, whose name sorts by it', () => {
      const sorted = columnOf('Price', { numeric: true, sort: 'descending' });
      drawn(modelOf({ columns: [columnOf('Name'), sorted] }));

      expect(screen.getByRole('columnheader', { name: 'Price' })).toHaveAttribute('aria-sort', 'descending');
      expect(screen.getByRole('columnheader', { name: 'Name' })).not.toHaveAttribute('aria-sort');
      fireEvent.click(screen.getByRole('button', { name: 'Price' }));

      expect(sorted.sortBy).toHaveBeenCalledOnce();
    });

    it('a press chooses a cell, one on the number the whole row', () => {
      const model = modelOf();
      drawn(model);

      fireEvent.mouseDown(screen.getByRole('gridcell', { name: 'name 1' }));
      fireEvent.mouseDown(screen.getByRole('rowheader', { name: '3' }));
      fireEvent.mouseDown(screen.getByRole('gridcell', { name: 'name 2' }), { button: 2 });

      expect(vi.mocked(model.point).mock.calls).toEqual([
        [1, 0],
        [2, null],
      ]);
    });

    it('the chosen cell, the chosen row and all of it are selected', () => {
      const { draw } = drawn(modelOf({ cursor: { at: 1, column: 1 } }));
      const selected = (): readonly (null | string)[] =>
        screen.getAllByRole('gridcell', { selected: true }).map(({ textContent }) => textContent);

      expect(selected()).toEqual(['1']);
      expect(screen.getByRole('gridcell', { selected: true })).toHaveAttribute(
        'id',
        grid().getAttribute('aria-activedescendant'),
      );
      draw(modelOf({ cursor: { at: 1, column: null } }));
      expect(selected()).toEqual(['name 1', '1']);
      draw(modelOf({ all: true }));

      expect(selected()).toHaveLength(6);
    });

    it('the cursor is brought into sight each time it moves, both ways', () => {
      const columns = Array.from({ length: 100 }, (_, index) => columnOf(`c${String(index)}`));
      const { draw } = drawn(modelOf({ columns, total: 1_000 }));

      draw(modelOf({ columns, cursor: { at: 500, column: 50 }, moves: 2, total: 1_000 }));

      expect(grid().scrollTop).toBe(24 * 491);
      expect(grid().scrollLeft).toBeGreaterThan(120 * 47);
      expect(grid()).toHaveAttribute('aria-activedescendant');
      grid().scrollTop = 0;
      fireEvent.scroll(grid());
      draw(modelOf({ columns, cursor: { at: 500, column: null }, moves: 3, total: 1_000 }));

      expect(grid().scrollTop).toBe(24 * 491);
      expect(grid().scrollLeft).toBe(0);
    });

    it('says what came of a copy', () => {
      drawn(modelOf({ said: 'Copied' }));

      expect(screen.getByText('Copied')).toHaveAttribute('aria-live', 'polite');
    });
  });
});
