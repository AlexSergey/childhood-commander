/* eslint-disable testing-library/no-node-access -- the wrapper has no role */
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, type Mock, vi } from 'vitest';

import { SearchField } from './search-field';

const draw = (value: string): ReturnType<typeof render> & { onChange: Mock; onEnter: Mock } => {
  const onChange = vi.fn();
  const onEnter = vi.fn();
  const view = render(
    <SearchField clearLabel="Clear" label="Search" onChange={onChange} onEnter={onEnter} value={value} />,
  );

  return { onChange, onEnter, ...view };
};

describe('SearchField', () => {
  describe('negative cases', () => {
    it('the clear button is not shown for an empty query', () => {
      draw('');

      expect(screen.queryByRole('button')).toBeNull();
    });

    it('Enter on the clear button clears and opens nothing', () => {
      const { onChange, onEnter } = draw('abc');
      const button = screen.getByRole('button', { name: 'Clear' });
      button.focus();
      fireEvent.keyDown(button, { key: 'Enter' });
      fireEvent.click(button);

      expect(onChange).toHaveBeenCalledWith('');
      expect(onEnter).not.toHaveBeenCalled();
    });

    it('Escape in an empty field goes through', () => {
      const { onChange } = draw('');
      const seen = vi.fn();
      window.addEventListener('keydown', seen);
      fireEvent.keyDown(screen.getByRole('searchbox'), { key: 'Escape' });
      window.removeEventListener('keydown', seen);

      expect(seen).toHaveBeenCalledTimes(1);
      expect(onChange).not.toHaveBeenCalled();
    });

    it('Escape on the clear button goes through to the window', () => {
      const { onChange, onEnter } = draw('abc');
      const seen = vi.fn();
      window.addEventListener('keydown', seen);
      fireEvent.keyDown(screen.getByRole('button', { name: 'Clear' }), { key: 'Escape' });
      window.removeEventListener('keydown', seen);

      expect(seen).toHaveBeenCalledTimes(1);
      expect(onChange).not.toHaveBeenCalled();
      expect(onEnter).not.toHaveBeenCalled();
    });

    it('the field is not marked filled while empty', () => {
      const { container } = draw('');
      expect(container.querySelector('.mk-search')?.hasAttribute('data-filled')).toBe(false);
    });
  });

  describe('positive cases', () => {
    it('typing calls onChange', () => {
      const { onChange } = draw('');
      fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'x' } });

      expect(onChange).toHaveBeenCalledWith('x');
    });

    it('Enter calls onEnter', () => {
      const { onEnter } = draw('abc');
      fireEvent.keyDown(screen.getByRole('searchbox'), { key: 'Enter' });

      expect(onEnter).toHaveBeenCalledTimes(1);
    });

    it('Escape in a non-empty field is left to the screen, untouched', () => {
      const { onChange } = draw('abc');
      const input = screen.getByRole('searchbox');
      input.focus();
      const seen = vi.fn();
      window.addEventListener('keydown', seen);
      fireEvent.keyDown(input, { key: 'Escape' });
      window.removeEventListener('keydown', seen);

      expect(seen).toHaveBeenCalledTimes(1);
      expect(seen.mock.calls[0]?.[0]).toHaveProperty('defaultPrevented', false);
      expect(onChange).not.toHaveBeenCalled();
    });

    it('the clear button is named by clearLabel and gives the focus back to the input', () => {
      const { onChange } = draw('abc');
      fireEvent.click(screen.getByRole('button', { name: 'Clear' }));

      expect(onChange).toHaveBeenCalledWith('');
      expect(document.activeElement).toBe(screen.getByRole('searchbox'));
    });

    it('a field with a query is marked filled', () => {
      const { container } = draw('abc');
      expect(container.querySelector('.mk-search')?.hasAttribute('data-filled')).toBe(true);
    });
  });
});
