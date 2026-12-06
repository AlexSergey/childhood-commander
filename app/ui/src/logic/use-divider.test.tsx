import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { calls, mockCore, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { settingsView } from '../test/fixtures';
import { useDivider } from './use-divider';

const loaded = (settings = settingsView): ReturnType<typeof createCoreStore> => {
  const store = createCoreStore();

  store.dispatch({ settings, type: 'settings-loaded' });

  return store;
};

describe('useDivider', () => {
  describe('negative cases', () => {
    it('is null until the settings are loaded', () => {
      const { result } = renderHook(() => useDivider(), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });

    it('is null when the setting is missing', () => {
      const without = { ...settingsView, settings: settingsView.settings.filter((s) => s.key !== 'core.ui.divider') };
      const { result } = renderHook(() => useDivider(), { wrapper: coreWrapper(loaded(without)) });

      expect(result.current).toBeNull();
    });

    it('a refused commit puts the stored fraction back and shows the notice', async () => {
      mockCore({ updateSetting: () => refuse('wrong-type') });
      const store = loaded();
      const { result } = renderHook(() => useDivider(), { wrapper: coreWrapper(store) });

      result.current?.commit(0.65);

      await waitFor(() => {
        expect(store.getState().notice).not.toBeNull();
      });
      await waitFor(() => {
        expect(result.current?.fraction).toBe(0.5);
      });
    });
  });

  describe('positive cases', () => {
    it('reads 500 as one half with bounds 0.2 and 0.8', () => {
      const { result } = renderHook(() => useDivider(), { wrapper: coreWrapper(loaded()) });

      expect(result.current).toMatchObject({
        fraction: 0.5,
        label: 'Divider position',
        max: 0.8,
        min: 0.2,
        steps: 1000,
      });
    });

    it('commit sends update_setting with per mille', async () => {
      mockCore({ updateSetting: () => null });
      const { result } = renderHook(() => useDivider(), { wrapper: coreWrapper(loaded()) });

      result.current?.commit(0.65);

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({
          args: { update: { key: 'core.ui.divider', value: 650 } },
          command: 'update_setting',
        });
      });
    });
  });
});
