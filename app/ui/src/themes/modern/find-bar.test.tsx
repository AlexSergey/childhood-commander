import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { FindBarModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { FindBar } from './find-bar';

const searchOf = (): NonNullable<FindBarModel['search']> => ({
  next: vi.fn(),
  previous: vi.fn(),
  switches: [
    { id: 'regex', label: 'Regular expression', on: false, toggle: vi.fn() },
    { id: 'match-case', label: 'Match case', on: true, toggle: vi.fn() },
  ],
});

const modelOf = (over: Partial<FindBarModel> = {}): FindBarModel => ({
  close: vi.fn(),
  label: 'Find',
  onFocus: () => vi.fn(),
  onKeyDown: vi.fn(),
  search: searchOf(),
  setText: vi.fn(),
  state: null,
  text: 'needle',
  ...over,
});

const show = (model: FindBarModel): ReturnType<typeof render> =>
  render(<FindBar model={model} />, {
    wrapper: ({ children }) => (
      <I18nProvider core={dictionary} locale="en">
        {children}
      </I18nProvider>
    ),
  });

const button = (name: string): HTMLElement => screen.getByRole('button', { name });

describe('FindBar', () => {
  describe('negative cases', () => {
    it('takes no more than 1 024 characters', () => {
      show(modelOf());

      expect(screen.getByRole('searchbox', { name: 'Find' })).toHaveAttribute('maxlength', '1024');
    });

    it('how far the search is, is not said aloud', () => {
      const { rerender } = show(modelOf({ state: { isPassing: true, text: 'Searching… 12%' } }));
      expect(screen.getByRole('status')).toHaveAttribute('aria-live', 'off');

      rerender(<FindBar model={modelOf({ state: { isPassing: false, text: 'Not found' } })} />);

      expect(screen.getByRole('status')).toHaveAttribute('aria-live', 'polite');
      expect(screen.getByRole('status')).toHaveTextContent('Not found');
    });

    it('a press on a button leaves the focus in the field', () => {
      show(modelOf());

      expect(fireEvent.mouseDown(button('Next'))).toBe(false);
      expect(fireEvent.mouseDown(button('Match case'))).toBe(false);
      expect(fireEvent.mouseDown(screen.getByRole('searchbox'))).toBe(true);
    });

    it('a refusal of a place is said and the field stays', () => {
      const state = { isPassing: false, text: 'Type a line.' };

      show(modelOf({ label: 'Line, part or offset', search: null, state, text: '1e3' }));

      expect(screen.getByRole('status')).toHaveTextContent('Type a line.');
      expect(screen.getByRole('status')).toHaveAttribute('aria-live', 'polite');
      expect(screen.getByRole('searchbox', { name: 'Line, part or offset' })).toHaveValue('1e3');
    });

    it('a field that goes to a place has nothing of a search beside it', () => {
      show(modelOf({ label: 'Line, part or offset', search: null }));

      expect(screen.getAllByRole('button').map((each) => each.getAttribute('aria-label'))).toEqual(['Close']);
      expect(screen.getByRole('search', { name: 'Line, part or offset' })).toBeInTheDocument();
    });
  });

  describe('positive cases', () => {
    it('gives each press to the model', () => {
      const model = modelOf();
      show(model);

      fireEvent.click(button('Next'));
      fireEvent.click(button('Previous'));
      fireEvent.click(button('Close'));
      fireEvent.click(button('Regular expression'));
      fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'a' } });
      fireEvent.keyDown(screen.getByRole('searchbox'), { key: 'Enter' });

      expect(model.search?.next).toHaveBeenCalledOnce();
      expect(model.search?.previous).toHaveBeenCalledOnce();
      expect(model.close).toHaveBeenCalledOnce();
      expect(model.search?.switches[0]?.toggle).toHaveBeenCalledOnce();
      expect(model.setText).toHaveBeenCalledExactlyOnceWith('a');
      expect(model.onKeyDown).toHaveBeenCalledOnce();
    });

    it('a switch says whether it is on', () => {
      show(modelOf());

      expect(button('Regular expression')).toHaveAttribute('aria-pressed', 'false');
      expect(button('Match case')).toHaveAttribute('aria-pressed', 'true');
    });

    it('takes the focus and selects its text when it is asked to', () => {
      let focus = (): void => undefined;
      show(
        modelOf({
          onFocus: (asked) => {
            focus = asked;

            return vi.fn();
          },
        }),
      );

      focus();

      const field = screen.getByRole<HTMLInputElement>('searchbox');
      expect(field).toHaveFocus();
      expect([field.selectionStart, field.selectionEnd]).toEqual([0, 6]);
    });
  });
});
