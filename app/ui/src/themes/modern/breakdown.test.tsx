import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { BreakdownLineModel, BreakdownModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { modernKit } from './index';

const { Breakdown } = modernKit;

const line = (over: Partial<BreakdownLineModel>): BreakdownLineModel => ({
  folder: false,
  highlighted: false,
  line: 0,
  name: 'big.bin',
  open: null,
  press: vi.fn(),
  share: '40%',
  shareValue: 400,
  size: '400 bytes',
  ...over,
});

const model = (over: Partial<BreakdownModel> = {}): BreakdownModel => ({
  back: null,
  close: vi.fn(),
  focusKey: {},
  lines: [
    line({
      folder: true,
      highlighted: true,
      line: 1,
      name: 'inner',
      open: vi.fn(),
      share: '60%',
      shareValue: 600,
      size: '600 bytes',
    }),
    line({}),
  ],
  note: null,
  others: null,
  title: 'Where the space goes in “docs”',
  total: '1 kB in all',
  ...over,
});

const show = (breakdown: BreakdownModel): ((next: BreakdownModel) => void) => {
  const { rerender } = render(
    <I18nProvider core={dictionary} locale="en">
      <Breakdown model={breakdown} />
    </I18nProvider>,
  );

  return (next): void => {
    rerender(
      <I18nProvider core={dictionary} locale="en">
        <Breakdown model={next} />
      </I18nProvider>,
    );
  };
};

describe('Breakdown', () => {
  describe('negative cases', () => {
    it("a file's line opens nothing on a click", () => {
      const open = vi.fn();
      show(model({ lines: [line({ open: null }), line({ folder: true, name: 'inner', open })] }));

      fireEvent.click(screen.getByRole('option', { name: /big\.bin/u }));

      expect(open).not.toHaveBeenCalled();
    });

    it('a single click on a folder line highlights it and does not go into it', () => {
      const open = vi.fn();
      const press = vi.fn();
      show(model({ lines: [line({ folder: true, name: 'inner', open, press })] }));

      fireEvent.click(screen.getByRole('option', { name: /inner/u }));

      expect([open, press].map((fn) => fn.mock.calls.length)).toEqual([0, 1]);
    });

    it('no note is drawn for a folder with lines', () => {
      show(model());

      expect(screen.queryByText('This folder is empty.')).not.toBeInTheDocument();
    });

    it('the first folder has no Back button', () => {
      show(model());

      expect(screen.queryByRole('button', { name: 'Back' })).not.toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Close' })).toBeInTheDocument();
    });

    it('the others line is not an option', () => {
      show(model({ others: { name: '2 smaller items', share: '1%', shareValue: 10, size: '5 bytes' } }));

      expect(screen.getAllByRole('option')).toHaveLength(2);
      expect(screen.getByText('2 smaller items')).toBeInTheDocument();
    });
  });

  describe('positive cases', () => {
    it('draws the title, the total and the lines with their bars', () => {
      show(model());

      const region = screen.getByRole('region', { name: 'Where the space goes' });
      expect(within(region).getByText('Where the space goes in “docs”')).toBeInTheDocument();
      expect(within(region).getByText('1 kB in all')).toBeInTheDocument();
      const options = within(region).getAllByRole('option');
      expect(options.map((option) => option.textContent)).toEqual(['inner600 bytes60%', 'big.bin400 bytes40%']);
      expect(options[0]).toHaveAttribute('aria-selected', 'true');
      expect(options[1]).toHaveAttribute('aria-selected', 'false');
      // eslint-disable-next-line testing-library/no-node-access -- the bar has no role
      expect(options[0]?.querySelector('.mk-breakdown-bar')).toHaveStyle({ width: '60%' });
    });

    it('the list takes the focus', () => {
      show(model());

      expect(screen.getByRole('listbox')).toHaveFocus();
    });

    it('a double click on a folder line goes into it, Back and Close run theirs', () => {
      const open = vi.fn();
      const back = vi.fn();
      const close = vi.fn();
      show(model({ back, close, lines: [line({ folder: true, name: 'inner', open })] }));

      fireEvent.doubleClick(screen.getByRole('option', { name: /inner/u }));
      fireEvent.click(screen.getByRole('button', { name: 'Back' }));
      fireEvent.click(screen.getByRole('button', { name: 'Close' }));

      expect([open, back, close].map((fn) => fn.mock.calls.length)).toEqual([1, 1, 1]);
    });

    it('a click anywhere in it gives the list the focus back', () => {
      show(model());
      const title = screen.getByText('Where the space goes in “docs”');
      screen.getByRole('button', { name: 'Close' }).focus();

      fireEvent.click(title);

      expect(screen.getByRole('listbox')).toHaveFocus();
    });

    it('a new view gives the list the focus back', () => {
      const rerender = show(model());
      screen.getByRole('button', { name: 'Close' }).focus();

      rerender(model({ focusKey: {} }));

      expect(screen.getByRole('listbox')).toHaveFocus();
    });

    it("an empty or unreadable folder shows the core's note", () => {
      show(model({ lines: [], note: 'This folder could not be read.' }));

      expect(screen.getByText('This folder could not be read.')).toBeInTheDocument();
    });
  });
});
