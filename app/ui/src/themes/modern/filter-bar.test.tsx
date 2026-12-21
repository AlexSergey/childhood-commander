import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { FilterBarModel } from '../../logic/models';

import { FilterBar } from './filter-bar';

const model = (over: Partial<FilterBarModel> = {}): FilterBarModel => ({
  clear: vi.fn(),
  clearLabel: 'Clear the filter',
  clearMask: vi.fn(),
  fieldLabel: 'Quick filter',
  leftOut: null,
  mask: null,
  onKeyDown: vi.fn(),
  setText: vi.fn(),
  text: '',
  ...over,
});

describe('FilterBar', () => {
  describe('negative cases', () => {
    it('shows no chip and no count while nothing is left out', () => {
      render(<FilterBar model={model()} />);

      expect(screen.getAllByRole('button')).toHaveLength(1);
      expect(screen.queryByText(/not shown/)).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('names the field, the chip and the buttons', () => {
      const shown = model({ leftOut: '3 not shown', mask: '*.md', text: 'rep' });
      render(<FilterBar model={shown} />);

      const field = screen.getByRole('searchbox', { name: 'Quick filter' });
      expect(field).toHaveValue('rep');
      expect(field).toHaveAttribute('data-filter-field');
      expect(screen.getByText('3 not shown')).toBeInTheDocument();
      fireEvent.click(screen.getByRole('button', { name: 'Clear the filter *.md' }));
      expect(shown.clearMask).toHaveBeenCalledOnce();
      fireEvent.click(screen.getByRole('button', { name: 'Clear the filter' }));
      expect(shown.clear).toHaveBeenCalledOnce();
    });

    it('passes what is typed and the keys to the model', () => {
      const shown = model();
      render(<FilterBar model={shown} />);
      const field = screen.getByRole('searchbox', { name: 'Quick filter' });

      fireEvent.change(field, { target: { value: 'a' } });
      fireEvent.keyDown(field, { key: 'ArrowDown' });

      expect(shown.setText).toHaveBeenCalledWith('a');
      expect(shown.onKeyDown).toHaveBeenCalledWith(expect.objectContaining({ key: 'ArrowDown' }));
    });
  });
});
