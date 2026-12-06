import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { SettingRowModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { SettingsSheet } from './settings-sheet';

const choice = (
  options: readonly string[],
  choose: (value: string) => void = vi.fn(),
  problem: null | string = null,
): SettingRowModel => ({
  control: {
    choose,
    kind: 'choice',
    options: options.map((value) => ({ label: `Option ${value}`, value })),
    value: options[0] ?? '',
  },
  key: 'core.ui.locale',
  label: 'Language',
  problem,
});

const toggle = (set: (value: boolean) => void = vi.fn(), value = false): SettingRowModel => ({
  control: { kind: 'toggle', set, value },
  key: 'demo.flag',
  label: 'Demo flag',
  problem: null,
});

const show = (rows: readonly SettingRowModel[], onClose: () => void = vi.fn()): void => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <SettingsSheet onClose={onClose} rows={rows} title="Settings" />
    </I18nProvider>,
  );
};

beforeEach(() => {
  // happy-dom has no modal dialog: showModal opens it.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
  };
});

describe('the settings sheet of the modern kit', () => {
  describe('negative cases', () => {
    it('an empty sheet still has its title and close button', () => {
      show([]);

      const dialog = screen.getByRole('dialog', { name: 'Settings' });

      expect(within(dialog).getByRole('heading', { name: 'Settings' })).toBeInTheDocument();
      expect(within(dialog).getByRole('button', { name: 'Close' })).toBeInTheDocument();
      expect(within(dialog).queryByRole('listitem')).not.toBeInTheDocument();
    });

    it('a choice of more than three options is a select, not a segmented control', () => {
      show([choice(['a', 'b', 'c', 'd'])]);

      expect(screen.getByRole('combobox', { name: 'Language' })).toBeInTheDocument();
      expect(screen.queryByRole('radiogroup')).not.toBeInTheDocument();
    });

    it('no problem line without a problem', () => {
      show([choice(['a', 'b']), toggle()]);

      // eslint-disable-next-line testing-library/no-node-access -- a problem line has no role to query
      expect(document.querySelector('.mk-setting-problem')).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('draws a row per setting with its label and control', () => {
      show([choice(['a', 'b']), toggle(), choice(['a', 'b', 'c', 'd'])]);

      expect(screen.getAllByRole('listitem')).toHaveLength(3);
      expect(screen.getByRole('radiogroup', { name: 'Language' })).toBeInTheDocument();
      expect(screen.getByRole('switch', { name: 'Demo flag' })).toHaveAttribute('aria-checked', 'false');
      expect(screen.getByRole('radio', { name: 'Option a' })).toHaveAttribute('aria-checked', 'true');
      expect(screen.getByRole('radio', { name: 'Option b' })).toHaveAttribute('aria-checked', 'false');
    });

    it('the segmented control chooses on click and on arrow keys', () => {
      const choose = vi.fn();
      show([choice(['a', 'b', 'c'], choose)]);

      fireEvent.click(screen.getByRole('radio', { name: 'Option b' }));
      fireEvent.keyDown(screen.getByRole('radio', { name: 'Option a' }), { key: 'ArrowRight' });
      fireEvent.keyDown(screen.getByRole('radio', { name: 'Option a' }), { key: 'ArrowLeft' });
      fireEvent.keyDown(screen.getByRole('radio', { name: 'Option a' }), { key: 'x' });

      expect(choose.mock.calls).toEqual([['b'], ['b'], ['c']]);
      expect(screen.getByRole('radio', { name: 'Option c' })).toHaveFocus();
    });

    it('a select chooses the option picked', () => {
      const choose = vi.fn();
      show([choice(['a', 'b', 'c', 'd'], choose)]);

      fireEvent.change(screen.getByRole('combobox', { name: 'Language' }), { target: { value: 'd' } });

      expect(choose).toHaveBeenCalledExactlyOnceWith('d');
    });

    it('the switch sets the opposite value', () => {
      const set = vi.fn();
      show([toggle(set, true)]);

      fireEvent.click(screen.getByRole('switch', { name: 'Demo flag' }));

      expect(set).toHaveBeenCalledExactlyOnceWith(false);
    });

    it('Escape calls onClose once', () => {
      const onClose = vi.fn();
      show([], onClose);

      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });

      expect(onClose).toHaveBeenCalledOnce();
    });

    it('the cancel event of the dialog calls onClose and is prevented', () => {
      const onClose = vi.fn();
      show([], onClose);

      const notPrevented = fireEvent(screen.getByRole('dialog'), new Event('cancel', { cancelable: true }));

      expect(notPrevented).toBe(false);
      expect(onClose).toHaveBeenCalledOnce();
    });

    it('the close button calls onClose', () => {
      const onClose = vi.fn();
      show([], onClose);

      fireEvent.click(screen.getByRole('button', { name: 'Close' }));

      expect(onClose).toHaveBeenCalledOnce();
    });

    it('the problem line shows its text and describes the control', () => {
      show([choice(['a', 'b'], vi.fn(), 'The stored value has the wrong type')]);

      expect(screen.getByText('The stored value has the wrong type')).toBeInTheDocument();
      expect(screen.getByRole('radiogroup')).toHaveAccessibleDescription('The stored value has the wrong type');
    });
  });
});
