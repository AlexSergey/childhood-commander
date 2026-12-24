import { act, fireEvent, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, type Mock, vi } from 'vitest';

import type { KeyBinding, Snapshot, ViewerView } from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';
import type { NativeMenuApi } from './use-native-menu';

import { calls, mockCore, refuse } from '../ipc/mock';
import { onLendPageFocus } from '../kit/page-focus';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import {
  breakdownView,
  htmlView,
  markdownView,
  pictureView,
  snapshot,
  text,
  textBody,
  treeView,
  viewerView,
} from '../test/fixtures';
import { onOutline } from './outline-acts';
import { useKeymap } from './use-keymap';
import { useViewerKeys } from './use-viewer-keys';

const keymap: KeyBinding[] = [
  { chord: { key: 'ArrowDown', modifiers: [] }, command: { kind: 'move-cursor', to: { kind: 'next' } } },
  { chord: { key: 'Enter', modifiers: [] }, command: { kind: 'open' } },
  { chord: { key: 'F8', modifiers: [] }, command: { action: 'file-operations.trash', kind: 'run-action' } },
  { chord: { key: 'Backspace', modifiers: ['command'] }, command: { kind: 'open-parent' } },
  { chord: { key: 'y', modifiers: ['command'] }, command: { kind: 'view' } },
  { chord: { key: 'F10', modifiers: [] }, command: { kind: 'quit' } },
  { chord: { key: '[', modifiers: ['command'] }, command: { kind: 'go-back' } },
];

const viewerKeymap: KeyBinding[] = [
  { chord: { key: 'Escape', modifiers: [] }, command: { act: 'close', kind: 'viewer' } },
  { chord: { key: 'y', modifiers: ['command'] }, command: { act: 'close', kind: 'viewer' } },
  { chord: { key: '4', modifiers: [] }, command: { act: 'info', kind: 'viewer' } },
  { chord: { key: 'r', modifiers: ['command'] }, command: { act: 'reload', kind: 'viewer' } },
  { chord: { key: '-', modifiers: [] }, command: { act: 'zoom-out', kind: 'viewer' } },
  { chord: { key: 'n', modifiers: [] }, command: { act: 'next', kind: 'viewer' } },
  { chord: { key: 'm', modifiers: [] }, command: { act: 'mark', kind: 'viewer' } },
  { chord: { key: '[', modifiers: ['command'] }, command: { act: 'back', kind: 'viewer' } },
  { chord: { key: 'Space', modifiers: [] }, command: { act: 'quick-look', kind: 'viewer' } },
];

const closeAct = { act: 'close', kind: 'viewer' } as const;

const quickLook = { args: { request: { kind: 'quick-look', viewer: 1 } }, command: 'viewer' };

const answers = { askQuit: (): null => null, viewer: (): null => null };

const attached: HTMLElement[] = [];
const stops: (() => void)[] = [];

afterEach(() => {
  stops.splice(0).forEach((stop) => {
    stop();
  });
  attached.splice(0).forEach((element) => {
    element.remove();
  });
});

const selectionKeys: KeyBinding[] = [
  { chord: { key: 'c', modifiers: ['command'] }, command: { act: 'copy', kind: 'viewer' } },
  { chord: { key: 'a', modifiers: ['command'] }, command: { act: 'select-all', kind: 'viewer' } },
];

/** A page that takes the focus for a chord. */
const lending = (): Mock<() => boolean> => {
  const lend = vi.fn(() => true);
  stops.push(onLendPageFocus(lend));

  return lend;
};

const setup = (
  overrides: Partial<Snapshot> = {},
  paused = false,
): { readonly store: CoreStore; readonly unmount: () => void } => {
  mockCore(answers);
  const store = storeWith({ ...snapshot, keymap, viewer: viewerView, viewerKeymap, ...overrides });
  const { unmount } = renderHook(
    () => {
      useViewerKeys({ paused });
    },
    { wrapper: coreWrapper(store) },
  );

  return { store, unmount };
};

/** Presses a key on the body; returns whether its default action was prevented. */
const press = (init: KeyboardEventInit): boolean => {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });

  act(() => {
    document.body.dispatchEvent(event);
  });

  return event.defaultPrevented;
};

/** Presses a key in `target`; returns whether its default action was prevented. */
const pressIn = (target: HTMLElement, init: KeyboardEventInit): boolean => !fireEvent.keyDown(target, init);

