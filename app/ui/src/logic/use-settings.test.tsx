import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { calls, mockCore, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { settingsView } from '../test/fixtures';
import { useSettings } from './use-settings';

const loaded = (): ReturnType<typeof createCoreStore> => {
  const store = createCoreStore();

  store.dispatch({ settings: settingsView, type: 'settings-loaded' });

  return store;
};

const setup = (
  store = loaded(),
): { readonly rows: () => NonNullable<ReturnType<typeof useSettings>>; readonly store: typeof store } => {
  const { result } = renderHook(() => useSettings(), { wrapper: coreWrapper(store) });

  return { rows: () => result.current ?? [], store };
};

describe('useSettings', () => {
  describe('negative cases', () => {
    it('is null until the settings are loaded', () => {
      const { result } = renderHook(() => useSettings(), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });

    it('never lists a hidden setting', () => {
      const { rows } = setup();

      expect(rows().map((row) => row.key)).not.toContain('core.ui.divider');
    });

    it('choosing the current value sends nothing', () => {
      mockCore({ updateSetting: () => null });
      const { rows } = setup();

      act(() => {
        const control = rows()[1]?.control;

        if (control?.kind === 'choice') {
          control.choose('system');
        }
      });

      expect(calls()).toEqual([]);
    });

    it('a refused update shows the notice and keeps the old value', async () => {
      mockCore({ updateSetting: () => refuse('wrong-type') });
      const { rows, store } = setup();

      act(() => {
        const control = rows()[1]?.control;

        if (control?.kind === 'choice') {
          control.choose('en');
        }
      });

      await waitFor(() => {
        expect(store.getState().notice).not.toBeNull();
      });
      expect(rows()[1]?.control).toMatchObject({ value: 'system' });
    });
  });

  describe('positive cases', () => {
    it('lists theme and language with the option labels the core gave', () => {
      const { rows } = setup();

      expect(rows().map((row) => row.label)).toEqual(['Theme', 'Language', 'Demo flag']);
      expect(rows()[1]?.control).toMatchObject({
        kind: 'choice',
        options: [
          { label: 'System', value: 'system' },
          { label: 'English', value: 'en' },
        ],
        value: 'system',
      });
    });

    it("a problem is shown as the core's text", () => {
      const { rows } = setup();

      expect(rows()[2]?.problem).toBe('The stored value has the wrong type');
      expect(rows()[0]?.problem).toBeNull();
    });

    it('choose sends update_setting with the value', async () => {
      mockCore({ updateSetting: () => null });
      const { rows } = setup();

      act(() => {
        const control = rows()[1]?.control;

        if (control?.kind === 'choice') {
          control.choose('en');
        }
      });

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({
          args: { update: { key: 'core.ui.locale', value: 'en' } },
          command: 'update_setting',
        });
      });
    });

    it('a toggle sends its new value', async () => {
      mockCore({ updateSetting: () => null });
      const { rows } = setup();

      act(() => {
        const control = rows()[2]?.control;

        if (control?.kind === 'toggle') {
          control.set(false);
        }
      });

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({
          args: { update: { key: 'demo.flag', value: false } },
          command: 'update_setting',
        });
      });
    });
  });
});
