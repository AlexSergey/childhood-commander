import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { SettingView } from '../ipc/bindings.generated';
import type { SettingRowModel, SettingsScreenModel, TextPart } from './models';

import { calls, mockCore, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { readOnlySettingsView, settingsView, viewerSettings } from '../test/fixtures';
import { useSettingsModel } from './use-settings';

const loadedWith = (settings = settingsView): ReturnType<typeof createCoreStore> => {
  const store = createCoreStore();

  store.dispatch({ settings, type: 'settings-loaded' });

  return store;
};

const screen = (
  settings = settingsView,
  initialSection: null | string = null,
): { readonly model: () => SettingsScreenModel; readonly store: ReturnType<typeof createCoreStore> } => {
  const store = loadedWith(settings);
  const { result } = renderHook(() => useSettingsModel({ close: vi.fn(), initialSection }), {
    wrapper: coreWrapper(store),
  });

  return {
    model: (): SettingsScreenModel => {
      if (result.current === null) {
        throw new Error('the model is not ready');
      }

      return result.current;
    },
    store,
  };
};

const settled = (): Promise<void> => new Promise((resolve) => queueMicrotask(resolve));
const plain = (parts: readonly TextPart[]): string => parts.map((part) => part.text).join('');
const keys = (model: SettingsScreenModel): readonly string[] => model.page?.rows.map((row) => row.key) ?? [];
/** Whether a row's control is disabled; an always-asked row has nothing to disable. */
const disabledOf = (control: SettingRowModel['control']): boolean | null =>
  control.kind === 'always' ? null : control.disabled;
const ids = (model: SettingsScreenModel): readonly string[] => model.sections.map((section) => section.id);

describe('useSettingsModel', () => {
  describe('negative cases', () => {
    it('nothing until the settings are loaded', () => {
      const { result } = renderHook(() => useSettingsModel({ close: vi.fn(), initialSection: null }), {
        wrapper: coreWrapper(createCoreStore()),
      });

      expect(result.current).toBeNull();
    });

    it('a hidden setting is not listed', () => {
      const { model } = screen();
      const listed = [keys(model())];

      act(() => {
        model().sections[2]?.open();
      });
      listed.push(keys(model()));

      expect(listed).toEqual([['core.ui.theme', 'core.ui.locale'], ['demo.flag']]);
    });

    it('a hidden structured setting draws no row', () => {
      const structured: SettingView = {
        description: { args: {}, key: 'core.keys.changes.description' },
        key: 'core.keys.changes',
        kind: { kind: 'structured', shape: 'key-changes' },
        label: { args: {}, key: 'core.keys.changes.label' },
        options: [],
        problem: null,
        section: 'general',
        shown: false,
        value: [],
      };
      const { model } = screen({ ...settingsView, settings: [...settingsView.settings, structured] });

      expect(keys(model())).toEqual(['core.ui.theme', 'core.ui.locale']);
    });

    it('a read-only file disables every control', async () => {
      mockCore({ updateSetting: () => null });
      const { model } = screen(readOnlySettingsView);
      const controls = [...(model().page?.rows ?? [])];

      act(() => {
        model().sections[2]?.open();
      });
      controls.push(...(model().page?.rows ?? []));

      expect(controls).toHaveLength(3);
      expect(controls.map((row) => disabledOf(row.control))).toEqual([true, true, true]);
      act(() => {
        for (const { control } of controls) {
          if (control.kind === 'choice') {
            control.choose('en');
          } else if (control.kind === 'toggle') {
            control.set(false);
          }
        }
      });
      await settled();
      expect(calls()).toEqual([]);
    });

    it('gives an always-asked row no control to change', () => {
      const { model } = screen();

      act(() => {
        model().sections[1]?.open();
      });
      const always = model().page?.rows.filter((row) => row.control.kind === 'always') ?? [];

      expect(always).toHaveLength(3);
      expect(always.map((row) => Object.keys(row.control).toSorted())).toEqual(
        Array.from({ length: 3 }, () => ['kind', 'text']),
      );
      expect(always.map((row) => row.problem)).toEqual([null, null, null]);
    });

    it('lists the always-asked rows of a read-only file', () => {
      const { model } = screen(readOnlySettingsView);

      act(() => {
        model().sections[1]?.open();
      });

      expect(keys(model()).slice(4)).toEqual(['permanent-delete', 'conflict', 'protected']);
      expect(
        model()
          .page?.rows.slice(4)
          .map((row) => row.control),
      ).toEqual(Array.from({ length: 3 }, () => ({ kind: 'always', text: 'Always asked' })));
    });

    it('a refused update shows the notice and keeps the old value', async () => {
      mockCore({ updateSetting: () => refuse('wrong-type') });
      const { model, store } = screen();

      act(() => {
        const control = model().page?.rows[1]?.control;

        if (control?.kind === 'choice') {
          control.choose('en');
        }
      });

      await waitFor(() => {
        expect(store.getState().notice).not.toBeNull();
      });
      expect(model().page?.rows[1]?.control).toMatchObject({ value: 'system' });
    });

    it('choosing the value already chosen sends nothing', () => {
      mockCore({ updateSetting: () => null });
      const { model } = screen();

      act(() => {
        const control = model().page?.rows[1]?.control;

        if (control?.kind === 'choice') {
          control.choose('system');
        }
      });

      expect(calls()).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('every control is enabled while the settings can be written', () => {
      const { model } = screen();

      act(() => {
        model().sections[2]?.open();
      });

      expect(model().page?.rows.map((row) => disabledOf(row.control))).toEqual([false]);
      expect(model().sections[0]?.current).toBe(false);
    });

    it('lists the choices with the option labels the core gave', () => {
      const { model } = screen();

      expect(model().page?.rows[1]?.control).toMatchObject({
        kind: 'choice',
        options: [
          { label: 'System', value: 'system' },
          { label: 'English', value: 'en' },
        ],
        value: 'system',
      });
    });

    it('choose sends update_setting with the value', async () => {
      mockCore({ updateSetting: () => null });
      const { model } = screen();

      act(() => {
        const control = model().page?.rows[1]?.control;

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

    it('a number sends its new value', async () => {
      mockCore({ updateSetting: () => null });
      const seconds = viewerSettings({ seconds: 7 }).map((setting) => ({ ...setting, section: 'general' }));
      const { model } = screen({ ...settingsView, settings: seconds });
      const control = model().page?.rows.at(-1)?.control;
      expect(control).toMatchObject({ disabled: false, kind: 'number', max: 60, min: 1, value: 7 });

      act(() => {
        if (control?.kind === 'number') {
          void control.set(8);
        }
      });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { update: { key: 'core.viewer.slideshow-seconds', value: 8 } }, command: 'update_setting' },
        ]);
      });
    });

    it('a number that is set back before the core answered is sent too', async () => {
      mockCore({ updateSetting: () => null });
      const seconds = viewerSettings({ seconds: 7 }).map((setting) => ({ ...setting, section: 'general' }));
      const { model } = screen({ ...settingsView, settings: seconds });
      const control = model().page?.rows.at(-1)?.control;

      await act(async () => {
        if (control?.kind === 'number') {
          await Promise.all([control.set(8), control.set(7)]);
        }
      });

      expect(calls().map(({ args }) => (args.update as { readonly value: number }).value)).toEqual([8, 7]);
    });

    it('a toggle sends its new value', async () => {
      mockCore({ updateSetting: () => null });
      const { model } = screen();

      act(() => {
        model().sections[2]?.open();
      });
      act(() => {
        const control = model().page?.rows[0]?.control;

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

    it('starts on the first section', () => {
      const { model } = screen();

      expect(model().title).toBe('Settings');
      expect(
        model().sections.map((section) => [section.id, section.kind, section.title, section.current, section.matches]),
      ).toEqual([
        ['general', 'core', 'General', true, null],
        ['confirmations', 'core', 'Confirmations', false, null],
        ['module.demo', 'module', 'Demo', false, null],
      ]);
      expect(model().page?.id).toBe('general');
      expect(model().page?.description).toBe('How the app looks and which language it speaks.');
      expect(keys(model())).toEqual(['core.ui.theme', 'core.ui.locale']);
    });

    it('lists the Confirmations section with its four switches', () => {
      const { model } = screen();

      act(() => {
        model().sections[1]?.open();
      });

      expect(model().page?.id).toBe('confirmations');
      expect(keys(model()).slice(0, 4)).toEqual([
        'core.confirm.trash',
        'core.confirm.copy',
        'core.confirm.move',
        'core.confirm.drop',
      ]);
      expect(
        model()
          .page?.rows.slice(0, 4)
          .map((row) => row.control),
      ).toMatchObject(Array.from({ length: 4 }, () => ({ kind: 'toggle', value: true })));
    });

    it("lists the always-asked rows after the section's switches", () => {
      const { model } = screen();

      act(() => {
        model().sections[1]?.open();
      });
      const rows = model().page?.rows ?? [];

      expect(rows.map((row) => row.control.kind)).toEqual([
        'toggle',
        'toggle',
        'toggle',
        'toggle',
        'always',
        'always',
        'always',
      ]);
      expect(plain(rows[4]?.label ?? [])).toBe('Before deleting permanently');
      expect(plain(rows[4]?.description ?? [])).toBe('A permanent delete cannot be undone, so it is always asked.');
    });

    it('finds an always-asked row by its words', () => {
      const { model } = screen();

      act(() => {
        model().search.change('never assumed');
      });

      expect(model().sections.map((section) => [section.id, section.matches])).toEqual([['confirmations', 1]]);
      expect(keys(model())).toEqual(['conflict']);
    });

    it('opening a section shows its rows', () => {
      const { model } = screen();

      act(() => {
        model().sections[2]?.open();
      });

      expect(model().sections.map((section) => section.current)).toEqual([false, false, true]);
      expect(keys(model())).toEqual(['demo.flag']);
    });

    it('a row carries its description and problem', () => {
      const { model } = screen();

      act(() => {
        model().sections[2]?.open();
      });
      const row = model().page?.rows[0];

      expect(plain(row?.description ?? [])).toBe('A setting only the tests have.');
      expect(row?.problem).toBe('The stored value has the wrong type');
    });

    it('a query keeps only the matching sections with their counts', () => {
      const { model } = screen();

      act(() => {
        model().search.change('the');
      });

      expect(model().search.active).toBe(true);
      expect(model().sections.map((section) => [section.id, section.matches])).toEqual([
        ['general', 2],
        ['confirmations', 3],
        ['module.demo', 1],
      ]);
    });

    it('a section listed by its title alone has a count of 0 and shows all its rows', () => {
      const { model } = screen();

      act(() => {
        model().search.change('gener');
      });

      expect(model().sections.map((section) => [section.id, section.matches])).toEqual([['general', 0]]);
      expect(keys(model())).toEqual(['core.ui.theme', 'core.ui.locale']);
      expect(model().page?.title).toEqual([
        { mark: true, text: 'Gener' },
        { mark: false, text: 'al' },
      ]);
    });

    it('the page shows only the matching rows, marked', () => {
      const { model } = screen();

      act(() => {
        model().search.change('lang');
      });

      expect(keys(model())).toEqual(['core.ui.locale']);
      expect(model().page?.rows[0]?.label).toEqual([
        { mark: true, text: 'Lang' },
        { mark: false, text: 'Language'.slice('Lang'.length) },
      ]);
    });

    it('opening a section keeps the query', () => {
      const { model } = screen();

      act(() => {
        model().search.change('the');
      });
      act(() => {
        model().sections[2]?.open();
      });

      expect(model().search.query).toBe('the');
      expect(model().page?.id).toBe('module.demo');
    });

    it('the current section moves to the first match when it no longer matches', () => {
      const { model } = screen();

      act(() => {
        model().sections[2]?.open();
      });
      act(() => {
        model().search.change('lang');
      });

      expect(model().page?.id).toBe('general');
      expect(model().sections.map((section) => section.current)).toEqual([true]);
    });

    it('clearing the query brings every section back', () => {
      const { model } = screen();

      act(() => {
        model().sections[2]?.open();
      });
      act(() => {
        model().search.change('lang');
      });
      act(() => {
        model().search.change('');
      });

      expect(ids(model())).toEqual(['general', 'confirmations', 'module.demo']);
      expect(model().page?.id).toBe('general');
      expect(keys(model())).toEqual(['core.ui.theme', 'core.ui.locale']);
      expect(model().search.hint).toBeNull();
      expect(model().search.active).toBe(false);
    });

    it('clearing a query that matched nothing keeps the section that was current', () => {
      const { model } = screen();

      act(() => {
        model().sections[2]?.open();
      });
      act(() => {
        model().search.change('xyz');
      });
      act(() => {
        model().search.change('');
      });

      expect(model().page?.id).toBe('module.demo');
    });

    it('nothing matching gives no page and the heading', () => {
      const { model } = screen();

      act(() => {
        model().search.change(' xyz ');
      });

      expect(model().sections).toEqual([]);
      expect(model().page).toBeNull();
      expect(model().search.nothing).toBe('Nothing matches “xyz”');
      expect(model().search.hint).toBe('Esc clears the search.');
    });

    it("the notice carries the core's texts", () => {
      expect(screen(readOnlySettingsView).model().notice).toEqual({
        text: 'The settings cannot be changed now. Restart or update the app, then try again.',
        title: 'The settings were saved by a newer version of the app',
      });
      expect(screen().model().notice).toBeNull();
    });

    it('a section with an editor gives it to its page', () => {
      const { model } = screen({
        ...settingsView,
        sections: settingsView.sections.map((section) =>
          section.id === 'module.demo' ? { ...section, editor: 'keys' } : section,
        ),
      });
      const editors = [model().page?.editor];

      act(() => {
        model().sections[2]?.open();
      });
      editors.push(model().page?.editor);

      expect(editors).toEqual([null, 'keys']);
    });

    it('the settings open at the asked section', () => {
      const { model } = screen(settingsView, 'module.demo');

      expect(model().page?.id).toBe('module.demo');
      expect(model().sections.map((section) => section.current)).toEqual([false, false, true]);
    });
  });
});
