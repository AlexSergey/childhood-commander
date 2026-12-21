import { act, renderHook, waitFor } from '@testing-library/react';
import { type ReactElement, type ReactNode } from 'react';
import { describe, expect, it } from 'vitest';

import type { Dictionary, KeyCommand, MenuBar, NativeMenuBar } from '../ipc/bindings.generated';

import { I18nProvider } from '../i18n';
import { calls, mockCore, refuse } from '../ipc/mock';
import { CoreContext, type CoreStore, useCore } from '../state/store';
import { storeWith } from '../test/core-wrapper';
import { snapshot, text } from '../test/fixtures';
import { useNativeMenu } from './use-native-menu';

const makeFolder: KeyCommand = { action: 'file-operations.make-folder', kind: 'run-action' };
const toggleBar: KeyCommand = { kind: 'toggle-button-bar' };

// The bar the core sends; `enabled` is New folder's, `checked` the button bar toggle's.
const barWith = (enabled: boolean, checked = false): MenuBar => ({
  menus: [
    {
      id: 'file',
      items: [
        {
          checked: null,
          chord: { key: 'F7', modifiers: [] },
          command: makeFolder,
          enabled,
          kind: 'command',
          title: text('file-operations.action.make-folder.name'),
        },
        { kind: 'separator' },
        {
          items: [
            {
              checked: null,
              chord: null,
              command: { kind: 'open' },
              enabled: false,
              kind: 'command',
              title: text('core.command.open.name'),
            },
          ],
          kind: 'submenu',
          title: text('core.menu.user-commands'),
        },
      ],
      title: text('core.menu.file'),
    },
    {
      id: 'view',
      items: [
        {
          checked,
          chord: null,
          command: toggleBar,
          enabled: true,
          kind: 'command',
          title: text('core.command.toggle-button-bar.name'),
        },
        { item: 'enter-full-screen', kind: 'system' },
      ],
      title: text('core.menu.view'),
    },
  ],
  user: [],
});

const bar = barWith(true);

const english: Dictionary = {
  'core.command.open.name': 'Open',
  'core.command.toggle-button-bar.name': 'Show the button bar',
  'core.menu.file': 'File',
  'core.menu.user-commands': 'User commands',
  'core.menu.view': 'View',
  'core.zone-act.eject': 'Eject',
  'core.zone-act.unmount': 'Unmount',
  'file-operations.action.make-folder.name': 'New folder',
};

const russian: Dictionary = { ...english, 'core.menu.file': 'Файл' };

// Each command item's id: `m:` and the command's wire form.
const MAKE_FOLDER_ID = 'm:{"action":"file-operations.make-folder","kind":"run-action"}';
const OPEN_ID = 'm:{"kind":"open"}';
const TOGGLE_BAR_ID = 'm:{"kind":"toggle-button-bar"}';
// A popup's ids name their command as well, under their own prefix.
const POPUP_TOGGLE_BAR_ID = 'p:{"kind":"toggle-button-bar"}';

// The bar as the shell gets it; `enabled` is New folder's, `file` the File menu's title, `checked` the toggle's.
const resolvedWith = (enabled: boolean, file: string, checked = false): NativeMenuBar => ({
  menus: [
    {
      id: 'file',
      items: [
        {
          checked: null,
          chord: { key: 'F7', modifiers: [] },
          enabled,
          id: MAKE_FOLDER_ID,
          kind: 'command',
          title: 'New folder',
        },
        { kind: 'separator' },
        {
          items: [{ checked: null, chord: null, enabled: false, id: OPEN_ID, kind: 'command', title: 'Open' }],
          kind: 'submenu',
          title: 'User commands',
        },
      ],
      title: file,
    },
    {
      id: 'view',
      items: [
        { checked, chord: null, enabled: true, id: TOGGLE_BAR_ID, kind: 'command', title: 'Show the button bar' },
        { item: 'enter-full-screen', kind: 'system' },
      ],
      title: 'View',
    },
  ],
});

const resolved = resolvedWith(true, 'File');
const toggleItem = { checked: false, chord: null, enabled: true, kind: 'command', title: 'Show the button bar' };

// The dictionary and the locale of the store, as the app's provider gives them.
function StoreI18n({ children }: { readonly children: ReactNode }): ReactElement {
  const dictionary = useCore((state) => state.dictionary);
  const locale = useCore((state) => state.snapshot?.locale ?? 'en');

  return (
    <I18nProvider core={dictionary ?? {}} locale={locale}>
      {children}
    </I18nProvider>
  );
}

