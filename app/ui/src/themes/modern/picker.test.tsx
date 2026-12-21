import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { PickerEditsModel, PickerModel, PickerRowModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { modernKit } from './index';

const { Picker } = modernKit;

const row = (over: Partial<PickerRowModel>): PickerRowModel => ({
  current: false,
  detail: null,
  highlighted: false,
  id: 1,
  label: 'Home',
  letter: 'h',
  state: 'here',
  stateText: null,
  ...over,
});

const model = (over: Partial<PickerModel> = {}): PickerModel => ({
  close: vi.fn(),
  edits: null,
  empty: null,
  pick: vi.fn(),
  placeholder: 'Type to filter',
  rows: [row({ current: true, detail: '~', highlighted: true }), row({ id: 2, label: 'Documents', letter: 'd' })],
  title: 'Places',
  typed: '',
  ...over,
});

const HINT = '⌘R rename · ⌘⌫ remove · ⌃⌘ letter · ⌥⌘↑↓ move · ⇧⌘N new group';

const editing = (over: Partial<PickerEditsModel> = {}): PickerEditsModel => ({
  drop: vi.fn(),
  hint: HINT,
  menu: vi.fn(),
  ...over,
});

const show = (picker: PickerModel): void => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <Picker model={picker} />
    </I18nProvider>,
  );
};

describe('Picker', () => {
  describe('negative cases', () => {
    it('a missing row is greyed and says why', () => {
      show(
        model({
          rows: [row({ id: 3, label: 'Documents', letter: 'd', state: 'missing', stateText: 'Not there now' })],
        }),
      );

      const option = screen.getByRole('option', { name: /Documents/u });

      expect(option).toHaveAttribute('aria-disabled', 'true');
      expect(option).toHaveAttribute('data-state', 'missing');
      expect(within(option).getByText('Not there now')).toBeInTheDocument();
    });

    it('a disk not connected is greyed and says why', () => {
      show(
        model({
          rows: [
            row({ id: 4, label: 'Stick', letter: 'b', state: 'zone-absent', stateText: 'Its disk is not connected' }),
          ],
        }),
      );

      const option = screen.getByRole('option', { name: /Stick/u });

      expect(option).toHaveAttribute('aria-disabled', 'true');
      expect(within(option).getByText('Its disk is not connected')).toBeInTheDocument();
    });

    it('the title is one text: the list is named by it, not by a copy', () => {
      show(model());

      const list = screen.getByRole('listbox', { name: 'Places' });

      expect(list).not.toHaveAttribute('aria-label');
      expect(list).toHaveAttribute('aria-labelledby', screen.getByRole('heading', { name: 'Places' }).id);
    });

    it('an empty list says so and has no option', () => {
      show(model({ empty: 'Nothing here', rows: [] }));

      expect(screen.getByText('Nothing here')).toBeInTheDocument();
      expect(screen.queryAllByRole('option')).toHaveLength(0);
    });

    it('a row that is here is not greyed and has no state', () => {
      show(model());

      expect(screen.getByRole('option', { name: /Home/u })).not.toHaveAttribute('aria-disabled', 'true');
    });

    it('a list that is not edited has no hint, no drag and no menu of its own', () => {
      show(model());

      expect(screen.queryByText(HINT)).not.toBeInTheDocument();
      const option = screen.getByRole('option', { name: /Home/u });
      expect(option).not.toHaveAttribute('draggable', 'true');
      expect(fireEvent.contextMenu(option)).toBe(true);
    });
  });

  describe('positive cases', () => {
    it('the rows show letter, label and detail', () => {
      show(model());

      const option = screen.getByRole('option', { name: /Home/u });

      expect(within(option).getByText('h')).toBeInTheDocument();
      expect(within(option).getByText('Home')).toBeInTheDocument();
      expect(within(option).getByText('~')).toBeInTheDocument();
    });

    it('the list is labelled by the title', () => {
      show(model());

      expect(screen.getByRole('listbox', { name: 'Places' })).toBeInTheDocument();
    });

    it('the title is shown above the list, a group entered in it', () => {
      show(model({ title: 'Favourites › Projects' }));

      expect(screen.getByRole('heading', { name: 'Favourites › Projects' })).toBeInTheDocument();
    });

    it('the current row is marked and the highlighted one is selected', () => {
      show(model());

      expect(screen.getByRole('option', { name: /Home/u })).toHaveAttribute('data-current');
      expect(screen.getByRole('option', { name: /Home/u })).toHaveAttribute('aria-selected', 'true');
      expect(screen.getByRole('option', { name: /Documents/u })).not.toHaveAttribute('data-current');
      expect(screen.getByRole('option', { name: /Documents/u })).toHaveAttribute('aria-selected', 'false');
    });

    it('shows the typed text, or the placeholder when nothing is typed', () => {
      show(model());

      expect(screen.getByText('Type to filter')).toBeInTheDocument();
    });

    it('shows what is typed in place of the placeholder', () => {
      show(model({ typed: 'doc' }));

      expect(screen.getByText('doc')).toBeInTheDocument();
      expect(screen.queryByText('Type to filter')).not.toBeInTheDocument();
    });

    it('an edited list shows its hint under the rows', () => {
      show(model({ edits: editing() }));

      expect(screen.getByText(HINT)).toBeInTheDocument();
      expect(screen.getByRole('option', { name: /Home/u })).toHaveAttribute('draggable', 'true');
    });

    it("a right-click on a row asks its menu at the pointer's place", () => {
      const menu = vi.fn();
      show(model({ edits: editing({ menu }) }));

      fireEvent.contextMenu(screen.getByRole('option', { name: /Documents/u }), { clientX: 7, clientY: 8 });

      expect(menu).toHaveBeenCalledExactlyOnceWith(2, { x: 7, y: 8 });
    });

    it('a row dropped on another names both', () => {
      const drop = vi.fn();
      show(model({ edits: editing({ drop }) }));

      fireEvent.dragStart(screen.getByRole('option', { name: /Home/u }), { dataTransfer: { effectAllowed: '' } });
      fireEvent.dragOver(screen.getByRole('option', { name: /Documents/u }));
      fireEvent.drop(screen.getByRole('option', { name: /Documents/u }));

      expect(drop).toHaveBeenCalledExactlyOnceWith(1, 2);
    });

    it('a click on a row picks it', () => {
      const pick = vi.fn();
      show(model({ pick }));

      fireEvent.click(screen.getByRole('option', { name: /Documents/u }));

      expect(pick).toHaveBeenCalledExactlyOnceWith(2);
    });
  });
});
