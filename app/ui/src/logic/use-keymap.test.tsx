import { fireEvent, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { KeyBinding, KeyChord } from '../ipc/bindings.generated';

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
  { chord: { key: '+', modifiers: [] }, command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: { key: '+', modifiers: ['shift'] }, command: { kind: 'select-by-mask', mode: 'add' } },
  { chord: { key: '-', modifiers: [] }, command: { kind: 'select-by-mask', mode: 'remove' } },
  { chord: { key: '-', modifiers: ['shift'] }, command: { kind: 'select-by-mask', mode: 'remove' } },
];

const onOpenSettings = vi.fn();

const answers = {
  activatePanel: (): null => null,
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
      useKeymap({ onOpenSettings, paused: false });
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
  onOpenSettings.mockClear();
  attached.splice(0).forEach((element) => {
    element.remove();
  });
});

const lastCall = (): unknown => calls().at(-1);

const chord = (key: string, modifiers: KeyChord['modifiers'] = []): KeyChord => ({ key, modifiers });

describe('matches', () => {
  describe('negative cases', () => {
    it('a chord with a missing modifier does not match', () => {
      expect(matches(new KeyboardEvent('keydown', { key: 'F6' }), chord('F6', ['shift']))).toBe(false);
    });

    it('a key with an extra modifier does not match', () => {
      expect(matches(new KeyboardEvent('keydown', { key: 'F2', metaKey: true }), chord('F2'))).toBe(false);
    });
  });

  describe('positive cases', () => {
    it('Space matches the chord written Space', () => {
      expect(matches(new KeyboardEvent('keydown', { key: ' ' }), chord('Space'))).toBe(true);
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

    it('a key while paused sends nothing and calls nothing', () => {
      mockCore(answers);
      renderHook(
        () => {
          useKeymap({ onOpenSettings, paused: true });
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
          useKeymap({ onOpenSettings, paused: true });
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
          useKeymap({ onOpenSettings, paused: false });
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
          useKeymap({ onOpenSettings, paused: false });
        },
        { wrapper: coreWrapper(createCoreStore()) },
      );

      fireEvent.keyDown(window, { key: 'Backspace' });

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
    it('command-comma calls onOpenSettings', () => {
      mockCore(answers);
      setup();

      const notPrevented = fireEvent.keyDown(window, { key: ',', metaKey: true });

      expect(notPrevented).toBe(false);
      expect(onOpenSettings).toHaveBeenCalledTimes(1);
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

    it('sends select_by_mask remove for -', async () => {
      mockCore(answers);
      setup();

      fireEvent.keyDown(window, { key: '-' });

      await waitFor(() => {
        expect(lastCall()).toEqual({ args: { mode: 'remove', panel: 'left' }, command: 'select_by_mask' });
      });
    });

    it('stops listening when the hook unmounts', () => {
      mockCore(answers);
      const store = storeWith({ ...snapshot, keymap: [...keymap] });
      const { unmount } = renderHook(
        () => {
          useKeymap({ onOpenSettings, paused: false });
        },
        { wrapper: coreWrapper(store) },
      );

      unmount();
      fireEvent.keyDown(window, { key: 'F2' });

      expect(calls()).toEqual([]);
    });
  });
});