const wrapper =
  (store: CoreStore) =>
  ({ children }: { readonly children: ReactNode }): ReactElement => (
    <CoreContext value={store}>
      <StoreI18n>{children}</StoreI18n>
    </CoreContext>
  );

const popups = (): readonly Record<string, unknown>[] =>
  calls()
    .filter((call) => call.command === 'popup_menu')
    .map((call) => call.args);

const sentBars = (): readonly unknown[] =>
  calls()
    .filter((call) => call.command === 'set_menu')
    .map((call) => call.args.menu);

// A store with the bar in its snapshot; the dictionary loaded unless `loaded` is false.
const mount = (loaded = true): { readonly api: () => ReturnType<typeof useNativeMenu>; readonly store: CoreStore } => {
  mockCore({ popupMenu: () => null, setMenu: () => null });
  const store = storeWith({ ...snapshot, menu: bar });

  if (loaded) {
    store.dispatch({ dictionary: english, type: 'dictionary-loaded' });
  }

  const { result } = renderHook(() => useNativeMenu(), { wrapper: wrapper(store) });

  return { api: () => result.current, store };
};

describe('useNativeMenu', () => {
  describe('negative cases', () => {
    it('nothing is sent before the dictionary is loaded', () => {
      mount(false);

      expect(sentBars()).toEqual([]);
    });

    it('an unchanged bar is not sent again', async () => {
      const { store } = mount();
      await waitFor(() => {
        expect(sentBars()).toHaveLength(1);
      });

      act(() => {
        store.dispatch({ menu: barWith(true), type: 'menu-changed' });
      });

      expect(sentBars()).toHaveLength(1);
    });

    it('a bar is not sent while the one before is unanswered, and only the newest follows', async () => {
      const answers: (() => void)[] = [];
      mockCore({
        setMenu: () =>
          new Promise<null>((resolve) => {
            answers.push(() => {
              resolve(null);
            });
          }),
      });
      const store = storeWith({ ...snapshot, menu: bar });
      store.dispatch({ dictionary: english, type: 'dictionary-loaded' });
      renderHook(() => useNativeMenu(), { wrapper: wrapper(store) });
      await waitFor(() => {
        expect(sentBars()).toEqual([resolved]);
      });

      act(() => {
        store.dispatch({ menu: barWith(false), type: 'menu-changed' });
        store.dispatch({ menu: barWith(true, true), type: 'menu-changed' });
        store.dispatch({ menu: barWith(false, true), type: 'menu-changed' });
      });

      expect(sentBars()).toEqual([resolved]);
      await act(async () => {
        answers.shift()?.();
        await Promise.resolve();
      });
      await waitFor(() => {
        expect(sentBars()).toEqual([resolved, resolvedWith(false, 'File', true)]);
      });
      await act(async () => {
        answers.shift()?.();
        await Promise.resolve();
      });
      expect(sentBars()).toEqual([resolved, resolvedWith(false, 'File', true)]);
    });

    it('a refused bar is sent again on the next change', async () => {
      let refusals = 1;
      mockCore({
        setMenu: () => {
          if (refusals > 0) {
            refusals -= 1;
            refuse('internal');
          }

          return null;
        },
      });
      const store = storeWith({ ...snapshot, menu: bar });
      store.dispatch({ dictionary: english, type: 'dictionary-loaded' });
      renderHook(() => useNativeMenu(), { wrapper: wrapper(store) });
      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('internal');
      });

      act(() => {
        store.dispatch({ menu: barWith(true), type: 'menu-changed' });
      });

      await waitFor(() => {
        expect(sentBars()).toEqual([resolved, resolved]);
      });
    });

    it('a popup leaves the system items out', async () => {
      const { api } = mount();

      api().popup(bar.menus[1]?.items ?? [], { x: 0, y: 0 });

      await waitFor(() => {
        expect(popups()).toHaveLength(1);
      });
      expect(JSON.stringify(popups()[0])).not.toContain('system');
    });

    it('an empty popup is not shown', async () => {
      const { api } = mount();
      await waitFor(() => {
        expect(sentBars()).toHaveLength(1);
      });

      api().popup([{ item: 'quit', kind: 'system' }, { kind: 'separator' }], { x: 0, y: 0 });
      api().popup([], { x: 0, y: 0 });

      expect(popups()).toEqual([]);
    });

    it('names no act for a foreign id', () => {
      const { api } = mount();

      expect(api().zoneActOf('m:{"act":"eject","zone":4}')).toBeNull();
      expect(api().zoneActOf('p:{"kind":"open"}')).toBeNull();
      expect(api().zoneActOf('{"act":"eject","zone":4}')).toBeNull();
      expect(api().zoneActOf('z:{"kind":"open"}')).toBeNull();
      expect(api().zoneActOf('z:{not json')).toBeNull();
      expect(api().zoneActOf('z:"eject"')).toBeNull();
      expect(api().commandOf('z:{"act":"eject","zone":4}')).toBeNull();
    });

    it('names no act for an unknown act or a broken number', () => {
      const { api } = mount();

      for (const id of [
        'z:{"act":"format","zone":4}',
        'z:{"act":"eject","zone":-1}',
        'z:{"act":"eject","zone":1.5}',
        'z:{"act":"eject","zone":"4"}',
        'z:{"act":"eject"}',
        'z:{"zone":4}',
      ]) {
        expect(api().zoneActOf(id)).toBeNull();
      }
    });

    it('names no favourite act for another prefix, an unknown act, a panel that is not one or a negative id', () => {
      const { api } = mount();

      for (const id of [
        'z:{"act":"open","favourite":2,"panel":"left"}',
        'p:{"act":"open","favourite":2,"panel":"left"}',
        'f:{"act":"delete","favourite":2,"panel":"left"}',
        'f:{"act":"open","favourite":2,"panel":"middle"}',
        'f:{"act":"open","favourite":-1,"panel":"left"}',
        'f:{"act":"open","favourite":1.5,"panel":"left"}',
        'f:{"act":"open","favourite":"2","panel":"left"}',
        'f:{"act":"open","panel":"left"}',
        'f:{not json',
      ]) {
        expect(api().favouriteActOf(id)).toBeNull();
      }
      expect(api().zoneActOf('f:{"act":"open","favourite":2,"panel":"left"}')).toBeNull();
      expect(api().commandOf('f:{"act":"open","favourite":2,"panel":"left"}')).toBeNull();
    });

    it('commandOf of an unknown id is null', async () => {
      const { api } = mount();
      await waitFor(() => {
        expect(sentBars()).toHaveLength(1);
      });

      expect(api().commandOf('m1')).toBeNull();
      expect(api().commandOf('m:{not json')).toBeNull();
      expect(api().commandOf('m:"open"')).toBeNull();
      expect(api().commandOf('{"kind":"open"}')).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('showBar pops up one submenu per menu at the active panel', async () => {
      const { api } = mount();
      const panel = document.createElement('section');

      panel.dataset.panel = 'left';
      panel.getBoundingClientRect = (): DOMRect => new DOMRect(10, 20, 300, 200);
      document.body.append(panel);
      await waitFor(() => {
        expect(sentBars()).toHaveLength(1);
      });

      api().showBar();
      panel.remove();

      await waitFor(() => {
        expect(popups()).toHaveLength(1);
      });
      expect(popups()[0]).toEqual({
        menu: {
          id: 'commands',
          items: [
            {
              items: [
                {
                  checked: null,
                  chord: { key: 'F7', modifiers: [] },
                  enabled: true,
                  id: 'p:{"action":"file-operations.make-folder","kind":"run-action"}',
                  kind: 'command',
                  title: 'New folder',
                },
                { kind: 'separator' },
                {
                  items: [
                    {
                      checked: null,
                      chord: null,
                      enabled: false,
                      id: 'p:{"kind":"open"}',
                      kind: 'command',
                      title: 'Open',
                    },
                  ],
                  kind: 'submenu',
                  title: 'User commands',
                },
              ],
              kind: 'submenu',
              title: 'File',
            },
            { items: [{ ...toggleItem, id: POPUP_TOGGLE_BAR_ID }], kind: 'submenu', title: 'View' },
          ],
          title: '',
        },
        x: 18,
        y: 28,
      });
    });

    it('names a zone act by its zone', async () => {
      const { api } = mount();
      const item = {
        act: 'eject',
        enabled: true,
        kind: 'zone-act',
        title: text('core.zone-act.eject'),
        zone: 4,
      } as const;

      api().popup([item], { x: 1, y: 2 });

      await waitFor(() => {
        expect(popups()).toEqual([
          {
            menu: {
              id: 'commands',
              items: [
                {
                  checked: null,
                  chord: null,
                  enabled: true,
                  id: 'z:{"act":"eject","zone":4}',
                  kind: 'command',
                  title: 'Eject',
                },
              ],
              title: '',
            },
            x: 1,
            y: 2,
          },
        ]);
      });
      expect(api().zoneActOf('z:{"act":"eject","zone":4}')).toEqual({ act: 'eject', zone: 4 });
      expect(api().zoneActOf('z:{"act":"unmount","zone":0}')).toEqual({ act: 'unmount', zone: 0 });
      expect(api().zoneActOf('z:{"act":"mount","zone":12}')).toEqual({ act: 'mount', zone: 12 });
    });

    it("a favourite's item is named by its act, its panel and its favourite", async () => {
      const { api } = mount();
      const item = {
        act: 'open-in-other',
        enabled: true,
        favourite: 3,
        kind: 'favourite',
        panel: 'right',
        title: text('core.zone-act.unmount'),
      } as const;

      api().popup([item], { x: 1, y: 2 });

      const id = 'f:{"act":"open-in-other","favourite":3,"panel":"right"}';
      await waitFor(() => {
        expect(popups()).toEqual([
          {
            menu: {
              id: 'commands',
              items: [{ checked: null, chord: null, enabled: true, id, kind: 'command', title: 'Unmount' }],
              title: '',
            },
            x: 1,
            y: 2,
          },
        ]);
      });
      expect(api().favouriteActOf(id)).toEqual({ act: 'open-in-other', favourite: 3, panel: 'right' });
      expect(api().favouriteActOf('f:{"act":"remove","panel":"left","favourite":0}')).toEqual({
        act: 'remove',
        favourite: 0,
        panel: 'left',
      });
    });

    it('a popup names its items by their commands', async () => {
      const { api } = mount();

      api().popup([bar.menus[1]?.items[0] ?? { kind: 'separator' }], { x: 5, y: 6 });

      await waitFor(() => {
        expect(popups()).toEqual([
          { menu: { id: 'commands', items: [{ ...toggleItem, id: POPUP_TOGGLE_BAR_ID }], title: '' }, x: 5, y: 6 },
        ]);
      });
    });

    it("commandOf finds a popup item's command", () => {
      const { api } = mount();

      expect(api().commandOf(POPUP_TOGGLE_BAR_ID)).toEqual(toggleBar);
    });

    it('the bar is sent resolved, each command item named by its command', async () => {
      mount();

      await waitFor(() => {
        expect(sentBars()).toEqual([resolved]);
      });
    });

    it('a menu-changed sends the bar again', async () => {
      const { store } = mount();
      await waitFor(() => {
        expect(sentBars()).toHaveLength(1);
      });

      act(() => {
        store.dispatch({ menu: barWith(false), type: 'menu-changed' });
      });

      await waitFor(() => {
        expect(sentBars()).toEqual([resolved, resolvedWith(false, 'File')]);
      });
    });

    it('a locale change sends it again', async () => {
      const { store } = mount();
      await waitFor(() => {
        expect(sentBars()).toHaveLength(1);
      });

      act(() => {
        store.dispatch({ locale: 'ru', type: 'locale-changed' });
        store.dispatch({ dictionary: russian, type: 'dictionary-loaded' });
      });

      await waitFor(() => {
        expect(sentBars()).toEqual([resolved, resolvedWith(true, 'Файл')]);
      });
    });

    it("commandOf gives an item's command", async () => {
      const { api } = mount();
      await waitFor(() => {
        expect(sentBars()).toHaveLength(1);
      });

      expect(api().commandOf(MAKE_FOLDER_ID)).toEqual(makeFolder);
      expect(api().commandOf(OPEN_ID)).toEqual({ kind: 'open' });
      expect(api().commandOf(TOGGLE_BAR_ID)).toEqual(toggleBar);
    });

    it('an id of an older bar of another shape still runs its own command', async () => {
      const { api, store } = mount();
      await waitFor(() => {
        expect(sentBars()).toHaveLength(1);
      });
      const quit: MenuBar['menus'][number]['items'][number] = {
        checked: null,
        chord: null,
        command: { kind: 'quit' },
        enabled: true,
        kind: 'command',
        title: text('core.command.quit.name'),
      };

      act(() => {
        store.dispatch({
          menu: { ...bar, menus: bar.menus.map((menu) => ({ ...menu, items: [quit, ...menu.items] })) },
          type: 'menu-changed',
        });
      });

      await waitFor(() => {
        expect(sentBars()).toHaveLength(2);
      });
      expect(api().commandOf(MAKE_FOLDER_ID)).toEqual(makeFolder);
      expect(api().commandOf('m:{"kind":"quit"}')).toEqual({ kind: 'quit' });
    });
  });
});
