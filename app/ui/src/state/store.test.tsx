import { renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { events, snapshot } from '../test/fixtures';
import { createCoreStore, useCore } from './store';

afterEach(() => {
  vi.restoreAllMocks();
});

describe('createCoreStore', () => {
  describe('negative cases', () => {
    it('does not tell the listeners about an action that changes nothing', () => {
      const store = createCoreStore();
      const listener = vi.fn();

      store.subscribe(listener);
      store.dispatch(events.panelChanged);

      expect(listener).not.toHaveBeenCalled();
    });

    it('stops telling a listener once it unsubscribed', () => {
      const store = createCoreStore();
      const listener = vi.fn();

      store.subscribe(listener)();
      store.dispatch({ snapshot, type: 'snapshot-loaded' });

      expect(listener).not.toHaveBeenCalled();
    });

    it('an unsubscribed listener hears nothing', () => {
      const store = createCoreStore();
      const listener = vi.fn();

      store.listen(listener)();
      store.dispatch(events.menuActivated);

      expect(listener).not.toHaveBeenCalled();
    });
  });

  describe('positive cases', () => {
    it('a menu-activated reaches the listeners and changes no state', () => {
      const store = createCoreStore();
      store.dispatch({ snapshot, type: 'snapshot-loaded' });
      const before = store.getState();
      const listener = vi.fn();
      const changed = vi.fn();

      store.listen(listener);
      store.subscribe(changed);
      store.dispatch(events.menuActivated);

      expect(listener).toHaveBeenCalledExactlyOnceWith(events.menuActivated);
      expect(changed).not.toHaveBeenCalled();
      expect(store.getState()).toBe(before);
    });

    it('tells the listeners about a change', () => {
      const store = createCoreStore();
      const listener = vi.fn();

      store.subscribe(listener);
      store.dispatch({ snapshot, type: 'snapshot-loaded' });

      expect(listener).toHaveBeenCalledOnce();
      expect(store.getState().snapshot).toBe(snapshot);
    });
  });
});

describe('useCore', () => {
  describe('negative cases', () => {
    it('throws outside a CoreContext provider', () => {
      vi.spyOn(console, 'error').mockImplementation(() => undefined);

      expect(() => renderHook(() => useCore((state) => state.snapshot))).toThrow('CoreContext');
    });
  });
});
