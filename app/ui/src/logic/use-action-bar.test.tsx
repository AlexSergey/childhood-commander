import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { calls, mockCore } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { snapshot, text } from '../test/fixtures';
import { useActionBar } from './use-action-bar';

const withActions = storeWith({
  ...snapshot,
  actions: [
    {
      applies: 'anywhere',
      description: text('demo.action.peek.description'),
      id: 'demo.peek',
      keys: [
        { key: 'F2', modifiers: [] },
        { key: 'Delete', modifiers: [] },
      ],
      name: text('demo.action.peek.name'),
    },
    {
      applies: 'entry',
      description: text('demo.action.move.description'),
      id: 'demo.move',
      keys: [{ key: 'F6', modifiers: ['shift'] }],
      name: text('demo.action.move.name'),
    },
    {
      applies: 'entry',
      description: text('demo.action.none.description'),
      id: 'demo.none',
      keys: [],
      name: text('demo.action.none.name'),
    },
  ],
});

describe('useActionBar', () => {
  describe('negative cases', () => {
    it('has no actions before the snapshot', () => {
      const { result } = renderHook(() => useActionBar(), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toEqual([]);
    });

    it('shows no key for an action without keys', () => {
      const { result } = renderHook(() => useActionBar(), { wrapper: coreWrapper(withActions) });

      expect(result.current[2]?.key).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('writes the keys as F2 and ⇧F6', () => {
      const { result } = renderHook(() => useActionBar(), { wrapper: coreWrapper(withActions) });

      expect(result.current.map((action) => action.key)).toEqual(['F2', '⇧F6', null]);
    });

    it('shows the first of several keys', () => {
      const { result } = renderHook(() => useActionBar(), { wrapper: coreWrapper(withActions) });

      expect(result.current[0]?.key).toBe('F2');
    });

    it('runs an action on the active panel', async () => {
      mockCore({ runAction: () => null });
      const { result } = renderHook(() => useActionBar(), { wrapper: coreWrapper(withActions) });

      result.current[0]?.run();

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({ args: { action: 'demo.peek', panel: 'left' }, command: 'run_action' });
      });
    });
  });
});
