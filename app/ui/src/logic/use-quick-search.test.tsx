import { act, renderHook, type RenderHookResult } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { PanelId } from '../ipc/bindings.generated';
import type { QuickSearchModel } from './models';

import { calls, mockCore } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { snapshot } from '../test/fixtures';
import { QUICK_SEARCH_PAUSE_MS, useQuickSearch } from './use-quick-search';

type Hook = ReturnType<typeof useQuickSearch>;

const key = (name: string, over: KeyboardEventInit = {}): KeyboardEvent =>
  new KeyboardEvent('keydown', { cancelable: true, key: name, ...over });

// Every call of the core's `quick_search` answers `found`, as the core would.
const answering = (found: (text: string) => boolean = () => true): void => {
  mockCore({ quickSearch: (args) => found(String(args.text)) });
};

const render = (panel: PanelId = 'left'): RenderHookResult<Hook, { id: PanelId }> =>
  renderHook(({ id }) => useQuickSearch(id), {
    initialProps: { id: panel },
    wrapper: coreWrapper(storeWith(snapshot)),
  });

// Types the keys one after another and lets the answers arrive.
const type = async (hook: { readonly current: Hook }, ...keys: readonly string[]): Promise<readonly boolean[]> => {
  const taken: boolean[] = [];

  for (const name of keys) {
    await act(async () => {
      taken.push(hook.current.key(key(name), false));
      await vi.advanceTimersByTimeAsync(0);
    });
  }

  return taken;
};

const model = (hook: { readonly current: Hook }): null | QuickSearchModel => hook.current.model;

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

