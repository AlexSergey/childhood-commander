import { act, fireEvent, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { KeyBinding, KeyChord, KeyCommand, MenuItem } from '../ipc/bindings.generated';
import type { NativeMenuApi } from './use-native-menu';

import { calls, mockCore, refuse } from '../ipc/mock';
import { type CoreStore, createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { FOLDER_ENTRY, leftPanel, openView, snapshot } from '../test/fixtures';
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
  { chord: { key: 'F9', modifiers: [] }, command: { kind: 'show-menu' } },
  { chord: { key: 'F1', modifiers: [] }, command: { kind: 'show-keys' } },
  { chord: { key: 'F10', modifiers: [] }, command: { kind: 'quit' } },
  { chord: { key: 'F11', modifiers: [] }, command: { kind: 'toggle-button-bar' } },
  { chord: { key: 'F10', modifiers: ['shift'] }, command: { kind: 'context-menu' } },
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

const peek: KeyCommand = { action: 'demo.peek', kind: 'run-action' };

// The native menu's ids as `useNativeMenu` gives them: `m1` runs the peek action, any other id is unknown.
const menu: NativeMenuApi = {
  commandOf: (id) => (id === 'm1' ? peek : null),
  popup,
  showBar,
};

const answers = {
  activatePanel: (): null => null,
  askQuit: (): null => null,
  contextMenu: (): never[] => [],
  moveCursor: (): null => null,
  openEntry: (): null => null,
  openParent: (): null => null,
  runAction: (): null => null,
  selectByMask: (): null => null,
  toggleSelect: (): null => null,
};

const setup = (overrides: Partial<typeof snapshot> = {}): CoreStore => {
  const store = storeWith({ ...snapshot, keymap: [...keymap], ...overrides });

  renderHook(
    () => {
      useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: false });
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
  onOpenSettings.mockClear();
  onShowKeys.mockClear();
  showBar.mockClear();
  popup.mockClear();
  attached.splice(0).forEach((element) => {
    element.remove();
  });
});

const lastCall = (): unknown => calls().at(-1);

// The hook on a store with the keymap, paused or not; its `runCommand` and the store.
const mount = (paused: boolean): { readonly run: (command: KeyCommand) => void; readonly store: CoreStore } => {
  const store = storeWith({ ...snapshot, keymap: [...keymap] });
  const { result } = renderHook(() => useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused }), {
    wrapper: coreWrapper(store),
  });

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
    it('an unbound key sends nothing and is left alone', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: 'q' });

      expect(notPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('a key in a text field sends nothing', () => {
      mockCore(answers);
      setup();
      const field = document.createElement('input');

      attach(field);
      fireEvent.keyDown(field, { key: 'F2' });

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

    it('toggle-select without a cursor sends nothing', () => {
      mockCore(answers);
      setup({ left: { ...leftPanel, cursor: null } });

      fireEvent.keyDown(window, { key: ' ' });

      expect(calls()).toEqual([]);
    });

    it('open without a cursor sends nothing', () => {
      mockCore(answers);
      setup({ left: { ...leftPanel, cursor: null } });

      fireEvent.keyDown(window, { key: 'Enter' });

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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
        },
        { wrapper: coreWrapper(storeWith({ ...snapshot, keymap: [...keymap] })) },
      );

      fireEvent.keyDown(window, { key: 'F11' });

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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: true });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: false });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: false });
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

    it('a menu activation of an unknown id runs nothing', () => {
      mockCore(answers);
      const { store } = mount(false);

      act(() => {
        store.dispatch({ item: 'm9', type: 'menu-activated' });
      });

      expect(calls()).toEqual([]);
    });

    it('a menu activation while paused runs nothing', () => {
      mockCore(answers);
      const { store } = mount(true);

      act(() => {
        store.dispatch({ item: 'm1', type: 'menu-activated' });
      });

      expect(calls()).toEqual([]);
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

    it('moves the cursor and toggles the selection on the active panel', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: 'ArrowDown' });
      fireEvent.keyDown(window, { key: ' ' });

      await waitFor(() => {
        expect(calls().map((call) => call.command)).toEqual(['move_cursor', 'toggle_select']);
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

    it('sends select_by_mask remove for -', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: '-' });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { mode: 'remove', panel: 'left' }, command: 'select_by_mask' });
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
          useKeymap({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused: false });
        },
        { wrapper: coreWrapper(store) },
      );

      unmount();
      fireEvent.keyDown(window, { key: 'F2' });

      expect(calls()).toEqual([]);
    });
  });
});
