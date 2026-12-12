/* eslint-disable testing-library/no-node-access -- the arrow is hidden from assistive technology: the tests read the DOM */
import { createEvent, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ColumnModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { ColumnHeaders } from './column-headers';

const columnsSortedBy = (id: ColumnModel['id'], direction: ColumnModel['sorted']): readonly ColumnModel[] =>
  (
    [
      ['name', 'Name'],
      ['extension', 'Ext'],
      ['size', 'Size'],
      ['modified', 'Modified'],
    ] as const
  ).map(([key, label]) => ({ id: key, label, sort: vi.fn(), sorted: key === id ? direction : null }));

const show = (columns: readonly ColumnModel[]): void => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <ColumnHeaders columns={columns} />
    </I18nProvider>,
  );
};

describe('ColumnHeaders', () => {
  describe('negative cases', () => {
    it('only the sorted column carries aria-sort', () => {
      show(columnsSortedBy('size', 'descending'));

      expect(screen.getAllByRole('columnheader').map((header) => header.getAttribute('aria-sort'))).toEqual([
        null,
        null,
        'descending',
        null,
      ]);
    });

    it('the arrow is hidden from a screen reader', () => {
      show(columnsSortedBy('name', 'ascending'));
      const arrows = document.querySelectorAll('svg');

      expect(arrows).toHaveLength(1);
      expect(arrows[0]).toHaveAttribute('aria-hidden', 'true');
      expect(screen.getByRole('columnheader', { name: 'Name' })).toContainElement(arrows[0] ?? null);
    });

    it('a click does not take the focus', () => {
      show(columnsSortedBy('name', 'ascending'));
      const size = screen.getByRole('button', { name: 'Size' });
      const press = createEvent.mouseDown(size);

      fireEvent(size, press);

      expect(press.defaultPrevented).toBe(true);
    });

    it('a repeated Enter does not press the header, the first one does', () => {
      show(columnsSortedBy('name', 'ascending'));
      const size = screen.getByRole('button', { name: 'Size' });

      expect(fireEvent.keyDown(size, { key: 'Enter', repeat: true })).toBe(false);
      expect(fireEvent.keyDown(size, { key: 'Enter' })).toBe(true);
    });
  });

  describe('positive cases', () => {
    it('each header is a button named by its column', () => {
      show(columnsSortedBy('name', 'ascending'));
      const table = screen.getByRole('table', { name: 'Column headers' });

      expect(
        within(within(table).getByRole('row'))
          .getAllByRole('columnheader')
          .map((header) => within(header).getByRole('button').textContent),
      ).toEqual(['Name', 'Ext', 'Size', 'Modified']);
    });

    it('a click sorts by the column', () => {
      const columns = columnsSortedBy('name', 'ascending');
      show(columns);

      fireEvent.click(screen.getByRole('button', { name: 'Modified' }));

      expect(columns.map((column) => vi.mocked(column.sort).mock.calls.length)).toEqual([0, 0, 0, 1]);
    });

    it('the arrow points up for ascending and down for descending', () => {
      show(columnsSortedBy('name', 'ascending'));
      show(columnsSortedBy('name', 'descending'));

      expect(Array.from(document.querySelectorAll('svg path'), (path) => path.getAttribute('d'))).toEqual([
        'M4 10l4-4 4 4',
        'M4 6l4 4 4-4',
      ]);
    });
  });
});
