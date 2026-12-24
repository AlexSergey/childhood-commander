import { act, fireEvent, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { KeyBinding, KeyChord, KeyCommand, MenuBar, MenuItem } from '../ipc/bindings.generated';
import type { FavouriteActChoice, NativeMenuApi } from './use-native-menu';

import { calls, mockCore, refuse } from '../ipc/mock';
import { type CoreStore, createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import {
  breakdownView,
  FOLDER_ENTRY,
  leftPanel,
  openView,
  pickerView,
  rightPanel,
  snapshot,
  text,
  viewerView,
} from '../test/fixtures';
import { matches, useKeymap } from './use-keymap';

const keymap: readonly KeyBinding[] = [
  { chord: { key: 'ArrowDown', modifiers: [] }, command: { kind: 'move-cursor', to: { kind: 'next' } } },
  { chord: { key: 'Space', modifiers: [] }, command: { kind: 'toggle-select' } },
  { chord: { key: 'Enter', modifiers: [] }, command: { kind: 'open' } },
  { chord: { key: 'Tab', modifiers: [] }, command: { kind: 'switch-panel' } },
  { chord: { key: 'Backspace', modifiers: [] }, command: { kind: 'open-parent' } },
  { chord: { key: 'F2', modifiers: [] }, command: { action: 'demo.peek', kind: 'run-action' } },
  { chord: { key: 'F6', modifiers: ['shift'] }, command: { action: 'demo.move', kind: 'run-action' } },
  { chord: { key: ',', modifiers: ['command'] }, command: { kind: 'open-settings' } },
  { chord: { key: 'p', modifiers: ['shift', 'command'] }, command: { kind: 'open-palette' } },
  { chord: { key: '+', modifiers: [] }, command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: { key: '+', modifiers: ['shift'] }, command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: { key: '-', modifiers: [] }, command: { kind: 'select-by-mask', mode: 'remove' } },
  { chord: { key: '-', modifiers: ['shift'] }, command: { kind: 'select-by-mask', mode: 'remove' } },
  {
    chord: { key: 'ArrowDown', modifiers: ['shift'] },
    command: { how: { kind: 'sweep', to: { kind: 'next' } }, kind: 'select' },
  },
  { chord: { key: 'a', modifiers: ['command'] }, command: { how: { kind: 'all' }, kind: 'select' } },
  { chord: { key: '*', modifiers: [] }, command: { how: { kind: 'invert' }, kind: 'select' } },
  { chord: { key: 'r', modifiers: ['control', 'command'] }, command: { how: { kind: 'restore' }, kind: 'select' } },
  { chord: { key: 'Enter', modifiers: ['option', 'shift'] }, command: { kind: 'size-folders', which: 'all' } },
  { chord: { key: 'Escape', modifiers: [] }, command: { kind: 'cancel-sizing' } },
  { chord: { key: 'F9', modifiers: [] }, command: { kind: 'show-menu' } },
  { chord: { key: 'F1', modifiers: [] }, command: { kind: 'show-keys' } },
  { chord: { key: 'F10', modifiers: [] }, command: { kind: 'quit' } },
  { chord: { key: 'F11', modifiers: [] }, command: { kind: 'toggle-button-bar' } },
  { chord: { key: '1', modifiers: ['control', 'option', 'command'] }, command: { key: 'name', kind: 'sort-by' } },
  { chord: { key: '6', modifiers: ['control', 'option', 'command'] }, command: { key: 'size', kind: 'sort-by' } },
  { chord: { key: '6', modifiers: [] }, command: { kind: 'open-parent' } },
  { chord: { key: 'F10', modifiers: ['shift'] }, command: { kind: 'context-menu' } },
  { chord: { key: 'e', modifiers: ['command'] }, command: { kind: 'eject-zone' } },
  { chord: { key: 'Enter', modifiers: ['control'] }, command: { kind: 'context-menu' } },
  { chord: { key: '[', modifiers: ['command'] }, command: { kind: 'go-back' } },
  { chord: { key: ']', modifiers: ['command'] }, command: { kind: 'go-forward' } },
  { chord: { key: 'h', modifiers: ['command', 'shift'] }, command: { kind: 'open-place', place: 'home' } },
  { chord: { key: 'ArrowRight', modifiers: ['option', 'command'] }, command: { kind: 'open-in-other' } },
  { chord: { key: 'u', modifiers: ['command'] }, command: { kind: 'swap-panels' } },
  { chord: { key: 'ArrowDown', modifiers: ['option', 'command'] }, command: { kind: 'mirror-panel' } },
  { chord: { key: 'l', modifiers: ['control', 'command'] }, command: { kind: 'toggle-linked' } },
  { chord: { key: 'g', modifiers: ['shift', 'command'] }, command: { kind: 'go-to-folder' } },
  {
    chord: { key: 'ArrowDown', modifiers: ['option'] },
    command: { kind: 'show-picker', list: 'history', panel: null },
  },
  { chord: { key: 'F1', modifiers: ['option'] }, command: { kind: 'show-picker', list: 'places', panel: 'left' } },
  { chord: { key: 't', modifiers: ['control', 'command'] }, command: { both: false, kind: 'add-favourite' } },
];

const userCommandKey: KeyBinding = {
  chord: { key: '1', modifiers: ['control'] },
  command: { command: 7, kind: 'run-user-command' },
};

const f2UserMenu: KeyBinding = { chord: { key: 'F2', modifiers: [] }, command: { kind: 'user-menu' } };

const userItems: MenuItem[] = [
  {
    checked: null,
    chord: null,
    command: { command: 1, kind: 'run-user-command' },
    enabled: true,
    kind: 'command',
    title: { args: { name: { kind: 'text', value: 'Write args' } }, key: 'core.command.user.name' },
  },
  {
    items: [],
    kind: 'submenu',
    title: { args: { name: { kind: 'text', value: 'Tools' } }, key: 'core.command.user.name' },
  },
];

const showBar = vi.fn();
const popup = vi.fn();
const onOpenPalette = vi.fn();
const onOpenSettings = vi.fn();
const onShowKeys = vi.fn();
const onQuickFilter = vi.fn();
const onQuickSearchKey = vi.fn<(event: KeyboardEvent, bound: boolean) => boolean>(() => false);

const peek: KeyCommand = { action: 'demo.peek', kind: 'run-action' };
const selectAll: KeyCommand = { how: { kind: 'all' }, kind: 'select' };
const saveSelection: KeyCommand = { kind: 'save-selection' };
const moveToTrash: KeyCommand = { action: 'file-operations.trash', kind: 'run-action' };

// The native menu's ids as `useNativeMenu` gives them: `m1` runs the peek action, `m2` selects all, any other id is
// unknown.
const menu: NativeMenuApi = {
  commandOf: (id) => ({ m1: peek, m2: selectAll, m3: moveToTrash, m4: saveSelection })[id] ?? null,
  favouriteActOf: (id) =>
    (
      ({
        f1: { act: 'open', favourite: 4, panel: 'right' },
        f2: { act: 'open-in-other', favourite: 5, panel: 'left' },
        f3: { act: 'rename', favourite: 6, panel: 'left' },
        f4: { act: 'remove', favourite: 7, panel: 'right' },
      }) satisfies Record<string, FavouriteActChoice>
    )[id] ?? null,
  popup,
  showBar,
  zoneActOf: (id) => (id === 'z1' ? { act: 'eject', zone: 2 } : null),
};

const answers = {
  activatePanel: (): null => null,
  actOnZone: (): null => null,
  askQuit: (): null => null,
  breakdown: (): null => null,
  cancelSizing: (): null => null,
  clearHistory: (): null => null,
  comparePanels: (): null => null,
  contextMenu: (): never[] => [],
  countEntries: (): null => null,
  editFavourites: (): null => null,
  favouriteMenu: (): never[] => [],
  filter: (): null => null,
  filterByMask: (): null => null,
  goBack: (): null => null,
  goForward: (): null => null,
  goToFolder: (): null => null,
  loadSelection: (): null => null,
  mirrorPanel: (): null => null,
  moveCursor: (): null => null,
  openEntry: (): null => null,
  openFavourite: (): null => null,
  openInOther: (): null => null,
  openParent: (): null => null,
  openPlace: (): null => null,
  picker: (): null => null,
  runAction: (): null => null,
  saveSelection: (): null => null,
  select: (): null => null,
  selectByMask: (): null => null,
  sizeFolders: (): null => null,
  sortBy: (): null => null,
  swapPanels: (): null => null,
  toggleFoldersFirst: (): null => null,
  toggleHidden: (): null => null,
  toggleLinked: (): null => null,
  viewer: (): null => null,
  zoneMenu: (): never[] => [],
};

const setup = (overrides: Partial<typeof snapshot> = {}): CoreStore => {
  const store = storeWith({ ...snapshot, keymap: [...keymap], ...overrides });

  renderHook(
    () => {
      useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: false });
    },
    { wrapper: coreWrapper(store) },
  );

  return store;
};

