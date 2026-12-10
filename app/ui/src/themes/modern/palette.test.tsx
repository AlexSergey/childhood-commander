import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { PaletteLineModel, PaletteModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { Palette } from './palette';

const line = (title: string, over: Partial<PaletteLineModel> = {}): PaletteLineModel => ({
  choose: () => undefined,
  chord: null,
  enabled: true,
  highlighted: false,
  key: title,
  place: [],
  title: [{ mark: false, text: title }],
  ...over,
});

const model = (over: Partial<PaletteModel> = {}): PaletteModel => ({
  close: () => undefined,
  empty: null,
  lines: [],
  onKeyDown: () => undefined,
  placeholder: 'Find a command',
  query: '',
  setQuery: () => undefined,
  ...over,
});

const show = (palette: PaletteModel): ReturnType<typeof render> =>
  render(
    <I18nProvider core={dictionary} locale="en">
      <Palette model={palette} />
    </I18nProvider>,
  );

beforeEach(() => {
  // happy-dom has no modal dialog: showModal opens it.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
  };
});

describe('Palette', () => {
  describe('negative cases', () => {
    it('a greyed line is aria-disabled (its choose runs nothing: the logic guards it)', () => {
      show(model({ lines: [line('Rename', { enabled: false })] }));

      expect(screen.getByRole('option', { name: 'Rename' })).toHaveAttribute('aria-disabled', 'true');
    });

    it('with no line it draws no listbox and says so', () => {
      show(model({ empty: 'No command matches' }));

      expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
      expect(screen.getByRole('combobox')).toHaveAttribute('aria-expanded', 'false');
      expect(screen.getByRole('status')).toHaveTextContent('No command matches');
    });

    it('Tab never leaves the field', () => {
      show(model({ lines: [line('Rename')] }));

      expect(fireEvent.keyDown(screen.getByRole('combobox'), { key: 'Tab' })).toBe(false);
    });
  });

  describe('positive cases', () => {
    it('draws a labelled dialog with a combobox and a listbox', () => {
      show(model({ lines: [line('Rename'), line('Settings…')] }));

      const dialog = screen.getByRole('dialog', { name: 'Find a command' });
      const field = within(dialog).getByRole('combobox');

      expect(within(dialog).getByRole('listbox')).toBeInTheDocument();
      expect(within(dialog).getAllByRole('option')).toHaveLength(2);
      expect(field).toHaveAttribute('aria-expanded', 'true');
      expect(field).toHaveFocus();
    });

    it('types into the field and gives the keys to the model', () => {
      const setQuery = vi.fn();
      const onKeyDown = vi.fn();

      show(model({ onKeyDown, setQuery }));
      fireEvent.change(screen.getByRole('combobox'), { target: { value: 'nf' } });
      fireEvent.keyDown(screen.getByRole('combobox'), { key: 'ArrowDown' });

      expect(setQuery).toHaveBeenCalledWith('nf');
      expect(onKeyDown).toHaveBeenCalledTimes(1);
    });

    it('marks the matched parts', () => {
      show(
        model({
          lines: [
            line('New folder', {
              title: [
                { mark: true, text: 'N' },
                { mark: false, text: 'ew ' },
                { mark: true, text: 'f' },
                { mark: false, text: 'older' },
              ],
            }),
          ],
        }),
      );

      expect(screen.getAllByText(/^[Nf]$/).map((mark) => mark.tagName)).toEqual(['MARK', 'MARK']);
    });

    it('shows the place and the chord', () => {
      show(model({ lines: [line('New folder', { chord: 'F7', place: ['File', 'New'] })] }));

      const option = screen.getByRole('option');

      expect(within(option).getByText('File')).toBeInTheDocument();
      expect(within(option).getByText('New')).toBeInTheDocument();
      expect(within(option).getByText('F7')).toBeInTheDocument();
    });

    it('aria-activedescendant follows the highlight', () => {
      const { rerender } = show(model({ lines: [line('A', { highlighted: true }), line('B')] }));
      const [first, second] = screen.getAllByRole('option');

      expect(screen.getByRole('combobox')).toHaveAttribute('aria-activedescendant', first?.id);
      expect(first).toHaveAttribute('aria-selected', 'true');

      rerender(
        <I18nProvider core={dictionary} locale="en">
          <Palette model={model({ lines: [line('A'), line('B', { highlighted: true })] })} />
        </I18nProvider>,
      );

      expect(screen.getByRole('combobox')).toHaveAttribute('aria-activedescendant', second?.id);
    });

    it('a click on an enabled line chooses it', () => {
      const choose = vi.fn();

      show(model({ lines: [line('Rename', { choose })] }));
      fireEvent.click(screen.getByRole('option'));

      expect(choose).toHaveBeenCalledTimes(1);
    });
  });
});