const textField = (): HTMLInputElement => {
  const input = document.createElement('input');

  document.body.append(input);
  attached.push(input);

  return input;
};

const trashing = { args: { action: 'file-operations.trash', panel: 'left' }, command: 'run_action' };

const menu: NativeMenuApi = {
  commandOf: () => null,
  favouriteActOf: () => null,
  popup: () => undefined,
  showBar: () => undefined,
  zoneActOf: () => null,
};

/** The viewer's keys beside the panels' own, as the screen mounts them; `close` takes the core's word of the close. */
const bothKeymaps = (overrides: Partial<Snapshot> = {}): { readonly close: () => void } => {
  mockCore({
    ...answers,
    breakdown: () => null,
    cancelSizing: () => null,
    openParent: () => null,
    runAction: () => null,
  });
  const store = storeWith({ ...snapshot, keymap, viewer: viewerView, viewerKeymap, ...overrides });

  renderHook(
    () => {
      useKeymap({
        menu,
        onOpenPalette: () => undefined,
        onOpenSettings: () => undefined,
        onQuickFilter: () => undefined,
        onQuickSearchKey: () => false,
        onShowKeys: () => undefined,
        paused: false,
      });
      useViewerKeys({ paused: false });
    },
    { wrapper: coreWrapper(store) },
  );

  return {
    close: (): void => {
      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: null });
      });
    },
  };
};

const sent = (): readonly unknown[] => calls().map(({ args, command }) => ({ args, command }));

const browsing = (step: 'next' | 'previous', viewer: number): unknown => ({
  args: { request: { kind: 'browse', step, viewer } },
  command: 'viewer',
});

/** The picture drawn takes the arrows, as one that is not seen whole, while `run` runs. */
const withMovingPicture = (run: () => void): void => {
  const take = (event: Event): void => {
    event.preventDefault();
  };
  window.addEventListener('viewer-picture-moves', take);
  try {
    run();
  } finally {
    window.removeEventListener('viewer-picture-moves', take);
  }
};

const closing = { args: { request: { kind: 'close' } }, command: 'viewer' };

const letterKeys: KeyBinding[] = [
  { chord: { key: 'w', modifiers: [] }, command: { act: 'info', kind: 'viewer' } },
  { chord: { key: 'n', modifiers: [] }, command: { act: 'next', kind: 'viewer' } },
  { chord: { key: 'r', modifiers: ['command'] }, command: { act: 'reload', kind: 'viewer' } },
  { chord: { key: 'r', modifiers: ['shift'] }, command: { act: 'quick-look', kind: 'viewer' } },
  ...selectionKeys,
];

const info = { args: { request: { kind: 'set-mode', mode: 'info', viewer: 1 } }, command: 'viewer' };
const reload = { args: { request: { kind: 'reload', viewer: 1 } }, command: 'viewer' };
const withInfo: Partial<Snapshot> = {
  viewer: { ...viewerView, body: textBody(), mode: 'text', modes: ['text', 'info'] },
  viewerKeymap: letterKeys,
};

