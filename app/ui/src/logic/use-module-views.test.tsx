import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { calls, mockCore } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { openView, text } from '../test/fixtures';
import { useModuleViews } from './use-module-views';

describe('useModuleViews', () => {
  describe('negative cases', () => {
    it('has no views while none is open', () => {
      const { result } = renderHook(() => useModuleViews(), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('module views resolve their texts', () => {
      const store = createCoreStore();

      store.dispatch({
        content: {
          body: {
            confirm: text('demo.view.yes'),
            items: [text('demo.view.item')],
            kind: 'confirm',
            question: text('demo.view.question'),
            tone: 'danger',
          },
          title: text('demo.view.title'),
        },
        module: 'demo',
        type: 'module-shows',
        view: 8,
      });
      store.dispatch({ content: openView.content, module: 'demo', type: 'module-shows', view: 7 });
      const { result } = renderHook(() => useModuleViews(), { wrapper: coreWrapper(store) });

      expect(result.current.map((view) => [view.id, view.title])).toEqual([
        [8, 'demo.view.title'],
        [7, 'demo.view.title'],
      ]);
      expect(result.current[0]?.body).toMatchObject({
        confirm: 'demo.view.yes',
        items: ['demo.view.item'],
        kind: 'confirm',
        question: 'demo.view.question',
        tone: 'danger',
      });
      expect(result.current[1]?.body).toEqual({ kind: 'text', text: 'demo.view.hello' });
    });

    it('list and progress bodies resolve their texts', () => {
      const store = createCoreStore();

      store.dispatch({
        content: {
          body: { items: [{ text: text('demo.view.item') }], kind: 'list' },
          title: text('demo.view.title'),
        },
        module: 'demo',
        type: 'module-shows',
        view: 1,
      });
      store.dispatch({
        content: {
          body: { done: 2, kind: 'progress', label: text('demo.view.label'), total: null },
          title: text('demo.view.title'),
        },
        module: 'demo',
        type: 'module-shows',
        view: 2,
      });
      const { result } = renderHook(() => useModuleViews(), { wrapper: coreWrapper(store) });

      expect(result.current.map((view) => view.body)).toEqual([
        { items: ['demo.view.item'], kind: 'list' },
        { done: 2, kind: 'progress', label: 'demo.view.label', total: null },
      ]);
    });

    it('closing a view closes it through the core', async () => {
      mockCore({ closeView: () => null });
      const store = createCoreStore();

      store.dispatch({ content: openView.content, module: 'demo', type: 'module-shows', view: 7 });
      const { result } = renderHook(() => useModuleViews(), { wrapper: coreWrapper(store) });

      result.current[0]?.close();

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { view: 7 }, command: 'close_view' });
      });
    });
  });
});
