import { act, renderHook, type RenderHookResult, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { FilterView, KeyBinding } from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';
import type { FilterBarModel } from './models';

import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { breakdownView, FOLDER_ENTRY, leftPanel, pickerView, snapshot } from '../test/fixtures';
import { useFilter } from './use-filter';

const answers = { filter: (): null => null, moveCursor: (): null => null, openEntry: (): null => null };

const filtered = (filter: FilterView): typeof snapshot => ({ ...snapshot, left: { ...leftPanel, filter } });

const run = (key: string, ...modifiers: KeyBinding['chord']['modifiers']): KeyBinding => ({
  chord: { key, modifiers },
  command: { action: 'file-operations.trash', kind: 'run-action' },
});

/** File commands on keys of the menu, and on keys that are a text's. */
const KEYMAP: KeyBinding[] = [
  run('F8'),
  run('Backspace', 'option', 'command'),
  { chord: { key: 'F9', modifiers: ['command'] }, command: { command: 1, kind: 'run-user-command' } },
  run('Delete'),
  run('Delete', 'shift'),
  run('x'),
  run('x', 'command'),
  run('z', 'shift', 'command'),
];

const OPEN: FilterView = { leftOut: 0, mask: null, quick: null };

const key = (name: string, over: KeyboardEventInit = {}): KeyboardEvent =>
  new KeyboardEvent('keydown', { cancelable: true, key: name, ...over });

// The left panel's section with the filter's field, as a kit draws it; removed after each test.
const attached: HTMLElement[] = [];

const panelWithField = (): HTMLInputElement => {
  const section = document.createElement('section');
  const field = document.createElement('input');

  section.dataset.panel = 'left';
  field.dataset.filterField = '';
  section.append(field);
  document.body.append(section);
  attached.push(section);

  return field;
};

afterEach(() => {
  for (const element of attached.splice(0)) {
    element.remove();
  }
});

const render = (
  asked: boolean,
  filter: FilterView = OPEN,
  onClosed = vi.fn(),
  keymap: KeyBinding[] = snapshot.keymap,
): RenderHookResult<FilterBarModel | null, { isAsked: boolean }> =>
  renderHook(({ isAsked }) => useFilter('left', isAsked, onClosed), {
    initialProps: { isAsked: asked },
    wrapper: coreWrapper(storeWith({ ...filtered(filter), keymap })),
  });

/** The left panel's bar over a store of its own, and the core's event that its quick filter is `quick` now. */
const live = (
  asked: boolean,
  quick: null | string = null,
): {
  readonly result: { readonly current: FilterBarModel | null };
  readonly say: (text: null | string) => void;
  readonly store: CoreStore;
} => {
  const store = storeWith(filtered({ ...OPEN, quick }));
  const { result } = renderHook(() => useFilter('left', asked, vi.fn()), { wrapper: coreWrapper(store) });

  return {
    result,
    say: (text): void => {
      act(() => {
        store.dispatch({
          panel: 'left',
          type: 'panel-changed',
          view: { ...leftPanel, filter: { ...OPEN, quick: text } },
        });
      });
    },
    store,
  };
};

describe('useFilter', () => {
  describe('negative cases', () => {
    it.each([
      ['Enter', { isComposing: true }],
      ['Enter', { keyCode: 229 }],
      ['ArrowDown', { isComposing: true }],
      ['Escape', { isComposing: true }],
    ])('leaves %s of an input method composing (%o) to it', (name, composing) => {
      mockCore(answers);
      const { result } = render(true);
      const typed = key(name, composing);

      result.current?.onKeyDown(typed);

      expect(typed.defaultPrevented).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('a text cleared and typed again before the core answers stays in the field', () => {
      mockCore(answers);
      const { result, say } = live(true, 'a');

      act(() => {
        result.current?.setText('');
        result.current?.setText('a');
      });
      say(null);
      expect(result.current?.text).toBe('a');
      say('a');

      expect(result.current?.text).toBe('a');
    });

    it('an older text the core shows does not take back what was typed since', () => {
      mockCore(answers);
      const { result, say } = live(true);

      act(() => {
        result.current?.setText('r');
        result.current?.setText('re');
      });
      say('r');

      expect(result.current?.text).toBe('re');
    });

    it('a text typed as the panel leaves its folder is not lost', () => {
      mockCore(answers);
      const { result, say } = live(true, 're');

      act(() => {
        result.current?.setText('rep');
      });
      say(null);

      expect(result.current?.text).toBe('rep');
    });

    it.each([
      ['F8', {}],
      ['Backspace', { altKey: true, metaKey: true }],
      ['F9', { metaKey: true }],
    ])("%s with %o, a file command's key of the menu, is swallowed and runs nothing", (name, held) => {
      mockCore(answers);
      const { result } = render(true, OPEN, vi.fn(), KEYMAP);
      const typed = key(name, held);

      result.current?.onKeyDown(typed);

      expect(typed.defaultPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it.each([
      ['F8', {}],
      ['Backspace', { metaKey: true }],
    ])('%s with %o while an input method composes is kept from the menu and does nothing', (name, held) => {
      mockCore(answers);
      const { result } = render(true, OPEN, vi.fn(), KEYMAP);
      const typed = key(name, { ...held, isComposing: true });

      result.current?.onKeyDown(typed);

      expect(typed.defaultPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it.each([
      ['Delete', {}],
      ['Delete', { shiftKey: true }],
      ['x', {}],
      ['x', { metaKey: true }],
      ['z', { metaKey: true, shiftKey: true }],
    ])("%s with %o is the text's though a file command is bound to it", (name, held) => {
      mockCore(answers);
      const { result } = render(true, OPEN, vi.fn(), KEYMAP);
      const typed = key(name, held);

      result.current?.onKeyDown(typed);

      expect(typed.defaultPrevented).toBe(false);
    });

    it.each(['picker', 'breakdown'] as const)('while the %s covers the panel its keys are left to it', (view) => {
      mockCore(answers);
      const over = view === 'picker' ? { picker: pickerView } : { breakdown: breakdownView };
      const { result } = renderHook(() => useFilter('left', true, vi.fn()), {
        wrapper: coreWrapper(storeWith({ ...snapshot, ...over })),
      });

      for (const name of ['ArrowDown', 'Home', 'PageUp', 'Enter', 'Escape']) {
        const typed = key(name);
        result.current?.onKeyDown(typed);
        expect(typed.defaultPrevented).toBe(false);
      }

      expect(calls()).toEqual([]);
    });

    it('two answers before the first event take no letter back', async () => {
      mockCore(answers);
      const { result, say } = live(true);

      await act(async () => {
        result.current?.setText('r');
        result.current?.setText('re');
        await Promise.resolve();
      });
      await waitFor(() => {
        expect(calls()).toHaveLength(2);
      });
      await act(async () => {
        await Promise.resolve();
      });
      say('r');
      expect(result.current?.text).toBe('re');
      say('re');

      expect(result.current?.text).toBe('re');
    });

    it('a text that changes nothing does not hide the one set from outside', () => {
      mockCore(answers);
      const { result, say } = live(true);

      act(() => {
        result.current?.onKeyDown(key('Escape'));
      });
      say('rep');

      expect(result.current?.text).toBe('rep');
    });

    it("a refused text leaves the field to the core's next one", async () => {
      mockCore({ ...answers, filter: () => refuse('internal') });
      const { result, say, store } = live(true);

      act(() => {
        result.current?.setText('r');
      });
      await waitFor(() => {
        expect(store.getState().refusal).not.toBeNull();
      });
      say('zed');

      expect(result.current?.text).toBe('zed');
    });

    it('is null while nothing filters and the bar was not asked for', () => {
      mockCore(answers);

      const { result } = render(false);

      expect(result.current).toBeNull();
    });

    it('sends nothing for a key it does not take', () => {
      mockCore(answers);
      const { result } = render(true);
      const typed = key('a');

      result.current?.onKeyDown(typed);

      expect(typed.defaultPrevented).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('Escape clears the quick text, closes and gives the focus back', async () => {
      mockCore(answers);
      const field = panelWithField();
      const onClosed = vi.fn();
      const { result } = render(true, { leftOut: 2, mask: null, quick: 'rep' }, onClosed);
      field.focus();

      result.current?.onKeyDown(key('Escape'));

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left', request: { kind: 'clear-quick' } }, command: 'filter' }]);
      });
      expect(onClosed).toHaveBeenCalledOnce();
      expect(field).not.toHaveFocus();
    });
  });

  describe('positive cases', () => {
    it('shows a quick filter set from outside, and a later one', () => {
      mockCore(answers);
      const { result, say } = live(false);

      say('rep');
      expect(result.current?.text).toBe('rep');
      say('zed');

      expect(result.current?.text).toBe('zed');
    });

    it('is empty once the panel left its folder', () => {
      mockCore(answers);
      const { result, say } = live(true, 'rep');

      say(null);

      expect(result.current?.text).toBe('');
    });

    it('sends each change of the text', async () => {
      mockCore(answers);
      const { result } = render(true);

      act(() => {
        result.current?.setText('r');
      });
      act(() => {
        result.current?.setText('re');
      });

      expect(result.current?.text).toBe('re');
      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { panel: 'left', request: { kind: 'quick', text: 'r' } }, command: 'filter' },
          { args: { panel: 'left', request: { kind: 'quick', text: 're' } }, command: 'filter' },
        ]);
      });
    });

    it('passes ↑, ↓, the pages, Home and End to the panel and Enter opens', async () => {
      mockCore(answers);
      const { result } = render(true);
      const moves = ['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End'].map((name) => key(name));

      for (const move of moves) {
        result.current?.onKeyDown(move);
      }
      const enter = key('Enter');
      result.current?.onKeyDown(enter);

      expect([...moves, enter].every((event) => event.defaultPrevented)).toBe(true);
      await waitFor(() => {
        expect(calls()).toEqual([
          ...['previous', 'next', 'page-up', 'page-down', 'first', 'last'].map((kind) => ({
            args: { panel: 'left', to: { kind } },
            command: 'move_cursor',
          })),
          { args: { entry: FOLDER_ENTRY.id, panel: 'left' }, command: 'open_entry' },
        ]);
      });
    });

    it("the mask's × clears the mask", async () => {
      mockCore(answers);
      const { result } = render(false, { leftOut: 3, mask: '*.md', quick: null });

      expect(result.current?.mask).toBe('*.md');
      result.current?.clearMask();

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left', request: { kind: 'clear-mask' } }, command: 'filter' }]);
      });
    });

    it("the bar's × clears both and closes", async () => {
      mockCore(answers);
      const onClosed = vi.fn();
      const { result } = render(true, { leftOut: 3, mask: '*.md', quick: 'a' }, onClosed);

      result.current?.clear();

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left', request: { kind: 'clear-all' } }, command: 'filter' }]);
      });
      expect(onClosed).toHaveBeenCalledOnce();
    });

    it('says how many rows are not shown', () => {
      mockCore(answers);

      const one = render(false, { leftOut: 1, mask: null, quick: 'a' }).result.current;
      const many = render(false, { leftOut: 12, mask: null, quick: 'a' }).result.current;

      expect([one?.leftOut, many?.leftOut]).toEqual(['1 not shown', '12 not shown']);
      expect([one?.text, one?.fieldLabel, one?.clearLabel]).toEqual(['a', 'Quick filter', 'Clear the filter']);
    });

    it('takes the focus when asked', () => {
      mockCore(answers);
      const field = panelWithField();
      const { rerender } = render(false);

      expect(field).not.toHaveFocus();
      rerender({ isAsked: true });

      expect(field).toHaveFocus();
    });
  });
});