describe('useViewerKeys', () => {
  describe('negative cases', () => {
    it('a letter of a Latin layout is never read by its place', () => {
      setup(withInfo);

      // AZERTY has Z where W is, Dvorak a comma, others a Latin letter outside ASCII; a dead key is no letter.
      for (const key of ['z', ',', 'é', 'É', 'ı', 'Dead', '1']) {
        expect(press({ code: 'KeyW', key })).toBe(false);
      }
      expect(sent()).toEqual([]);
    });

    it('a letter that is not Latin at no place of a Latin one does nothing', () => {
      setup(withInfo);

      expect(press({ code: 'BracketLeft', key: 'х' })).toBe(false);
      expect(press({ code: '', key: 'ц' })).toBe(false);
      expect(press({ code: 'KeyW', key: '№' })).toBe(false);
      expect(sent()).toEqual([]);
    });

    it('a letter with other modifiers than the chord does nothing by its place', () => {
      setup(withInfo);

      expect(press({ altKey: true, code: 'KeyW', key: 'ц' })).toBe(false);
      expect(press({ code: 'KeyW', ctrlKey: true, key: 'ц' })).toBe(false);
      expect(press({ code: 'KeyR', key: 'к' })).toBe(false);
      expect(sent()).toEqual([]);
    });

    it('a Cyrillic letter typed in a field stays text, and ⌘С and ⌘Ф there are the text’s', () => {
      setup(withInfo);
      const typed = textField();
      typed.dataset.findField = '';

      expect(pressIn(typed, { code: 'KeyW', key: 'ц' })).toBe(false);
      expect(pressIn(typed, { code: 'KeyR', key: 'К', shiftKey: true })).toBe(false);
      for (const [code, key] of [
        ['KeyC', 'с'],
        ['KeyA', 'ф'],
        ['KeyV', 'м'],
        ['KeyX', 'ч'],
        ['KeyZ', 'я'],
      ] as const) {
        expect(pressIn(typed, { code, key, metaKey: true })).toBe(false);
      }
      expect(sent()).toEqual([]);
    });

    it('a Cyrillic letter the user bound wins over the letter of its place', () => {
      setup({
        ...withInfo,
        viewerKeymap: [...letterKeys, { chord: { key: 'ц', modifiers: [] }, command: closeAct }],
      });

      expect(press({ code: 'KeyW', key: 'ц' })).toBe(true);
      expect(sent()).toEqual([closing]);
    });

    it('the panels never read a letter by its place', () => {
      const { close } = bothKeymaps({
        ...withInfo,
        keymap: [
          { chord: { key: 'w', modifiers: [] }, command: { action: 'file-operations.trash', kind: 'run-action' } },
        ],
      });
      close();

      expect(press({ code: 'KeyW', key: 'ц' })).toBe(false);
      expect(sent()).toEqual([]);
    });

    it('a paused viewer takes no key', () => {
      setup({}, true);

      expect(press({ key: 'Escape' })).toBe(false);
      expect(press({ key: 'F8' })).toBe(false);
      expect(sent()).toEqual([]);
    });

    it('no viewer, no key', () => {
      setup({ viewer: null });

      expect(press({ key: 'Escape' })).toBe(false);
      expect(press({ key: 'F8' })).toBe(false);
      expect(sent()).toEqual([]);
    });

    it("a picture's key reaches no panel and no core, drawn or not", () => {
      const acted: unknown[] = [];
      const hear = (event: Event): void => {
        acted.push((event as CustomEvent).detail);
      };
      window.addEventListener('viewer-picture-act', hear);
      const minus = { chord: { key: '-', modifiers: [] }, command: { kind: 'select-by-mask', mode: 'remove' } };
      setup({ keymap: [...keymap, minus as KeyBinding] });

      expect(press({ key: '-' })).toBe(true);
      expect([acted, sent()]).toEqual([[], []]);

      setup({
        viewer: { ...viewerView, body: { address: 'data:,', height: null, kind: 'image', next: null, width: null } },
      });
      press({ key: '-' });

      window.removeEventListener('viewer-picture-act', hear);
      expect(acted).toContain('zoom-out');
      expect(sent()).toEqual([]);
    });

    it("a panel's chord does nothing and is prevented", () => {
      setup();

      expect(press({ key: 'Enter' })).toBe(true);
      expect(sent()).toEqual([]);
    });

    it("a file command's chord never reaches the native menu", () => {
      setup();

      expect(press({ key: 'F8' })).toBe(true);
      expect(press({ key: 'Backspace', metaKey: true })).toBe(true);
      expect(press({ isComposing: true, key: 'F8' })).toBe(true);
      expect(sent()).toEqual([]);
    });

    it('quit asks, and the menu does not get the chord too', () => {
      setup({ keymap: [...keymap, { chord: { key: 'q', modifiers: ['command'] }, command: { kind: 'quit' } }] });

      expect(press({ key: 'q', metaKey: true })).toBe(true);
      expect(sent()).toEqual([{ args: {}, command: 'ask_quit' }]);
    });

    it('a ⌘Q that is bound to nothing goes through to the system', () => {
      setup();

      expect(press({ key: 'q', metaKey: true })).toBe(false);
      expect(sent()).toEqual([]);
    });

    it('⌘E in a field over the viewer runs nothing and never reaches the menu', () => {
      setup({ keymap: [...keymap, { chord: { key: 'e', modifiers: ['command'] }, command: { kind: 'eject-zone' } }] });

      expect(pressIn(textField(), { key: 'e', metaKey: true })).toBe(true);
      expect(sent()).toEqual([]);
    });

    it('the keys of text editing stay the field’s', () => {
      const chords = ['a', 'c', 'v', 'x', 'z', 'ArrowUp', 'ArrowDown', 'ArrowLeft'];
      setup({
        keymap: chords.map((key) => ({ chord: { key, modifiers: ['command'] }, command: { kind: 'eject-zone' } })),
      });
      const typed = textField();

      expect(chords.map((key) => pressIn(typed, { key, metaKey: true }))).toEqual(chords.map(() => false));
      expect(sent()).toEqual([]);
    });

    it('a held Escape closes the viewer and no more', () => {
      const { close } = bothKeymaps({
        breakdown: breakdownView,
        keymap: [{ chord: { key: 'Escape', modifiers: [] }, command: { kind: 'cancel-sizing' } }],
      });

      press({ code: 'Escape', key: 'Escape' });
      close();

      expect(press({ code: 'Escape', key: 'Escape', repeat: true })).toBe(true);
      expect(sent()).toEqual([closing]);
    });

    it('⌘⌫ held stays with the viewer after ⌘ is released, whatever else is pressed', () => {
      const { close } = bothKeymaps({
        keymap: [{ chord: { key: 'Backspace', modifiers: [] }, command: { kind: 'open-parent' } }],
        viewerKeymap: [
          { chord: { key: 'Backspace', modifiers: ['command'] }, command: { act: 'close', kind: 'viewer' } },
        ],
      });
      const held = { code: 'Backspace', key: 'Backspace' };

      press({ ...held, metaKey: true });
      close();
      fireEvent.keyUp(window, { code: 'MetaLeft', key: 'Meta' });
      press({ code: 'KeyK', key: 'k' });

      expect(press({ ...held, repeat: true })).toBe(true);
      expect(press({ ...held, repeat: true })).toBe(true);
      expect(sent()).toEqual([closing]);
    });

    it('a held ⌘Q never reaches the system’s Quit while a question pauses the keys', () => {
      mockCore(answers);
      const store = storeWith({
        ...snapshot,
        keymap: [{ chord: { key: 'q', modifiers: ['command'] }, command: { kind: 'quit' } }],
        viewer: viewerView,
        viewerKeymap,
      });
      const { rerender } = renderHook(
        ({ paused }) => {
          useViewerKeys({ paused });
        },
        { initialProps: { paused: false }, wrapper: coreWrapper(store) },
      );
      const held = { code: 'KeyQ', key: 'q', metaKey: true };

      press(held);
      rerender({ paused: true });

      expect(press({ ...held, repeat: true })).toBe(true);
      expect(sent()).toEqual([{ args: {}, command: 'ask_quit' }]);
    });

    it('F8 bound to closing and held never asks for the trash', () => {
      const { close } = bothKeymaps({
        viewerKeymap: [{ chord: { key: 'F8', modifiers: [] }, command: { act: 'close', kind: 'viewer' } }],
      });

      press({ code: 'F8', key: 'F8' });
      close();

      expect(press({ code: 'F8', key: 'F8', repeat: true })).toBe(true);
      expect(press({ code: 'F8', key: 'F8', repeat: true })).toBe(true);
      expect(sent()).toEqual([closing]);
    });

    it('an arrow moves a zoomed picture and does not browse', () => {
      setup({ viewer: pictureView(2, 3) });

      withMovingPicture(() => {
        expect(press({ key: 'ArrowRight' })).toBe(false);
        expect(press({ key: 'ArrowLeft' })).toBe(false);
      });

      expect(sent()).toEqual([]);
    });

    it('an arrow browses neither from the info or the text of a picture nor where there is no folder', () => {
      const failed = { kind: 'failed', reason: text('core.viewer.failed.gone') } as const;
      const views: readonly ViewerView[] = [
        { ...pictureView(2, 3), body: viewerView.body, mode: 'info' },
        { ...pictureView(2, 3), body: textBody(), mode: 'text' },
        { ...pictureView(2, 3), body: failed, mode: 'text' },
        { ...pictureView(2, 3), browse: null },
      ];
      for (const viewer of views) {
        setup({ viewer });
        expect(press({ key: 'ArrowRight' })).toBe(false);
      }

      expect(sent()).toEqual([]);
    });

    it('the keys that choose in a list are the list’s and reach neither the viewer nor the panels', () => {
      setup();
      const list = document.createElement('select');
      document.body.append(list);
      attached.push(list);

      for (const key of ['n', 'm', '4', '-', 'ArrowDown', 'Enter', ' ', 'Home', 'Escape']) {
        expect(pressIn(list, { key })).toBe(false);
      }

      expect(sent()).toEqual([]);
    });

    it('an arrow in the tabs is the tabs’', () => {
      setup({ viewer: pictureView(2, 3) });
      const tabs = document.createElement('div');
      tabs.setAttribute('role', 'tablist');
      const tab = document.createElement('button');
      tabs.append(tab);
      document.body.append(tabs);
      attached.push(tabs);

      expect(pressIn(tab, { key: 'ArrowRight' })).toBe(false);
      expect(pressIn(tab, { key: 'ArrowRight', repeat: true })).toBe(false);

      expect(sent()).toEqual([]);
    });

    it('an arrow with a modifier does not browse', () => {
      setup({ viewer: pictureView(2, 3) });

      press({ altKey: true, key: 'ArrowRight' });
      press({ key: 'ArrowRight', shiftKey: true });

      expect(sent()).toEqual([]);
    });

    it('a held arrow has one step under way at a time', async () => {
      const waiting: (() => void)[] = [];
      setup({ viewer: pictureView(1, 9) });
      mockCore({
        ...answers,
        viewer: () =>
          new Promise<null>((resolve) => {
            waiting.push(() => {
              resolve(null);
            });
          }),
      });

      press({ code: 'ArrowRight', key: 'ArrowRight' });
      for (let number = 0; number < 5; number += 1) {
        expect(press({ code: 'ArrowRight', key: 'ArrowRight', repeat: true })).toBe(true);
      }
      expect(sent()).toHaveLength(1);
      await act(async () => {
        waiting.splice(0).forEach((answer) => {
          answer();
        });
        await Promise.resolve();
      });

      await waitFor(() => {
        press({ code: 'ArrowRight', key: 'ArrowRight', repeat: true });
        expect(sent()).toHaveLength(2);
      });
    });

    it('a step from a picture that was left meanwhile says nothing', async () => {
      const { store } = setup({ viewer: pictureView(1, 9) });
      mockCore({ ...answers, viewer: () => refuse('unknown-viewer', text('core.error.unknown-viewer')) });

      press({ key: 'n' });
      await act(async () => {
        await Promise.resolve();
      });

      expect(sent()).toHaveLength(1);
      expect(store.getState().notice).toBeNull();
    });

    it('another refusal of a step is said', async () => {
      const { store } = setup({ viewer: pictureView(1, 9) });
      mockCore({ ...answers, viewer: () => refuse('zone-gone', text('core.error.internal')) });

      press({ key: 'n' });

      await waitFor(() => {
        expect(store.getState().notice).toEqual(text('core.error.internal'));
      });
    });

    it('a held mark marks once', () => {
      setup({ viewer: pictureView(1, 3) });

      press({ code: 'KeyM', key: 'm' });
      press({ code: 'KeyM', key: 'm', repeat: true });

      expect(sent()).toEqual([{ args: { request: { kind: 'mark', viewer: 1 } }, command: 'viewer' }]);
    });

    it('a held Space opens the panel once', () => {
      setup();

      expect(press({ code: 'Space', key: ' ' })).toBe(true);
      expect(press({ code: 'Space', key: ' ', repeat: true })).toBe(true);

      expect(sent()).toEqual([quickLook]);
    });

    it('Space on a button, in a field, in a dialog or on the words of details is theirs', () => {
      setup();
      const [button, dialog, summary] = (['button', 'dialog', 'summary'] as const).map((name) => {
        const element = document.createElement(name);
        document.body.append(element);
        attached.push(element);

        return element;
      });

      for (const target of [button, dialog, summary, textField()]) {
        expect(pressIn(target as HTMLElement, { key: ' ' })).toBe(false);
      }

      expect(sent()).toEqual([]);
    });

    it('a held arrow that browsed never reaches the panel once the viewer closed', () => {
      const { close } = bothKeymaps({
        keymap: [{ chord: { key: 'ArrowRight', modifiers: [] }, command: { kind: 'open' } }],
        viewer: pictureView(1, 3),
      });

      press({ code: 'ArrowRight', key: 'ArrowRight' });
      close();

      expect(press({ code: 'ArrowRight', key: 'ArrowRight', repeat: true })).toBe(true);
      expect(sent()).toEqual([browsing('next', 1)]);
    });

    it('a held Enter turns a branch once and opens nothing once the viewer closed', () => {
      const { close } = bothKeymaps({ viewer: treeView() });

      press({ code: 'Enter', key: 'Enter' });
      expect(press({ code: 'Enter', key: 'Enter', repeat: true })).toBe(true);
      close();
      press({ code: 'Enter', key: 'Enter', repeat: true });

      expect(sent()).toEqual([]);
    });

    it('Enter over a text is no key of the browser and opens nothing', () => {
      setup({ viewer: { ...viewerView, body: textBody(), mode: 'text' } });

      expect(press({ key: 'Enter' })).toBe(true);
      expect(sent()).toEqual([]);
    });

    it('Escape hides the outline before it closes the viewer, and a held one does no more', () => {
      setup({ viewer: markdownView([]) });
      let isShown = true;
      const stop = onOutline((ask) => {
        const did = ask === 'hide' && isShown;
        isShown = isShown && !did;

        return did;
      });

      expect(press({ code: 'Escape', key: 'Escape' })).toBe(true);
      expect(press({ code: 'Escape', key: 'Escape', repeat: true })).toBe(true);
      expect([isShown, sent()]).toEqual([false, []]);
      act(() => {
        window.dispatchEvent(new KeyboardEvent('keyup', { code: 'Escape', key: 'Escape' }));
      });
      press({ code: 'Escape', key: 'Escape' });
      stop();

      expect(sent()).toEqual([closing]);
    });

    it('⌘[ without a way back is no key of the panel either, and a held one goes back once', () => {
      setup();
      expect(press({ key: '[', metaKey: true })).toBe(true);
      expect(sent()).toEqual([]);

      const { store } = setup({ viewer: { ...viewerView, canGoBack: true } });
      press({ key: '[', metaKey: true });
      press({ key: '[', metaKey: true, repeat: true });

      expect(store.getState().snapshot?.viewer?.canGoBack).toBe(true);
      expect(sent()).toEqual([{ args: { request: { kind: 'back', viewer: 1 } }, command: 'viewer' }]);
    });

    it('a repeated key runs once', () => {
      setup();

      press({ key: 'Escape' });
      expect(press({ key: 'Escape', repeat: true })).toBe(true);
      expect(sent()).toEqual([closing]);
    });

    it('a key of an input method composing runs nothing', () => {
      setup();

      press({ isComposing: true, key: 'Escape' });

      expect(sent()).toEqual([]);
    });

    it('a key in a dialog is the dialog’s', () => {
      setup();
      const dialog = document.createElement('dialog');

      document.body.append(dialog);
      attached.push(dialog);
      const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'Escape' });
      dialog.dispatchEvent(event);

      expect(sent()).toEqual([]);
    });

    it('an act that does nothing on the file sends nothing', () => {
      setup();

      expect(press({ key: '4' })).toBe(true);
      expect(sent()).toEqual([]);
    });

    it('⌘C with a part of a document selected is left to the web view, and not without one', () => {
      const copy: KeyBinding = {
        chord: { key: 'c', modifiers: ['command'] },
        command: { act: 'copy', kind: 'viewer' },
      };
      setup({ viewer: markdownView([]), viewerKeymap: [...viewerKeymap, copy] });
      const words = document.createElement('p');
      words.textContent = 'some words';
      document.body.append(words);
      attached.push(words);
      window.getSelection()?.selectAllChildren(words);

      expect(press({ key: 'c', metaKey: true })).toBe(false);
      act(() => {
        window.dispatchEvent(new KeyboardEvent('keyup', { key: 'c' }));
      });
      window.getSelection()?.removeAllRanges();

      expect(press({ key: 'c', metaKey: true })).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('over a page without a press in it ⌘C is left to the web view and ⌘A selects nothing of the window', () => {
      setup({ viewer: htmlView, viewerKeymap: [...viewerKeymap, ...selectionKeys] });

      expect(press({ key: 'c', metaKey: true })).toBe(false);
      expect(press({ key: 'a', metaKey: true })).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('a held ⌘A over a page is asked of it once', () => {
      const lend = lending();
      setup({ viewer: htmlView, viewerKeymap: [...viewerKeymap, ...selectionKeys] });

      press({ key: 'a', metaKey: true });
      press({ key: 'a', metaKey: true, repeat: true });

      expect(lend).toHaveBeenCalledOnce();
    });

    it('no other key goes to the page', () => {
      const lend = lending();
      setup({ viewer: htmlView, viewerKeymap: [...viewerKeymap, ...selectionKeys] });

      press({ key: '4' });
      press({ key: 'Escape' });

      expect(lend).not.toHaveBeenCalled();
    });
  });

  describe('positive cases', () => {
    it('in a Cyrillic layout a letter is the Latin one of its place, in either case', () => {
      setup(withInfo);

      expect(press({ code: 'KeyW', key: 'ц' })).toBe(true);
      expect(press({ code: 'KeyW', key: 'Ц' })).toBe(true);
      expect(press({ code: 'KeyR', key: 'К', shiftKey: true })).toBe(true);
      expect(press({ code: 'KeyR', key: 'к', metaKey: true })).toBe(true);

      expect(sent()).toEqual([info, info, quickLook, reload]);
    });

    it('a Latin layout goes by what the key types, wherever it is', () => {
      setup(withInfo);

      // W of AZERTY and of Dvorak.
      expect(press({ code: 'KeyZ', key: 'w' })).toBe(true);
      expect(press({ code: 'Comma', key: 'w' })).toBe(true);

      expect(sent()).toEqual([info, info]);
    });

    it('a held Cyrillic N goes on through the folder, and a held Ц runs once', async () => {
      setup({ ...withInfo, viewer: { ...pictureView(1, 9), modes: ['image', 'info'] } });

      press({ code: 'KeyN', key: 'т' });
      await waitFor(() => {
        press({ code: 'KeyN', key: 'т', repeat: true });
        expect(sent().length).toBeGreaterThan(1);
      });
      const steps = sent().length;
      press({ code: 'KeyW', key: 'ц' });
      press({ code: 'KeyW', key: 'ц', repeat: true });

      expect(sent().slice(steps)).toEqual([info]);
    });

    it.each(['c', 'a'])('⌘%s after a press in a page is the page’s', (key) => {
      const lend = lending();
      setup({ viewer: htmlView, viewerKeymap: [...viewerKeymap, ...selectionKeys] });

      expect(press({ key, metaKey: true })).toBe(false);

      expect(lend).toHaveBeenCalledOnce();
      expect(calls()).toEqual([]);
    });

    it('in a list the chords and the function keys stay the viewer’s', () => {
      setup({ viewerKeymap: [...viewerKeymap, { chord: { key: 'F3', modifiers: [] }, command: closeAct }] });
      const list = document.createElement('select');
      document.body.append(list);
      attached.push(list);

      expect(pressIn(list, { key: 'r', metaKey: true })).toBe(true);
      expect(pressIn(list, { key: 'F3' })).toBe(true);

      expect(sent()).toEqual([{ args: { request: { kind: 'reload', viewer: 1 } }, command: 'viewer' }, closing]);
    });

    it('a fresh ⌫ after the held one goes up one folder as ever', async () => {
      const { close } = bothKeymaps({
        keymap: [{ chord: { key: 'Backspace', modifiers: [] }, command: { kind: 'open-parent' } }],
        viewerKeymap: [
          { chord: { key: 'Backspace', modifiers: ['command'] }, command: { act: 'close', kind: 'viewer' } },
        ],
      });
      const held = { code: 'Backspace', key: 'Backspace' };

      press({ ...held, metaKey: true });
      close();
      press(held);

      await waitFor(() => {
        expect(sent()).toEqual([closing, { args: { panel: 'left' }, command: 'open_parent' }]);
      });
    });

    it.each([
      ['its keyup', (): boolean => fireEvent.keyUp(window, { code: 'F8', key: 'F8' })],
      ['a blur of the window', (): boolean => fireEvent.blur(window)],
      ['a new press of it, judged anew', (): boolean => press({ code: 'F8', key: 'F8' })],
    ])('a taken key is free again after %s', async (_name, release) => {
      const { close } = bothKeymaps({
        viewerKeymap: [{ chord: { key: 'F8', modifiers: [] }, command: { act: 'close', kind: 'viewer' } }],
      });

      press({ code: 'F8', key: 'F8' });
      close();
      release();
      press({ code: 'F8', key: 'F8', repeat: true });

      await waitFor(() => {
        expect(sent()).toContainEqual(trashing);
      });
    });

    it('leaves the keys that scroll what is shown to the browser', () => {
      setup();

      for (const key of ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Home', 'End']) {
        expect(press({ key })).toBe(false);
      }
      expect(sent()).toEqual([]);
    });

    it('leaves Enter to a tree, unless it is bound in the viewer', () => {
      const { unmount } = setup({ viewer: treeView() });
      expect(press({ key: 'Enter' })).toBe(false);
      expect(sent()).toEqual([]);
      unmount();

      setup({ viewer: treeView(), viewerKeymap: [{ chord: { key: 'Enter', modifiers: [] }, command: closeAct }] });

      expect(press({ key: 'Enter' })).toBe(true);
      expect(sent()).toHaveLength(1);
    });

    it('leaves Enter to the link with the focus, bound in the viewer or not', () => {
      setup({ viewerKeymap: [{ chord: { key: 'Enter', modifiers: [] }, command: closeAct }] });
      const link = document.createElement('span');
      link.setAttribute('role', 'link');
      document.body.append(link);
      attached.push(link);

      expect(pressIn(link, { key: 'Enter' })).toBe(false);
      expect(sent()).toEqual([]);
      pressIn(document.body, { key: 'Enter' });

      expect(sent()).toEqual([closing]);
    });

    it('an arrow browses while the picture fits', () => {
      setup({ viewer: pictureView(2, 3) });

      expect(press({ key: 'ArrowRight' })).toBe(true);

      expect(sent()).toEqual([browsing('next', 2)]);
    });

    it('← goes back, from a picture that failed and one that is read too', () => {
      const failed = { kind: 'failed', reason: text('core.viewer.failed.gone') } as const;
      const [opening, view] = [{ kind: 'opening' } as const, pictureView(2, 3)];
      for (const viewer of [view, { ...view, body: failed, mode: 'info' as const }, { ...view, body: opening }]) {
        setup({ viewer });
        expect(press({ key: 'ArrowLeft' })).toBe(true);
        expect(sent().at(-1)).toEqual(browsing('previous', 2));
      }
    });

    it('← and → go on from a file with a picture’s name that is no picture, also held', async () => {
      const { store } = setup({
        viewer: { ...pictureView(1, 9), body: viewerView.body, mode: 'info', modes: ['info'] },
      });

      expect(press({ code: 'ArrowRight', key: 'ArrowRight' })).toBe(true);
      await act(async () => {
        await Promise.resolve();
        store.dispatch({
          type: 'viewer-changed',
          viewer: { ...pictureView(2, 9), body: viewerView.body, mode: 'info', modes: ['info'] },
        });
      });
      await waitFor(() => {
        press({ code: 'ArrowRight', key: 'ArrowRight', repeat: true });
        expect(sent()).toContainEqual(browsing('next', 2));
      });

      expect(sent()[0]).toEqual(browsing('next', 1));
    });

    it('n browses a zoomed picture too, and a held one goes on from the picture shown by then', async () => {
      const { store } = setup({ viewer: pictureView(1, 9) });

      withMovingPicture(() => {
        press({ code: 'KeyN', key: 'n' });
      });
      await act(async () => {
        await Promise.resolve();
        store.dispatch({ type: 'viewer-changed', viewer: pictureView(2, 9) });
      });
      await waitFor(() => {
        press({ code: 'KeyN', key: 'n', repeat: true });
        expect(sent()).toContainEqual(browsing('next', 2));
      });

      expect(sent()[0]).toEqual(browsing('next', 1));
    });

    it('Escape closes the viewer', () => {
      setup();

      expect(press({ key: 'Escape' })).toBe(true);
      expect(sent()).toEqual([closing]);
    });

    it("⌘Y runs the viewer's command, not the panel's", () => {
      setup();

      expect(press({ key: 'y', metaKey: true })).toBe(true);
      expect(sent()).toEqual([closing]);
    });

    it('⌘[ goes back by the way that links led', () => {
      setup({ viewer: { ...viewerView, canGoBack: true } });

      expect(press({ key: '[', metaKey: true })).toBe(true);
      expect(sent()).toEqual([{ args: { request: { kind: 'back', viewer: 1 } }, command: 'viewer' }]);
    });

    it('Space opens the panel of macOS and is no key of the panel under the viewer', () => {
      setup({ keymap: [{ chord: { key: 'Space', modifiers: [] }, command: { kind: 'toggle-select' } }, ...keymap] });

      expect(press({ key: ' ' })).toBe(true);

      expect(sent()).toEqual([quickLook]);
    });

    it('⌘R reads the file again', () => {
      setup();

      press({ key: 'r', metaKey: true });

      expect(sent()).toEqual([{ args: { request: { kind: 'reload', viewer: 1 } }, command: 'viewer' }]);
    });

    it('what had the focus loses it while the viewer is open and takes it back after', () => {
      const field = document.createElement('input');

      document.body.append(field);
      attached.push(field);
      field.focus();
      const { store } = setup();

      expect(field).not.toHaveFocus();

      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: null });
      });

      expect(field).toHaveFocus();
    });
  });
});