// Elements a test adds to the page; removed after the test, whether it passed or not.
const attached: HTMLElement[] = [];

const attach = (element: HTMLElement): void => {
  document.body.append(element);
  attached.push(element);
};

afterEach(() => {
  onOpenPalette.mockClear();
  onQuickSearchKey.mockReset().mockReturnValue(false);
  onOpenSettings.mockClear();
  onShowKeys.mockClear();
  showBar.mockClear();
  popup.mockClear();
  attached.splice(0).forEach((element) => {
    element.remove();
  });
});

const lastCall = (): unknown => calls().at(-1);
const settled = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

const toggleAgentControl: KeyCommand = { kind: 'toggle-agent-control' };
const toggleDebugJournal: KeyCommand = { kind: 'toggle-debug-journal' };

// A Help menu whose item of `command` is checked as `checked`, in a submenu when `nested`.
const helpWithCheck = (command: KeyCommand, checked: boolean, nested: boolean): MenuBar => {
  const item: MenuItem = {
    checked,
    chord: null,
    command,
    enabled: true,
    kind: 'command',
    title: text(`core.command.${command.kind}.name`),
  };
  const items: MenuItem[] = nested ? [{ items: [item], kind: 'submenu', title: text('core.menu.help') }] : [item];

  return { menus: [{ id: 'help', items, title: text('core.menu.help') }], user: [] };
};

// A tab of a place as the kit draws it: a button marked with its zone.
const attachTab = (zone: number): HTMLElement => {
  const tab = document.createElement('button');

  tab.setAttribute('role', 'tab');
  tab.dataset.zone = String(zone);
  attach(tab);

  return tab;
};

// The hook on a store with the keymap, paused or not; its `runCommand` and the store.
const mount = (
  paused: boolean,
  overrides: Partial<typeof snapshot> = {},
): { readonly run: (command: KeyCommand) => void; readonly store: CoreStore } => {
  const store = storeWith({ ...snapshot, keymap: [...keymap], ...overrides });
  const { result } = renderHook(
    () => useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused }),
    {
      wrapper: coreWrapper(store),
    },
  );

  return { run: result.current.runCommand, store };
};

const chord = (key: string, modifiers: KeyChord['modifiers'] = []): KeyChord => ({ key, modifiers });

describe('matches', () => {
  describe('negative cases', () => {
    it('a chord with a missing modifier does not match', () => {
      expect(matches(new KeyboardEvent('keydown', { key: 'F6' }), chord('F6', ['shift']))).toBe(false);
    });

    it('a key with an extra modifier does not match', () => {
      expect(matches(new KeyboardEvent('keydown', { key: 'F2', metaKey: true }), chord('F2'))).toBe(false);
    });

    it('a letter chord does not match another letter', () => {
      const event = new KeyboardEvent('keydown', { key: 'M', metaKey: true, shiftKey: true });

      expect(matches(event, chord('n', ['shift', 'command']))).toBe(false);
    });
  });

  describe('positive cases', () => {
    it('Space matches the chord written Space', () => {
      expect(matches(new KeyboardEvent('keydown', { key: ' ' }), chord('Space'))).toBe(true);
    });

    it('a letter chord matches its key in either case', () => {
      const shifted = new KeyboardEvent('keydown', { key: 'N', metaKey: true, shiftKey: true });
      const plain = new KeyboardEvent('keydown', { key: 'n', metaKey: true, shiftKey: true });

      expect(matches(shifted, chord('n', ['shift', 'command']))).toBe(true);
      expect(matches(plain, chord('n', ['shift', 'command']))).toBe(true);
    });

    it('matches a key with all its modifiers', () => {
      const event = new KeyboardEvent('keydown', {
        altKey: true,
        ctrlKey: true,
        key: 'a',
        metaKey: true,
        shiftKey: true,
      });

      expect(matches(event, chord('a', ['control', 'option', 'shift', 'command']))).toBe(true);
    });
  });
});

