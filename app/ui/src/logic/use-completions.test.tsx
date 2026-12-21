import { act, renderHook, type RenderHookResult, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { CoreStore } from '../state/store';
import type { Completions } from './models';

import { goToFolder } from '../ipc';
import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { events, snapshot } from '../test/fixtures';
import { useCompletions } from './use-completions';

type Field = null | { readonly completes: boolean; readonly text: string };

const asks = (): readonly unknown[] =>
  calls()
    .filter((call) => call.command === 'complete_folder')
    .map((call) => call.args);

type Rendered = Pick<RenderHookResult<Completions, { current: Field }>, 'rerender' | 'result'> & {
  readonly store: CoreStore;
};

const render = (field: Field, question = 5): Rendered => {
  mockCore({ completeFolder: () => null, goToFolder: () => null });
  const store = storeWith(snapshot);
  const { rerender, result } = renderHook(({ current }) => useCompletions(current, question), {
    initialProps: { current: field },
    wrapper: coreWrapper(store),
  });

  return { rerender, result, store };
};

describe('useCompletions', () => {
  describe('negative cases', () => {
    it('an answer for another text is dropped', () => {
      const { result, store } = render({ completes: true, text: '~/D' });

      act(() => {
        store.dispatch({ ...events.folderCompletions, text: '~/Do' });
      });

      expect(result.current).toEqual({ common: null, items: [], pending: true });
    });

    it('an answer for another question is dropped', () => {
      const { result, store } = render({ completes: true, text: '~/Do' });

      act(() => {
        store.dispatch({ ...events.folderCompletions, question: 6 });
      });

      expect(result.current).toEqual({ common: null, items: [], pending: true });
    });

    it('a field that does not complete asks nothing', async () => {
      const { rerender } = render({ completes: false, text: '~/Do' });

      rerender({ current: { completes: false, text: '~/Dow' } });
      rerender({ current: null });
      // A later command of the same channel is recorded after any completion the changes would have sent.
      await act(async () => {
        await goToFolder('left');
      });

      expect(asks()).toEqual([]);
    });

    it('a completion refused for a question closed meanwhile shows no notice', async () => {
      mockCore({ completeFolder: () => refuse('unknown-question'), goToFolder: () => null });
      const store = storeWith(snapshot);
      renderHook(() => useCompletions({ completes: true, text: '~/D' }, 5), { wrapper: coreWrapper(store) });

      await waitFor(() => {
        expect(asks()).toHaveLength(1);
      });
      await act(async () => {
        await goToFolder('left');
      });

      expect(store.getState().refusal).toBeNull();
      expect(store.getState().notice).toBeNull();
    });

    it('another refusal of a completion is recorded', async () => {
      mockCore({ completeFolder: () => refuse('internal') });
      const store = storeWith(snapshot);
      renderHook(() => useCompletions({ completes: true, text: '~/D' }, 5), { wrapper: coreWrapper(store) });

      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('internal');
      });
    });

    it('a completion that succeeds leaves the notice as it was', async () => {
      const store = storeWith(snapshot);
      const notice = { args: {}, key: 'core.error.internal' };
      store.dispatch({ reason: notice, type: 'action-failed' } as never);
      mockCore({ completeFolder: () => null, goToFolder: () => null });
      renderHook(() => useCompletions({ completes: true, text: '~/D' }, 5), { wrapper: coreWrapper(store) });

      await waitFor(() => {
        expect(asks()).toHaveLength(1);
      });
      await act(async () => {
        await goToFolder('left');
      });

      expect(store.getState().notice).toEqual(notice);
    });
  });

  describe('positive cases', () => {
    it('each change asks the core', async () => {
      const { rerender } = render({ completes: true, text: '~' });

      rerender({ current: { completes: true, text: '~/' } });
      rerender({ current: { completes: true, text: '~/' } });
      rerender({ current: { completes: true, text: '~/D' } });

      await waitFor(() => {
        expect(asks()).toEqual([
          { question: 5, text: '~' },
          { question: 5, text: '~/' },
          { question: 5, text: '~/D' },
        ]);
      });
    });

    it('gives the folders and the common start for the current text, for Tab to take', () => {
      const { result, store } = render({ completes: true, text: '~/Do' });

      act(() => {
        store.dispatch(events.folderCompletions);
      });

      expect(result.current).toEqual({ common: '~/Do', items: ['~/Documents/', '~/Downloads/'], pending: false });
    });
  });
});
