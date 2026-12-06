import { render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { SettingRowModel } from '../../logic/models';

import { SettingsRow } from './settings-row';

const choice = (count: number, problem: null | string = null): SettingRowModel => ({
  control: {
    choose: vi.fn(),
    disabled: false,
    kind: 'choice',
    options: Array.from({ length: count }, (_, index) => ({ label: `Option ${index}`, value: `${index}` })),
    value: '0',
  },
  description: [{ mark: false, text: 'How the window looks' }],
  key: 'core.ui.theme',
  label: [{ mark: false, text: 'Theme' }],
  problem,
});

const toggle: SettingRowModel = {
  control: { disabled: false, kind: 'toggle', set: vi.fn(), value: false },
  description: [{ mark: false, text: 'A flag of the demo' }],
  key: 'demo.flag',
  label: [{ mark: false, text: 'Demo flag' }],
  problem: null,
};

const describedBy = (element: HTMLElement): readonly string[] =>
  (element.getAttribute('aria-describedby') ?? '').split(' ').filter((id) => id !== '');

const textOf = (id: string): null | string =>
  // eslint-disable-next-line testing-library/no-node-access -- an aria-describedby id names the element to read
  document.getElementById(id)?.textContent ?? null;

describe('SettingsRow', () => {
  describe('negative cases', () => {
    it('a problem is tied to the control by aria-describedby', () => {
      const { unmount } = render(<SettingsRow row={choice(3)} />);

      expect(describedBy(screen.getByRole('radiogroup', { name: 'Theme' })).map(textOf)).toEqual([
        'How the window looks',
      ]);
      unmount();

      render(<SettingsRow row={choice(3, 'The stored value is unknown')} />);

      expect(describedBy(screen.getByRole('radiogroup', { name: 'Theme' })).map(textOf)).toEqual([
        'How the window looks',
        'The stored value is unknown',
      ]);
    });
  });

  describe('positive cases', () => {
    it('a choice of three is segmented', () => {
      render(<SettingsRow row={choice(3)} />);

      expect(screen.getByRole('radiogroup', { name: 'Theme' })).toBeInTheDocument();
      expect(screen.getAllByRole('radio')).toHaveLength(3);
    });

    it('a choice of four is a select', () => {
      render(<SettingsRow row={choice(4)} />);

      expect(screen.getByRole('combobox', { name: 'Theme' })).toBeInTheDocument();
    });

    it('a toggle is a switch', () => {
      render(<SettingsRow row={toggle} />);

      expect(screen.getByRole('switch', { name: 'Demo flag' })).toBeInTheDocument();
    });

    it('the description describes the control', () => {
      render(<SettingsRow row={toggle} />);

      expect(screen.getByRole('switch', { name: 'Demo flag' })).toHaveAccessibleDescription('A flag of the demo');
      expect(screen.getByRole('group', { name: 'Demo flag' })).toHaveAttribute('data-setting', 'demo.flag');
    });
  });
});