describe('useQuickSearch', () => {
  describe('negative cases', () => {
    it('takes no key the keymap binds', async () => {
      answering();
      const { result } = render();

      const taken = result.current.key(key('a'), true);

      expect(taken).toBe(false);
      expect(model(result)).toBeNull();
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(calls()).toEqual([]);
    });

    it.each([{ metaKey: true }, { ctrlKey: true }, { altKey: true }])('takes no key with %o', async (held) => {
      answering();
      const { result } = render();

      const taken = result.current.key(key('a', held), false);

      expect(taken).toBe(false);
      expect(model(result)).toBeNull();
      await act(() => vi.advanceTimersByTimeAsync(0));
      expect(calls()).toEqual([]);
    });

    it('takes no key of more than one character', () => {
      answering();
      const { result } = render();

      expect(result.current.key(key('ArrowDown'), false)).toBe(false);
      expect(result.current.key(key('Dead'), false)).toBe(false);
      expect(model(result)).toBeNull();
    });

    it('a text no name holds says so and keeps the text', async () => {
      answering(() => false);
      const { result } = render();

      await type(result, 'z', 'q');

      expect(model(result)).toEqual({
        found: false,
        label: 'Quick search',
        notFound: 'No name holds “zq”',
        text: 'zq',
      });
    });

    it.each([{ metaKey: true }, { ctrlKey: true }, { altKey: true }, { altKey: true, metaKey: true }])(
      'takes no Escape or Backspace with %o while a text is typed',
      async (held) => {
        answering();
        const { result } = render();
        await type(result, 'r');

        expect(result.current.key(key('Backspace', held), true)).toBe(false);
        expect(result.current.key(key('Escape', held), true)).toBe(false);
        expect(model(result)?.text).toBe('r');
      },
    );

    it('takes no key while an input method is composing', () => {
      answering();
      const { result } = render();

      expect(result.current.key(key('a', { isComposing: true }), false)).toBe(false);
      expect(model(result)).toBeNull();
    });

    it('Space goes on to its command while a text is typed', async () => {
      answering();
      const { result } = render();
      await type(result, 'r');

      expect(result.current.key(key(' '), true)).toBe(false);
      expect(model(result)?.text).toBe('r');
    });

    it('a Backspace held stops once the text is empty: only a new press goes on to its command', async () => {
      answering();
      const { result } = render();
      await type(result, 'r', 'e');
      const press = (repeat: boolean): boolean => {
        let taken = false;
        act(() => {
          taken = result.current.key(key('Backspace', { repeat }), true);
        });

        return taken;
      };

      expect([press(false), press(true), press(true), press(true)]).toEqual([true, true, true, true]);
      expect(model(result)).toBeNull();
      expect(press(false)).toBe(false);
      expect(press(true)).toBe(false);
    });

    it('Escape and Backspace are not taken while the text is empty', () => {
      answering();
      const { result } = render();

      expect(result.current.key(key('Escape'), true)).toBe(false);
      expect(result.current.key(key('Backspace'), true)).toBe(false);
      expect(model(result)).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('sends the whole text typed', async () => {
      answering();
      const { result } = render();

      const taken = await type(result, 'r', 'e', 'p');

      expect(taken).toEqual([true, true, true]);
      expect(calls().map((call) => call.args)).toEqual([
        { panel: 'left', text: 'r' },
        { panel: 'left', text: 're' },
        { panel: 'left', text: 'rep' },
      ]);
      expect(model(result)).toEqual({ found: true, label: 'Quick search', notFound: null, text: 'rep' });
    });

    it.each(['-', '+', '*'])('types %s, a key of the masks, into the text', async (sign) => {
      answering();
      const { result } = render();
      await type(result, 'm', 'y');

      let taken = false;
      await act(async () => {
        taken = result.current.key(key(sign), true);
        await vi.advanceTimersByTimeAsync(0);
      });

      expect(taken).toBe(true);
      expect(model(result)?.text).toBe(`my${sign}`);
    });

    it('takes a capital typed with Shift', async () => {
      answering();
      const { result } = render();

      await act(async () => {
        result.current.key(key('R', { shiftKey: true }), false);
        await vi.advanceTimersByTimeAsync(0);
      });

      expect(model(result)?.text).toBe('R');
    });

    it('clears the text 1 s after the last key', async () => {
      answering();
      const { result } = render();

      await type(result, 'r');
      await act(() => vi.advanceTimersByTimeAsync(QUICK_SEARCH_PAUSE_MS - 1));
      expect(model(result)?.text).toBe('r');
      await type(result, 'e');
      await act(() => vi.advanceTimersByTimeAsync(QUICK_SEARCH_PAUSE_MS - 1));
      expect(model(result)?.text).toBe('re');
      await act(() => vi.advanceTimersByTimeAsync(1));

      expect(model(result)).toBeNull();
      expect(calls()).toHaveLength(2);
    });

    it('Escape clears the text and is taken', async () => {
      answering();
      const { result } = render();
      await type(result, 'r');
      const escape = key('Escape');

      let taken = false;
      act(() => {
        taken = result.current.key(escape, true);
      });

      expect(taken).toBe(true);
      expect(model(result)).toBeNull();
    });

    it('Backspace drops the last character', async () => {
      answering();
      const { result } = render();
      await type(result, 'r', 'e');

      let taken = false;
      await act(async () => {
        taken = result.current.key(key('Backspace'), true);
        await vi.advanceTimersByTimeAsync(0);
      });

      expect(taken).toBe(true);
      expect(model(result)?.text).toBe('r');
      expect(calls().at(-1)?.args).toEqual({ panel: 'left', text: 'r' });
    });

    it('Backspace on the last character clears the text', async () => {
      answering();
      const { result } = render();
      await type(result, 'r');

      act(() => {
        result.current.key(key('Backspace'), true);
      });

      expect(model(result)).toBeNull();
    });

    it('a change of the active panel clears the text', async () => {
      answering();
      const { rerender, result } = render('left');
      await type(result, 'r');

      rerender({ id: 'right' });

      expect(model(result)).toBeNull();
    });

    it("a change of the panel's folder clears the text", async () => {
      answering();
      const store = storeWith(snapshot);
      const { result } = renderHook(() => useQuickSearch('left'), { wrapper: coreWrapper(store) });
      await type(result, 'r');

      act(() => {
        store.dispatch({
          snapshot: { ...snapshot, left: { ...snapshot.left, folder: { ...snapshot.left.folder, segments: ['x'] } } },
          type: 'snapshot-loaded',
        });
      });

      expect(model(result)).toBeNull();
    });
  });
});