describe('useKeymap', () => {
  describe('negative cases', () => {
    it('Move to Trash chosen in the menu over the viewer, unconfirmed or not, only closes the viewer', async () => {
      mockCore(answers);
      const store = setup({ viewer: viewerView });

      act(() => {
        store.dispatch({ item: 'm3', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { request: { kind: 'close' } }, command: 'viewer' }]);
      });
      await settled();
      expect(calls()).toHaveLength(1);
    });

    it('Save Selection chosen over the viewer closes it and opens no form', async () => {
      mockCore(answers);
      const store = setup({ viewer: viewerView });

      act(() => {
        store.dispatch({ item: 'm4', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { request: { kind: 'close' } }, command: 'viewer' }]);
      });
      await settled();
      expect(calls()).toHaveLength(1);
    });

    it("a user's command chosen over the viewer only closes it", async () => {
      mockCore(answers);
      const { run } = mount(false, { viewer: viewerView });

      act(() => {
        run({ command: 3, kind: 'run-user-command' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { request: { kind: 'close' } }, command: 'viewer' }]);
      });
      await settled();
      expect(calls()).toHaveLength(1);
    });

    it('no key reaches a panel while the viewer is open', () => {
      mockCore(answers);
      setup({ viewer: viewerView });

      for (const init of [{ key: 'F2' }, { key: 'ArrowDown' }, { key: 'Tab' }, { key: 'x' }, { key: 'F9' }]) {
        fireEvent.keyDown(window, init);
      }

      expect(calls()).toEqual([]);
      expect(onQuickSearchKey).not.toHaveBeenCalled();
      expect(showBar).not.toHaveBeenCalled();
    });

    it('an unbound key sends nothing and is left alone', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'q' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('hands no key to the quick search from a text field or a dialog', () => {
      mockCore(answers);
      setup();
      const field = document.createElement('input');
      attach(field);
      fireEvent.keyDown(field, { key: 'a' });
      const dialog = document.createElement('dialog');
      const inside = document.createElement('button');
      dialog.append(inside);
      attach(dialog);
      fireEvent.keyDown(inside, { key: 'a' });

      expect(onQuickSearchKey).not.toHaveBeenCalled();
    });

    it('hands no key to the quick search while paused', () => {
      mockCore(answers);
      mount(true);

      fireEvent.keyDown(window, { key: 'a' });

      expect(onQuickSearchKey).not.toHaveBeenCalled();
    });

    it('hands no key to the quick search while the breakdown is open', () => {
      mockCore(answers);
      setup({ breakdown: breakdownView });

      fireEvent.keyDown(window, { key: 'a' });

      expect(onQuickSearchKey).not.toHaveBeenCalled();
    });

    it('a key in a text field sends nothing', () => {
      mockCore(answers);
      setup();
      const field = document.createElement('input');

      attach(field);
      fireEvent.keyDown(field, { key: 'F2' });

      expect(calls()).toEqual([]);
    });

    it('Command+E in a text field sends nothing', () => {
      mockCore(answers);
      setup();
      const field = document.createElement('input');

      attach(field);
      fireEvent.keyDown(field, { key: 'e', metaKey: true });

      expect(calls()).toEqual([]);
    });

    it.each(['Enter', ' '])('%j on a focused button is left to the button', (key) => {
      mockCore(answers);
      setup();
      const button = document.createElement('button');

      attach(button);
      const notPrevented = fireEvent.keyDown(button, { key });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it.each(['select', 'textarea'])('a key in a %s sends nothing', (tag) => {
      mockCore(answers);
      setup();
      const field = document.createElement(tag);

      attach(field);
      fireEvent.keyDown(field, { key: 'F2' });

      expect(calls()).toEqual([]);
    });

    it('a key in a contenteditable element sends nothing', () => {
      mockCore(answers);
      setup();
      const field = document.createElement('div');

      Object.defineProperty(field, 'isContentEditable', { value: true });
      attach(field);
      fireEvent.keyDown(field, { key: 'F2' });

      expect(calls()).toEqual([]);
    });

    it('sends nothing for Escape while paused (a question is shown)', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      const notPrevented = fireEvent.keyDown(window, { key: 'Escape' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('sends nothing for Escape in a text field', () => {
      mockCore(answers);
      setup();
      const field = document.createElement('input');

      attach(field);
      const notPrevented = fireEvent.keyDown(field, { key: 'Escape' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('sends nothing for Escape inside a dialog', () => {
      mockCore(answers);
      setup();
      const dialog = document.createElement('dialog');
      const button = document.createElement('button');

      dialog.append(button);
      attach(dialog);
      const notPrevented = fireEvent.keyDown(button, { key: 'Escape' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('toggle-select without a cursor sends nothing', () => {
      mockCore(answers);
      setup({ left: { ...leftPanel, cursor: null } });

      fireEvent.keyDown(window, { key: ' ' });

      expect(calls()).toEqual([]);
    });

    it('Meta+A in a text field sends nothing and leaves the key to the field', () => {
      mockCore(answers);
      setup();
      const field = document.createElement('input');

      attach(field);
      const notPrevented = fireEvent.keyDown(field, { key: 'a', metaKey: true });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('a select key while paused sends nothing', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      const notPrevented = fireEvent.keyDown(window, { key: 'a', metaKey: true });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('runs nothing for load-selection without a cursor', () => {
      mockCore(answers);
      const { run } = mount(false, { left: { ...leftPanel, cursor: null } });

      run({ kind: 'load-selection' });

      expect(calls()).toEqual([]);
    });

    it('runs nothing for save-selection while paused', () => {
      mockCore(answers);
      const { run } = mount(true);

      run({ kind: 'save-selection' });

      expect(calls()).toEqual([]);
    });

    it('open without a cursor sends nothing', () => {
      mockCore(answers);
      setup({ left: { ...leftPanel, cursor: null } });

      fireEvent.keyDown(window, { key: 'Enter' });

      expect(calls()).toEqual([]);
    });

    it('open-in-other without a cursor sends nothing', () => {
      mockCore(answers);
      setup({ left: { ...leftPanel, cursor: null } });

      fireEvent.keyDown(window, { altKey: true, key: 'ArrowRight', metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('a key while a module view is open sends nothing', () => {
      mockCore(answers);
      const store = setup();

      store.dispatch({ content: openView.content, module: 'demo', type: 'module-shows', view: 7 });
      const notPrevented = fireEvent.keyDown(window, { key: 'F2' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('command-comma never sends a command to the core', () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: ',', metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('Shift+Meta+P while paused opens nothing', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      fireEvent.keyDown(window, { key: 'P', metaKey: true, shiftKey: true });

      expect(onOpenPalette).not.toHaveBeenCalled();
      expect(calls()).toEqual([]);
    });

    it('sends nothing for toggle-button-bar while paused', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      fireEvent.keyDown(window, { key: 'F11' });

      expect(calls()).toEqual([]);
    });

    it('sends nothing for ⌃⌥⌘6 while paused', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      fireEvent.keyDown(window, { altKey: true, code: 'Digit6', ctrlKey: true, key: '¶', metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('6 alone is not ⌃⌥⌘6', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { code: 'Digit6', key: '6' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left' }, command: 'open_parent' }]);
      });
    });

    it('runs no eject while paused', () => {
      mockCore(answers);
      const { run } = mount(true);

      run({ kind: 'eject-zone' });

      expect(calls()).toEqual([]);
    });

    it("runs no favourite's act while paused", () => {
      mockCore(answers);
      const { store } = mount(true);

      act(() => {
        store.dispatch({ item: 'f1', type: 'menu-activated' });
      });

      expect(calls()).toEqual([]);
    });

    it('runs no zone act while paused', () => {
      mockCore(answers);
      const { store } = mount(true);

      act(() => {
        store.dispatch({ item: 'z1', type: 'menu-activated' });
      });

      expect(calls()).toEqual([]);
    });

    it('leaves Enter on a tab to the tab', () => {
      mockCore(answers);
      setup();
      const tab = attachTab(2);

      const notPrevented = fireEvent.keyDown(tab, { key: 'Enter' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
      expect(popup).not.toHaveBeenCalled();
    });

    it('asks to eject once while the key is held', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'e', metaKey: true, repeat: true });

      expect(notPrevented).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('swaps the panels once while the key is held', () => {
      mockCore(answers);
      setup({
        ...snapshot,
        keymap: [{ chord: { key: 'u', modifiers: ['command'] }, command: { kind: 'swap-panels' } }],
      });

      const notPrevented = fireEvent.keyDown(window, { key: 'u', metaKey: true, repeat: true });

      expect(notPrevented).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('sends nothing for a repeated ⌃⌥⌘6 but still takes the key', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, {
        altKey: true,
        code: 'Digit6',
        ctrlKey: true,
        key: '¶',
        metaKey: true,
        repeat: true,
      });

      expect(notPrevented).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('sends nothing for a repeated key bound to toggle-folders-first but still takes the key', () => {
      mockCore({ ...answers, toggleFoldersFirst: () => null });
      const binding: KeyBinding = { chord: { key: 'F12', modifiers: [] }, command: { kind: 'toggle-folders-first' } };
      renderHook(
        () => {
          useKeymap({
            menu,
            onOpenPalette,
            onOpenSettings,
            onQuickFilter,
            onQuickSearchKey,
            onShowKeys,
            paused: false,
          });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [binding] })) },
      );

      const notPrevented = fireEvent.keyDown(window, { key: 'F12', repeat: true });

      expect(notPrevented).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('sends nothing for a repeated key bound to toggle-hidden but still takes the key', () => {
      mockCore({ ...answers, toggleHidden: () => null });
      const binding: KeyBinding = { chord: { key: 'F12', modifiers: [] }, command: { kind: 'toggle-hidden' } };
      renderHook(
        () => {
          useKeymap({
            menu,
            onOpenPalette,
            onOpenSettings,
            onQuickFilter,
            onQuickSearchKey,
            onShowKeys,
            paused: false,
          });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [binding] })) },
      );

      const notPrevented = fireEvent.keyDown(window, { key: 'F12', repeat: true });

      expect(notPrevented).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('sends nothing for toggle-button-bar without a provider (no setting key)', () => {
      mockCore(answers);
      setup({ buttons: { buttons: [], setting: '', shown: false } });

      fireEvent.keyDown(window, { key: 'F11' });

      expect(calls()).toEqual([]);
    });

    it("sends nothing for a user command's key while paused", () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap, userCommandKey] })) },
      );

      fireEvent.keyDown(window, { ctrlKey: true, key: '1' });

      expect(calls()).toEqual([]);
    });

    it('F10 while paused sends nothing', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      fireEvent.keyDown(window, { key: 'F10' });

      expect(calls()).toEqual([]);
    });

    it('sends nothing for Shift+F10 while paused', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      fireEvent.keyDown(window, { key: 'F10', shiftKey: true });

      expect(calls()).toEqual([]);
      expect(popup).not.toHaveBeenCalled();
    });

    it('F9 while paused pops nothing up', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      fireEvent.keyDown(window, { key: 'F9' });

      expect(showBar).not.toHaveBeenCalled();
      expect(calls()).toEqual([]);
    });

    it('F2 with no user command pops nothing up', () => {
      mockCore(answers);
      setup({ keymap: [f2UserMenu], menu: { menus: [], user: [] } });

      const notPrevented = fireEvent.keyDown(window, { key: 'F2' });

      expect(notPrevented).toBe(false);
      expect(popup).not.toHaveBeenCalled();
      expect(calls()).toEqual([]);
    });

    it('F2 while paused does nothing', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        {
          wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [f2UserMenu], menu: { menus: [], user: userItems } })),
        },
      );

      fireEvent.keyDown(window, { key: 'F2' });

      expect(popup).not.toHaveBeenCalled();
      expect(calls()).toEqual([]);
    });

    it('a command of an unknown kind runs nothing and throws nothing', () => {
      mockCore(answers);
      const { run } = mount(false);

      expect(() => {
        run({ kind: 'from-the-future' } as unknown as KeyCommand);
      }).not.toThrow();
      expect(calls()).toEqual([]);
    });

    it('a key while paused sends nothing and calls nothing', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      const notPrevented = fireEvent.keyDown(window, { key: ',', metaKey: true });
      fireEvent.keyDown(window, { key: 'F2' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
      expect(onOpenSettings).not.toHaveBeenCalled();
    });

    it('sends nothing for + while paused (a question is shown)', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ menu, onOpenPalette, onOpenSettings, onQuickFilter, onQuickSearchKey, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      const notPrevented = fireEvent.keyDown(window, { key: '+' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('does nothing before the snapshot', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({
            menu,
            onOpenPalette,
            onOpenSettings,
            onQuickFilter,
            onQuickSearchKey,
            onShowKeys,
            paused: false,
          });
        },
        { wrapper: coreWrapper(createCoreStore()) },
      );

      fireEvent.keyDown(window, { key: 'F2' });

      expect(calls()).toEqual([]);
    });

    it('open-parent with no snapshot sends nothing', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({
            menu,
            onOpenPalette,
            onOpenSettings,
            onQuickFilter,
            onQuickSearchKey,
            onShowKeys,
            paused: false,
          });
        },
        { wrapper: coreWrapper(createCoreStore()) },
      );

      fireEvent.keyDown(window, { key: 'Backspace' });

      expect(calls()).toEqual([]);
    });

    it('runCommand does nothing while paused', () => {
      mockCore(answers);
      const { run } = mount(true);

      run(peek);

      expect(calls()).toEqual([]);
    });

    it('runCommand does nothing while a module view is open', () => {
      mockCore(answers);
      const { run, store } = mount(false);

      store.dispatch({ content: openView.content, module: 'demo', type: 'module-shows', view: 7 });
      run(peek);

      expect(calls()).toEqual([]);
    });

    it('runs nothing for compare-panels while paused', () => {
      mockCore(answers);
      const { run } = mount(true);

      run({ kind: 'compare-panels' });

      expect(calls()).toEqual([]);
    });

    it('a menu activation of an unknown id runs nothing', () => {
      mockCore(answers);
      const { store } = mount(false);

      act(() => {
        store.dispatch({ item: 'm9', type: 'menu-activated' });
      });

      expect(calls()).toEqual([]);
    });

    it('a key while the breakdown is open is left to the breakdown', () => {
      mockCore(answers);
      setup({ breakdown: breakdownView });

      const notPrevented = fireEvent.keyDown(window, { key: 'Backspace' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('keys reach no command while the picker is open', () => {
      mockCore(answers);
      setup({ picker: pickerView });

      const notPrevented = fireEvent.keyDown(window, { key: 'Backspace' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('hands no key to the quick search while the picker is open', () => {
      mockCore(answers);
      setup({ picker: pickerView });

      fireEvent.keyDown(window, { key: 'a' });

      expect(onQuickSearchKey).not.toHaveBeenCalled();
    });

    it('a menu activation while paused runs nothing', () => {
      mockCore(answers);
      const { store } = mount(true);

      act(() => {
        store.dispatch({ item: 'm1', type: 'menu-activated' });
      });

      expect(calls()).toEqual([]);
    });

    it('turns agent control on when the bar has no check for it', async () => {
      mockCore({ ...answers, setAgentControl: () => null });
      const { run } = mount(false);

      run(toggleAgentControl);

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { on: true }, command: 'set_agent_control' }]);
      });
    });

    it('shows a refused switch in the notice line', async () => {
      mockCore({ ...answers, setAgentControl: () => refuse('control-unavailable') });
      const { run, store } = mount(false);

      run(toggleAgentControl);

      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('control-unavailable');
      });
    });

    it('a refused key command shows in the state, not as an exception', async () => {
      mockCore({ ...answers, runAction: () => refuse('action-unavailable') });
      const store = setup();

      fireEvent.keyDown(window, { key: 'F2' });

      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('action-unavailable');
      });
    });
  });

  describe('positive cases', () => {
    it('quit sends ask_quit', async () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'F10' });

      expect(notPrevented).toBe(false);
      await waitFor(() => {
        expect(lastCall()).toEqual({ args: {}, command: 'ask_quit' });
      });
    });

    it("Shift+F10 asks the cursor's context menu and pops it up under the row", async () => {
      const items: MenuItem[] = [{ kind: 'separator' }];
      mockCore({ ...answers, contextMenu: () => items });
      const panel = document.createElement('section');
      const row = document.createElement('li');

      panel.dataset.panel = 'left';
      row.setAttribute('role', 'option');
      row.setAttribute('aria-selected', 'true');
      row.getBoundingClientRect = (): DOMRect => new DOMRect(10, 100, 200, 24);
      panel.append(row);
      attach(panel);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'F10', shiftKey: true });

      expect(notPrevented).toBe(false);
      await waitFor(() => {
        expect(popup).toHaveBeenCalledWith(items, { x: 10, y: 124 });
      });
      expect(lastCall()).toEqual({ args: { entry: FOLDER_ENTRY.id, panel: 'left' }, command: 'context_menu' });
    });

    it("Shift+F10 on an empty folder asks the background's menu", async () => {
      mockCore(answers);
      setup({ left: { ...leftPanel, cursor: null } });

      fireEvent.keyDown(window, { key: 'F10', shiftKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { entry: null, panel: 'left' }, command: 'context_menu' });
      });
    });

    it('the same choice with the viewer closed moves to the trash', async () => {
      mockCore(answers);
      const store = setup({ viewer: viewerView });

      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: null });
        store.dispatch({ item: 'm3', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { action: 'file-operations.trash', panel: 'left' }, command: 'run_action' }]);
      });
    });

    it('Save Selection chosen again with the viewer closed opens its form', async () => {
      mockCore(answers);
      const store = setup({ viewer: viewerView });

      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: null });
        store.dispatch({ item: 'm4', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left' }, command: 'save_selection' }]);
      });
    });

    it('a held quick view key toggles it once', async () => {
      mockCore(answers);
      setup({ keymap: [{ chord: { key: 'F3', modifiers: ['shift'] }, command: { kind: 'quick-view' } }] });

      expect(fireEvent.keyDown(window, { key: 'F3', repeat: true, shiftKey: true })).toBe(false);
      fireEvent.keyDown(window, { key: 'F3', shiftKey: true });
      fireEvent.keyDown(window, { key: 'F3', repeat: true, shiftKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { request: { kind: 'toggle-quick-view' } }, command: 'viewer' }]);
      });
    });

    it('view opens the entry under the cursor', async () => {
      mockCore(answers);
      setup({ keymap: [{ chord: { key: 'F3', modifiers: [] }, command: { kind: 'view' } }] });

      expect(fireEvent.keyDown(window, { key: 'F3' })).toBe(false);

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { request: { kind: 'open', panel: 'left' } }, command: 'viewer' });
      });
    });

    it("a menu's choice closes the viewer first", async () => {
      mockCore(answers);
      const store = setup({ viewer: viewerView });

      act(() => {
        store.dispatch({ item: 'm2', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { request: { kind: 'close' } }, command: 'viewer' },
          { args: { panel: 'left', request: selectAll.how }, command: 'select' },
        ]);
      });
    });

    it('F2 pops the user menu up at the active panel', () => {
      mockCore(answers);
      const panel = document.createElement('section');

      panel.dataset.panel = 'left';
      panel.getBoundingClientRect = (): DOMRect => new DOMRect(20, 50, 300, 400);
      attach(panel);
      setup({ keymap: [f2UserMenu], menu: { menus: [], user: userItems } });

      const notPrevented = fireEvent.keyDown(window, { key: 'F2' });

      expect(notPrevented).toBe(false);
      expect(popup).toHaveBeenCalledWith(userItems, { x: 28, y: 58 });
      expect(calls()).toEqual([]);
    });

    it('show-menu calls showBar and sends nothing to the core', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'F9' });

      expect(notPrevented).toBe(false);
      expect(showBar).toHaveBeenCalledTimes(1);
      expect(calls()).toEqual([]);
    });

    it('open-palette calls onOpenPalette', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'P', metaKey: true, shiftKey: true });

      expect(notPrevented).toBe(false);
      expect(onOpenPalette).toHaveBeenCalledTimes(1);
      expect(calls()).toEqual([]);
    });

    it('command-comma calls onOpenSettings', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: ',', metaKey: true });

      expect(notPrevented).toBe(false);
      expect(onOpenSettings).toHaveBeenCalledTimes(1);
    });

    it('show-keys calls onShowKeys and sends nothing', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'F1' });

      expect(notPrevented).toBe(false);
      expect(onShowKeys).toHaveBeenCalledTimes(1);
      expect(calls()).toEqual([]);
    });

    it('the keymap opens the entry at the cursor', async () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'Enter' });

      expect(notPrevented).toBe(false);
      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { entry: FOLDER_ENTRY.id, panel: 'left' }, command: 'open_entry' });
      });
    });

    it('a key on a plain element is matched like any other', async () => {
      mockCore(answers);
      setup();
      const element = document.createElement('div');

      attach(element);
      fireEvent.keyDown(element, { key: 'Tab' });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'right' }, command: 'activate_panel' });
      });
    });

    it('another key on a focused button is matched like any other', async () => {
      mockCore(answers);
      setup();
      const button = document.createElement('button');

      attach(button);
      fireEvent.keyDown(button, { key: 'Tab' });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'right' }, command: 'activate_panel' });
      });
    });

    it('Backspace sends open-parent on the active panel', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { key: 'Backspace' });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'right' }, command: 'open_parent' });
      });
    });

    it('sends go_back for ⌘[ on the active panel', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { key: '[', metaKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'right' }, command: 'go_back' });
      });
    });

    it('sends go_forward for ⌘]', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: ']', metaKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'left' }, command: 'go_forward' });
      });
    });

    it('sends open_place with home for ⇧⌘H', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: 'H', metaKey: true, shiftKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'left', place: 'home' }, command: 'open_place' });
      });
    });

    it('sends go_to_folder for the active panel on ⇧⌘G', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { key: 'G', metaKey: true, shiftKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'right' }, command: 'go_to_folder' });
      });
    });

    it('sends picker to open the history of the active panel on ⌥↓', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { altKey: true, key: 'ArrowDown' });

      await waitFor(() => {
        expect(lastCall()).toEqual({
          args: { request: { kind: 'open', list: 'history', panel: 'right' } },
          command: 'picker',
        });
      });
    });

    it('sends picker to open the places of the panel the command names on ⌥F1', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { altKey: true, key: 'F1' });

      await waitFor(() => {
        expect(lastCall()).toEqual({
          args: { request: { kind: 'open', list: 'places', panel: 'left' } },
          command: 'picker',
        });
      });
    });

    it('sends toggle_linked for ⌃⌘L', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { ctrlKey: true, key: 'l', metaKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: {}, command: 'toggle_linked' });
      });
    });

    it('sends swap_panels for ⌘U', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: 'u', metaKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: {}, command: 'swap_panels' });
      });
    });

    it('sends open_in_other on the active panel for ⌥⌘→', async () => {
      mockCore(answers);
      setup({ active: 'right', right: { ...leftPanel, folder: rightPanel.folder } });

      fireEvent.keyDown(window, { altKey: true, key: 'ArrowRight', metaKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'right' }, command: 'open_in_other' });
      });
    });

    it('sends mirror_panel on the active panel for ⌥⌘↓', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { altKey: true, key: 'ArrowDown', metaKey: true });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'left' }, command: 'mirror_panel' });
      });
    });

    it('Tab activates the other panel', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: 'Tab' });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { panel: 'right' }, command: 'activate_panel' });
      });
    });

    it('F2 runs the bound action on the active panel', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { key: 'F2' });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { action: 'demo.peek', panel: 'right' }, command: 'run_action' });
      });
    });

    it("Space on a focused button that refused its own press is the keymap's select", async () => {
      mockCore(answers);
      setup();
      const button = document.createElement('button');
      button.addEventListener('keydown', (event) => {
        event.preventDefault();
      });

      attach(button);
      fireEvent.keyDown(button, { key: ' ' });

      await waitFor(() => {
        expect(calls()).toEqual([
          {
            args: { panel: 'left', request: { entry: FOLDER_ENTRY.id, kind: 'toggle-by-key' } },
            command: 'select',
          },
        ]);
      });
    });

    it('Space sends select toggle-by-key with the cursor', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: ' ' });

      await waitFor(() => {
        expect(calls()).toEqual([
          {
            args: { panel: 'left', request: { entry: FOLDER_ENTRY.id, kind: 'toggle-by-key' } },
            command: 'select',
          },
        ]);
      });
    });

    it('Meta+A outside a field sends select all once and takes the key', async () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'a', metaKey: true });

      expect(notPrevented).toBe(false);
      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left', request: { kind: 'all' } }, command: 'select' }]);
      });
    });

    it('a choice of the Selection menu item select all sends select all once', async () => {
      mockCore(answers);
      const { store } = mount(false);

      act(() => {
        store.dispatch({ item: 'm2', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left', request: { kind: 'all' } }, command: 'select' }]);
      });
    });

    it('Shift+ArrowDown sends select sweep next', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { key: 'ArrowDown', shiftKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { panel: 'right', request: { kind: 'sweep', to: { kind: 'next' } } }, command: 'select' },
        ]);
      });
    });

    it('keypad * sends select invert', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: '*' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left', request: { kind: 'invert' } }, command: 'select' }]);
      });
    });

    it('Control+Meta+R sends select restore', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { ctrlKey: true, key: 'r', metaKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left', request: { kind: 'restore' } }, command: 'select' }]);
      });
    });

    it('moves the cursor and toggles the selection on the active panel', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: 'ArrowDown' });
      fireEvent.keyDown(window, { key: ' ' });

      await waitFor(() => {
        expect(calls().map((call) => call.command)).toEqual(['move_cursor', 'select']);
      });
    });

    it('sends select_by_mask add for + and Shift and +', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { key: '+' });
      fireEvent.keyDown(window, { key: '+', shiftKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { mode: 'add', panel: 'right' }, command: 'select_by_mask' },
          { args: { mode: 'add', panel: 'right' }, command: 'select_by_mask' },
        ]);
      });
    });

    it('a key bound to a user command sends run_user_command on the active panel', async () => {
      mockCore({ ...answers, runUserCommand: (): null => null });
      setup({ active: 'right', keymap: [...keymap, userCommandKey] });

      fireEvent.keyDown(window, { ctrlKey: true, key: '1' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { command: 7, panel: 'right' }, command: 'run_user_command' }]);
      });
    });

    it("toggle-button-bar sends update_setting with the bar's key and the opposite value", async () => {
      mockCore({ ...answers, updateSetting: (): null => null });
      setup({ buttons: { buttons: [], setting: 'commands.button-bar', shown: false } });

      fireEvent.keyDown(window, { key: 'F11' });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { update: { key: 'commands.button-bar', value: true } }, command: 'update_setting' },
        ]);
      });
    });

    it('sends size_folders all for Option Shift Enter', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { altKey: true, key: 'Enter', shiftKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left', which: 'all' }, command: 'size_folders' }]);
      });
    });

    it('sends sort_by size for ⌃⌥⌘6', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { altKey: true, code: 'Digit6', ctrlKey: true, key: '¶', metaKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { key: 'size', panel: 'right' }, command: 'sort_by' }]);
      });
    });

    it('sends sort_by name for ⌃⌥⌘1 whatever character Option types', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { altKey: true, code: 'Digit1', ctrlKey: true, key: '¡', metaKey: true });
      fireEvent.keyDown(window, { altKey: true, code: 'Digit1', ctrlKey: true, key: '1', metaKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { key: 'name', panel: 'left' }, command: 'sort_by' },
          { args: { key: 'name', panel: 'left' }, command: 'sort_by' },
        ]);
      });
    });

    it("turns agent control on and off by the menu's check", async () => {
      mockCore({ ...answers, setAgentControl: () => null });
      const unchecked = mount(false, { menu: helpWithCheck(toggleAgentControl, false, false) });
      const checked = mount(false, { menu: helpWithCheck(toggleAgentControl, true, true) });

      unchecked.run(toggleAgentControl);
      await waitFor(() => {
        expect(calls()).toEqual([{ args: { on: true }, command: 'set_agent_control' }]);
      });
      checked.run(toggleAgentControl);

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { on: true }, command: 'set_agent_control' },
          { args: { on: false }, command: 'set_agent_control' },
        ]);
      });
    });

    it("turns the debug journal on and off by the menu's check", async () => {
      mockCore({ ...answers, setDebugJournal: () => null });
      const unchecked = mount(false, { menu: helpWithCheck(toggleDebugJournal, false, false) });
      const checked = mount(false, { menu: helpWithCheck(toggleDebugJournal, true, true) });

      unchecked.run(toggleDebugJournal);
      await waitFor(() => {
        expect(calls()).toEqual([{ args: { on: true }, command: 'set_debug_journal' }]);
      });
      checked.run(toggleDebugJournal);

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { on: true }, command: 'set_debug_journal' },
          { args: { on: false }, command: 'set_debug_journal' },
        ]);
      });
    });

    it("sends toggle_folders_first from the menu's item", async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'toggle-folders-first' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: {}, command: 'toggle_folders_first' }]);
      });
    });

    it('hands an app key to the quick search before its binding', () => {
      mockCore(answers);
      setup();
      onQuickSearchKey.mockReturnValue(true);

      const notPrevented = fireEvent.keyDown(window, { key: 'Backspace' });

      expect(onQuickSearchKey).toHaveBeenCalledWith(expect.objectContaining({ key: 'Backspace' }), true);
      expect(notPrevented).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('tells the quick search whether a binding matches the key', () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: 'q' });

      expect(onQuickSearchKey).toHaveBeenCalledWith(expect.objectContaining({ key: 'q' }), false);
    });

    it('a bound key with ⌘ reaches its command while a text is typed', async () => {
      mockCore(answers);
      setup({
        keymap: [...keymap, { chord: { key: 'Backspace', modifiers: ['command'] }, command: { kind: 'open-parent' } }],
      });

      fireEvent.keyDown(window, { key: 'Backspace', metaKey: true });

      expect(onQuickSearchKey).toHaveBeenCalledWith(expect.objectContaining({ key: 'Backspace', metaKey: true }), true);
      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left' }, command: 'open_parent' }]);
      });
    });

    it('runs the binding when the quick search does not take the key', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: 'Backspace' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left' }, command: 'open_parent' }]);
      });
    });

    it('quick-filter asks the bar of the active panel', () => {
      mockCore(answers);
      const { run } = mount(false, { active: 'right' });

      run({ kind: 'quick-filter' });

      expect(onQuickFilter).toHaveBeenCalledWith('right');
      expect(calls()).toEqual([]);
    });

    it('filter-by-mask and clear-filters send their commands', async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'filter-by-mask' });
      run({ kind: 'clear-filters' });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { panel: 'left' }, command: 'filter_by_mask' },
          { args: { panel: 'left', request: { kind: 'clear-all' } }, command: 'filter' },
        ]);
      });
    });

    it("sends toggle_hidden from the menu's item", async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'toggle-hidden' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: {}, command: 'toggle_hidden' }]);
      });
    });

    it("pops up a favourite tab's menu for the context menu's key, once while it is held", async () => {
      const items: MenuItem[] = [
        { act: 'remove', enabled: true, favourite: 3, kind: 'favourite', panel: 'right', title: text('core.x') },
      ];
      mockCore({ ...answers, favouriteMenu: () => items });
      setup();
      const panel = document.createElement('section');
      const tab = document.createElement('button');
      panel.dataset.panel = 'right';
      tab.dataset.favourite = '3';
      panel.append(tab);
      attach(panel);

      const notPrevented = fireEvent.keyDown(tab, { key: 'F10', shiftKey: true });
      fireEvent.keyDown(tab, { key: 'F10', repeat: true, shiftKey: true });

      expect(notPrevented).toBe(false);
      await waitFor(() => {
        expect(popup).toHaveBeenCalledWith(items, { x: 0, y: 0 });
      });
      expect(calls()).toEqual([{ args: { favourite: 3, panel: 'right' }, command: 'favourite_menu' }]);
    });

    it.each([
      ['⇧F10', { key: 'F10', shiftKey: true }],
      ['⌃Enter', { ctrlKey: true, key: 'Enter' }],
    ])("pops up the tab's menu for the context menu's key %s", async (_name, press) => {
      const eject = text('core.zone-act.eject');
      const items: MenuItem[] = [{ act: 'eject', enabled: true, kind: 'zone-act', title: eject, zone: 2 }];
      mockCore({ ...answers, zoneMenu: () => items });
      setup();
      const tab = attachTab(2);

      const notPrevented = fireEvent.keyDown(tab, press);

      expect(notPrevented).toBe(false);
      await waitFor(() => {
        expect(popup).toHaveBeenCalledWith(items, { x: 0, y: 0 });
      });
      expect(calls()).toEqual([{ args: { zone: 2 }, command: 'zone_menu' }]);
    });

    it("sends edit_favourites to add the active panel's folder for ⌃⌘T", async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { ctrlKey: true, key: 't', metaKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { edit: { both: false, kind: 'add', panel: 'right' } }, command: 'edit_favourites' },
        ]);
      });
    });

    it.each([
      ['f1', { args: { favourite: 4, panel: 'right', target: 'this-panel' }, command: 'open_favourite' }],
      ['f2', { args: { favourite: 5, panel: 'left', target: 'other-panel' }, command: 'open_favourite' }],
      ['f3', { args: { edit: { favourite: 6, kind: 'rename' } }, command: 'edit_favourites' }],
      ['f4', { args: { edit: { favourite: 7, kind: 'remove' } }, command: 'edit_favourites' }],
    ])("runs a chosen favourite's act %s", async (item, sent) => {
      mockCore(answers);
      const { store } = mount(false);

      act(() => {
        store.dispatch({ item, type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([sent]);
      });
    });

    it('runs a chosen zone act', async () => {
      mockCore(answers);
      const { store } = mount(false);

      act(() => {
        store.dispatch({ item: 'z1', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { act: 'eject', zone: 2 }, command: 'act_on_zone' }]);
      });
    });

    it("sends act_on_zone for eject-zone with the active panel's zone", async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { key: 'e', metaKey: true });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { act: 'eject', zone: 2 }, command: 'act_on_zone' }]);
      });
    });

    it('sends cancel_sizing for Escape', async () => {
      mockCore(answers);
      setup({ active: 'right' });

      fireEvent.keyDown(window, { key: 'Escape' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'right' }, command: 'cancel_sizing' }]);
      });
    });

    it("sends compare_panels for the menu's compare-panels", async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'compare-panels' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: {}, command: 'compare_panels' }]);
      });
    });

    it("sends load_selection with the cursor for the menu's load-selection", async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'load-selection' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { entry: FOLDER_ENTRY.id, panel: 'left' }, command: 'load_selection' }]);
      });
    });

    it("sends save_selection for the menu's save-selection", async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'save-selection' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left' }, command: 'save_selection' }]);
      });
    });

    it('runs count_entries from the menu', async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'count-entries' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { panel: 'left' }, command: 'count_entries' }]);
      });
    });

    it('sends clear_history for the command from the menu', async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'clear-history' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: {}, command: 'clear_history' }]);
      });
    });

    it('sends select_by_mask remove for -', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: '-' });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { mode: 'remove', panel: 'left' }, command: 'select_by_mask' });
      });
    });

    it('show-breakdown sends breakdown show on the active panel', async () => {
      mockCore(answers);
      const { run } = mount(false);

      run({ kind: 'show-breakdown' });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { request: { kind: 'show', panel: 'left' } }, command: 'breakdown' }]);
      });
    });

    it('a menu activation while the breakdown is open closes it, then runs', async () => {
      mockCore(answers);
      const { store } = mount(false, { breakdown: breakdownView });

      act(() => {
        store.dispatch({ item: 'm1', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { request: { kind: 'close' } }, command: 'breakdown' },
          { args: { action: 'demo.peek', panel: 'left' }, command: 'run_action' },
        ]);
      });
    });

    it('a menu activation while the picker is open closes it, then runs', async () => {
      mockCore(answers);
      const { store } = mount(false, { picker: pickerView });

      act(() => {
        store.dispatch({ item: 'm1', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { request: { kind: 'close' } }, command: 'picker' },
          { args: { action: 'demo.peek', panel: 'left' }, command: 'run_action' },
        ]);
      });
    });

    it('runCommand sends the command of a run-action', async () => {
      mockCore(answers);
      const { run } = mount(false);

      run(peek);

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { action: 'demo.peek', panel: 'left' }, command: 'run_action' }]);
      });
    });

    it("a menu activation runs the item's command", async () => {
      mockCore(answers);
      const { store } = mount(false);

      act(() => {
        store.dispatch({ item: 'm1', type: 'menu-activated' });
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { action: 'demo.peek', panel: 'left' }, command: 'run_action' }]);
      });
    });

    it('stops listening when the hook unmounts', () => {
      mockCore(answers);
      const store = storeWith({ ...snapshot, keymap: [...keymap] });
      const { unmount } = renderHook(
        () => {
          useKeymap({
            menu,
            onOpenPalette,
            onOpenSettings,
            onQuickFilter,
            onQuickSearchKey,
            onShowKeys,
            paused: false,
          });
        },
        { wrapper: coreWrapper(store) },
      );

      unmount();
      fireEvent.keyDown(window, { key: 'F2' });

      expect(calls()).toEqual([]);
    });
  });
});
