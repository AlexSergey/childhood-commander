import { act, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { FavouritesView, KeyBinding, MenuItem, PickerItemView, PickerView } from '../ipc/bindings.generated';
import type { PickerModel } from './models';

import { calls, mockCore, refuse } from '../ipc/mock';
import { type CoreStore, createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { pickerView, snapshot, text } from '../test/fixtures';
import { usePicker } from './use-picker';

const popup = vi.fn();

afterEach(() => {
  popup.mockClear();
});

/** The tabs: `Docs` (1), `Work` (2) and the group `Projects` (3). */
const favourites: FavouritesView = {
  readOnly: false,
  tabs: [
    { available: true, id: 1, kind: 'folder', name: 'Docs' },
    { available: true, id: 2, kind: 'folder', name: 'Work' },
    { available: true, id: 3, kind: 'group', name: 'Projects' },
  ],
};

const favouriteRow = (
  id: number,
  favourite: number,
  name: string,
  over: Partial<PickerItemView> = {},
): PickerItemView => ({
  current: false,
  detail: `~/${name}`,
  favourite,
  id,
  kind: 'folder',
  label: text('core.picker.name', { name: { kind: 'text', value: name } }),
  letter: name.charAt(0).toLowerCase(),
  state: 'here',
  ...over,
});

/** The favourites picker at the top level, as the tabs list them. */
const favouritesPicker: PickerView = {
  editable: true,
  group: null,
  groupFavourite: null,
  items: [
    favouriteRow(11, 1, 'Docs'),
    favouriteRow(12, 2, 'Work'),
    favouriteRow(13, 3, 'Projects', { detail: null, kind: 'group' }),
  ],
  kind: 'favourites',
  panel: 'left',
  title: text('core.picker.favourites'),
  typed: '',
};

/** The group `Projects` entered: `Home` (4) and `Music` (5). */
const inProjects: PickerView = {
  ...favouritesPicker,
  group: 'Projects',
  groupFavourite: 3,
  items: [favouriteRow(21, 4, 'Home'), favouriteRow(22, 5, 'Music')],
};

/** The edits sent, in order. */
const edits = (): readonly unknown[] =>
  calls()
    .filter((call) => call.command === 'edit_favourites')
    .map((call) => (call.args as { readonly edit: unknown }).edit);

// A key pressed with the focus nowhere in particular (on the body): it reaches the window's listeners. Whether it was
// taken: a key left alone goes on to the native menu.
const press = (name: string, over: Partial<KeyboardEventInit> = {}): boolean => {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: name, ...over });

  act(() => {
    document.body.dispatchEvent(event);
  });

  return event.defaultPrevented;
};

/** The files' keys as both layouts bind them, and one that is no file's. */
const KEYMAP: KeyBinding[] = [
  {
    chord: { key: 'Backspace', modifiers: ['command'] },
    command: { action: 'file-operations.trash', kind: 'run-action' },
  },
  {
    chord: { key: 'Backspace', modifiers: ['option', 'command'] },
    command: { action: 'file-operations.delete', kind: 'run-action' },
  },
  { chord: { key: 'F5', modifiers: [] }, command: { action: 'file-operations.copy', kind: 'run-action' } },
  { chord: { key: 'F8', modifiers: [] }, command: { action: 'file-operations.trash', kind: 'run-action' } },
  { chord: { key: 'F9', modifiers: ['command'] }, command: { command: 1, kind: 'run-user-command' } },
  { chord: { key: 'u', modifiers: ['command'] }, command: { kind: 'swap-panels' } },
];

type Mounted = {
  readonly model: () => PickerModel;
  readonly result: { readonly current: null | PickerModel };
  readonly store: CoreStore;
};

const mounted = (view: null | PickerView, panel: 'left' | 'right' = 'left', paused = false): Mounted => {
  const store = storeWith({ ...snapshot, favourites, keymap: KEYMAP, picker: view });
  const { result } = renderHook(() => usePicker(panel, popup, paused), { wrapper: coreWrapper(store) });

  return {
    model: (): PickerModel => {
      if (result.current === null) {
        throw new Error('no picker');
      }

      return result.current;
    },
    result,
    store,
  };
};

const highlighted = (model: PickerModel): readonly (string | undefined)[] =>
  model.rows.filter((row) => row.highlighted).map((row) => row.label);

/** The one call `picker` is sent with `request`. */
const sentOnce = (request: unknown): readonly unknown[] => [{ args: { request }, command: 'picker' }];

describe('usePicker', () => {
  describe('negative cases', () => {
    it('is null without a picker', () => {
      expect(mounted(null).result.current).toBeNull();
    });

    it('is null before the snapshot', () => {
      const { result } = renderHook(() => usePicker('left', popup, false), {
        wrapper: coreWrapper(createCoreStore()),
      });

      expect(result.current).toBeNull();
    });

    it("is null on the other panel's picker", () => {
      expect(mounted(pickerView, 'right').result.current).toBeNull();
    });

    it('⌘ with a letter after typing sends nothing', () => {
      mockCore({ picker: () => null });
      mounted({ ...pickerView, typed: 'h' });

      press('d', { metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('Backspace with nothing typed sends nothing', () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('Backspace');

      expect(calls()).toEqual([]);
    });

    it('⌃ with a letter sends nothing', () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('a', { ctrlKey: true });

      expect(calls()).toEqual([]);
    });

    it('Enter with no row shown sends nothing', () => {
      mockCore({ picker: () => null });
      mounted({ ...pickerView, items: [] });

      press('Enter');

      expect(calls()).toEqual([]);
    });

    it('a key in a text field is left to the field', () => {
      mockCore({ picker: () => null });
      mounted(pickerView);
      const field = document.createElement('input');
      document.body.append(field);

      act(() => {
        field.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'Escape' }));
      });
      field.remove();

      expect(calls()).toEqual([]);
    });

    it('no key is taken while a sheet of the UI pauses the keys', () => {
      mockCore({ picker: () => null });
      mounted(pickerView, 'left', true);

      press('Escape');

      expect(calls()).toEqual([]);
    });

    it('⌘ with ⇧ or ⌥ and a letter sends nothing', () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('R', { metaKey: true, shiftKey: true });
      press('å', { altKey: true, metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('a key of an input method composing sends nothing', () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('a', { isComposing: true });

      expect(calls()).toEqual([]);
    });

    it('a text that reaches the core after the list closed shows no notice', async () => {
      mockCore({ picker: () => refuse('no-picker') });
      const { store } = mounted(pickerView);

      press('a');

      await waitFor(() => {
        expect(calls()).toHaveLength(1);
      });
      await act(async () => {
        await Promise.resolve();
      });

      expect(store.getState().refusal).toBeNull();
      expect(store.getState().notice).toBeNull();
    });

    it('a refusal other than a closed list shows its notice', async () => {
      mockCore({ picker: () => refuse('unknown-picker-item') });
      const { store } = mounted(pickerView);

      press('a');

      await waitFor(() => {
        expect(store.getState().refusal).not.toBeNull();
      });
    });

    it('↑ and ↓ send nothing', () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('ArrowDown');
      press('ArrowUp');

      expect(calls()).toEqual([]);
    });

    it('says nothing is shown for an empty list', () => {
      expect(mounted({ ...pickerView, items: [] }).model().empty).toBe('Nothing here');
    });

    it('a read-only list offers no edits and ⌘R is refused with its notice, never a letter opened', async () => {
      mockCore({ editFavourites: () => refuse('favourites-read-only'), picker: () => null });
      const { model, store } = mounted({ ...favouritesPicker, editable: false });

      press('r', { metaKey: true });

      expect(model().edits).toBeNull();
      await waitFor(() => {
        expect(store.getState().refusal?.code).toBe('favourites-read-only');
      });
      expect(calls().map((call) => call.command)).toEqual(['edit_favourites']);
      expect(edits()).toEqual([{ favourite: 1, kind: 'rename' }]);
    });

    it('⌃⇧⌘ and a letter sends nothing', () => {
      mockCore({ editFavourites: () => null, picker: () => null });
      mounted(favouritesPicker);

      press('K', { ctrlKey: true, metaKey: true, shiftKey: true });

      expect(calls()).toEqual([]);
    });

    it('no edit on a row without a favourite', () => {
      mockCore({ editFavourites: () => null, picker: () => null });
      mounted({ ...favouritesPicker, items: [favouriteRow(11, 1, 'Docs', { favourite: null })] });

      press('r', { metaKey: true });
      press('Backspace', { metaKey: true });
      press('x', { ctrlKey: true, metaKey: true });
      press('ArrowDown', { altKey: true, metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('a move past either end of the level, while typing, or out of the top level sends nothing', () => {
      mockCore({ editFavourites: () => null, picker: () => null });
      mounted(favouritesPicker);

      press('ArrowUp', { altKey: true, metaKey: true });
      press('ArrowLeft', { altKey: true, metaKey: true });
      press('ArrowUp');
      press('ArrowDown', { altKey: true, metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('a filtered list moves nothing', () => {
      mockCore({ editFavourites: () => null, picker: () => null });
      mounted({ ...favouritesPicker, typed: 'o' });

      press('ArrowDown', { altKey: true, metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('a row dropped on a folder or on itself moves nothing', () => {
      mockCore({ editFavourites: () => null });
      const { model } = mounted(favouritesPicker);

      act(() => {
        model().edits?.drop(11, 12);
        model().edits?.drop(13, 13);
      });

      expect(calls()).toEqual([]);
    });
  });

  describe("negative cases: a key held or not the list's", () => {
    it('⌘⌫ held removes one favourite', () => {
      mockCore({ editFavourites: () => null });
      mounted(favouritesPicker);

      press('Backspace', { metaKey: true });

      expect(press('Backspace', { metaKey: true, repeat: true })).toBe(true);
      expect(edits()).toEqual([{ favourite: 1, kind: 'remove' }]);
    });

    it.each([
      ['⌘R', 'r', { metaKey: true }],
      ['⇧⌘N', 'N', { metaKey: true, shiftKey: true }],
      ['⌃⌘ and a letter', 'k', { ctrlKey: true, metaKey: true }],
      ['⌥⌘←', 'ArrowLeft', { altKey: true, metaKey: true }],
    ])('%s held edits once', (_, name, held) => {
      mockCore({ editFavourites: () => null });
      mounted(inProjects);

      press(name, held);

      expect(press(name, { ...held, repeat: true })).toBe(true);
      expect(edits()).toHaveLength(1);
    });

    it('a refused removal does not keep its place in the rows typed for next', () => {
      mockCore({ editFavourites: () => null, picker: () => null });
      const { model, store } = mounted(favouritesPicker);

      press('ArrowDown');
      press('Backspace', { metaKey: true });
      act(() => {
        store.dispatch({
          picker: { ...favouritesPicker, items: favouritesPicker.items.slice(1), typed: 'o' },
          type: 'picker-changed',
        });
      });

      expect(highlighted(model())).toEqual(['Work']);
    });

    it.each([
      ['⌘⌫', 'Backspace', { metaKey: true }],
      ['⌥⌘⌫', 'Backspace', { altKey: true, metaKey: true }],
      ['F5', 'F5', {}],
      ['F8', 'F8', {}],
      ["a user command's key", 'F9', { metaKey: true }],
    ])('%s in a list that does not use it is swallowed: neither the menu nor the panel gets it', (_, name, held) => {
      mockCore({ picker: () => null });
      mounted({ ...pickerView, typed: 'ho' });

      expect(press(name, held)).toBe(true);
      expect(calls()).toEqual([]);
    });

    it.each(['q', 'm', 'u'])('⌘%s, no letter of the list, is left to the app', (letter) => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      expect(press(letter, { metaKey: true })).toBe(false);
      expect(calls()).toEqual([]);
    });

    it('closing does not take the focus from what took it meanwhile', () => {
      const [before, after] = [document.createElement('button'), document.createElement('button')];
      document.body.append(before, after);
      before.focus();
      const { store } = mounted(pickerView);

      after.focus();
      act(() => {
        store.dispatch({ picker: null, type: 'picker-changed' });
      });

      expect(after).toHaveFocus();
      before.remove();
      after.remove();
    });

    it.each([
      ['closed and opened again', pickerView, true],
      ['replaced by another kind in one event', favouritesPicker, false],
    ])('a list %s starts on its first row', (_, next, closes) => {
      const { model, store } = mounted(pickerView);
      const items = next.items.map((item) => ({ ...item, id: item.id + 100 }));

      press('ArrowDown');
      press('ArrowDown');
      act(() => {
        if (closes) {
          store.dispatch({ picker: null, type: 'picker-changed' });
        }
        store.dispatch({ picker: { ...next, items }, type: 'picker-changed' });
      });

      expect(model().rows.findIndex((row) => row.highlighted)).toBe(0);
    });

    it("the key that ends an input method's composition sends nothing", () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('Enter', { keyCode: 229 });

      expect(calls()).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('draws the rows with their letter, label, detail and state', () => {
      const { rows } = mounted(pickerView).model();

      expect(rows.map((row) => [row.label, row.letter, row.detail, row.stateText, row.current])).toEqual([
        ['Macintosh HD', 'a', null, null, true],
        ['Home', 'h', '~', null, false],
        ['Documents', 'd', '~/Documents', 'Not there now', false],
        ['Stick', 'b', null, 'Its disk is not connected', false],
      ]);
    });

    it('carries the title, the typed text and the placeholder', () => {
      const model = mounted({ ...pickerView, typed: 'ho' }).model();

      expect([model.title, model.typed, model.placeholder, model.empty]).toEqual([
        'Places',
        'ho',
        'Type to filter',
        null,
      ]);
    });

    it('typing sends the whole text', async () => {
      mockCore({ picker: () => null });
      mounted({ ...pickerView, typed: 'do' });

      press('c');

      await waitFor(() => {
        expect(calls()).toEqual(sentOnce({ kind: 'typed', target: 'this-panel', text: 'doc' }));
      });
    });

    it('two keys before the core answers send the whole text each time', async () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('d');
      press('o');

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { request: { kind: 'typed', target: 'this-panel', text: 'd' } }, command: 'picker' },
          { args: { request: { kind: 'typed', target: 'this-panel', text: 'do' } }, command: 'picker' },
        ]);
      });
    });

    it('a key and Backspace before the core answers take the text back', async () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('d');
      press('Backspace');
      press('Backspace');

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { request: { kind: 'typed', target: 'this-panel', text: 'd' } }, command: 'picker' },
          { args: { request: { kind: 'typed', target: 'this-panel', text: '' } }, command: 'picker' },
        ]);
      });
    });

    it('⌘ and a letter after a key not yet answered sends nothing', async () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('d');
      press('h', { metaKey: true });

      await waitFor(() => {
        expect(calls()).toHaveLength(1);
      });
    });

    it('the text the core shows is the one the next key builds on', async () => {
      mockCore({ picker: () => null });
      const { store } = mounted(pickerView);

      press('d');
      act(() => {
        store.dispatch({ picker: { ...pickerView, typed: 'd' }, type: 'picker-changed' });
      });
      press('o');

      await waitFor(() => {
        expect(calls().at(-1)).toEqual({
          args: { request: { kind: 'typed', target: 'this-panel', text: 'do' } },
          command: 'picker',
        });
      });
    });

    it('Tab is taken: the focus stays', () => {
      mockCore({ picker: () => null });
      mounted(pickerView);
      const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'Tab' });

      act(() => {
        document.body.dispatchEvent(event);
      });

      expect(event.defaultPrevented).toBe(true);
      expect(calls()).toEqual([]);
    });

    it('Backspace sends the text without its last character', async () => {
      mockCore({ picker: () => null });
      mounted({ ...pickerView, typed: 'do' });

      press('Backspace');

      await waitFor(() => {
        expect(calls()).toEqual(sentOnce({ kind: 'typed', target: 'this-panel', text: 'd' }));
      });
    });

    it('⌘ with a letter while nothing is typed sends it for the other panel', async () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('h', { metaKey: true });

      await waitFor(() => {
        expect(calls()).toEqual(sentOnce({ kind: 'typed', target: 'other-panel', text: 'h' }));
      });
    });

    it('↓ moves the highlight and wraps, ↑ wraps the other way', () => {
      const { model } = mounted(pickerView);

      expect(highlighted(model())).toEqual(['Macintosh HD']);
      press('ArrowDown');
      expect(highlighted(model())).toEqual(['Home']);
      press('ArrowUp');
      press('ArrowUp');
      expect(highlighted(model())).toEqual(['Stick']);
      press('ArrowDown');
      expect(highlighted(model())).toEqual(['Macintosh HD']);
    });

    it('Enter picks the highlighted row for this panel', async () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('ArrowDown');
      press('Enter');

      await waitFor(() => {
        expect(calls()).toEqual(sentOnce({ item: 2, kind: 'pick', target: 'this-panel' }));
      });
    });

    it('⌘Enter picks it for the other panel', async () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('ArrowDown');
      press('Enter', { metaKey: true });

      await waitFor(() => {
        expect(calls()).toEqual(sentOnce({ item: 2, kind: 'pick', target: 'other-panel' }));
      });
    });

    it('a click on a row picks it for this panel', async () => {
      mockCore({ picker: () => null });
      const { model } = mounted(pickerView);

      act(() => {
        model().pick(3);
      });

      await waitFor(() => {
        expect(calls()).toEqual(sentOnce({ item: 3, kind: 'pick', target: 'this-panel' }));
      });
    });

    it('Escape closes', async () => {
      mockCore({ picker: () => null });
      mounted(pickerView);

      press('Escape');

      await waitFor(() => {
        expect(calls()).toEqual(sentOnce({ kind: 'close' }));
      });
    });

    it('⌘R renames the highlighted favourite', async () => {
      mockCore({ editFavourites: () => null });
      mounted(favouritesPicker);

      press('ArrowDown');
      press('r', { metaKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([{ favourite: 2, kind: 'rename' }]);
      });
    });

    it('⌘⌫ removes it', async () => {
      mockCore({ editFavourites: () => null });
      mounted(favouritesPicker);

      press('Backspace', { metaKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([{ favourite: 1, kind: 'remove' }]);
      });
    });

    it('⌃⌘ and a letter gives it that letter', async () => {
      mockCore({ editFavourites: () => null });
      mounted(favouritesPicker);

      press('k', { ctrlKey: true, metaKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([{ favourite: 1, kind: 'set-letter', letter: 'k' }]);
      });
    });

    it('⌃⌘⌫ takes its letter away', async () => {
      mockCore({ editFavourites: () => null });
      mounted(favouritesPicker);

      press('Backspace', { ctrlKey: true, metaKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([{ favourite: 1, kind: 'set-letter', letter: null }]);
      });
    });

    it('⌥⌘↓ and ⌥⌘↑ move it one place in its level', async () => {
      mockCore({ editFavourites: () => null });
      mounted(favouritesPicker);

      press('ArrowDown', { altKey: true, metaKey: true });
      press('ArrowDown');
      press('ArrowUp', { altKey: true, metaKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([
          { favourite: 1, group: null, index: 1, kind: 'move' },
          { favourite: 2, group: null, index: 0, kind: 'move' },
        ]);
      });
    });

    it('in a group a move stays in the group', async () => {
      mockCore({ editFavourites: () => null });
      mounted(inProjects);

      press('ArrowDown', { altKey: true, metaKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([{ favourite: 4, group: 3, index: 1, kind: 'move' }]);
      });
    });

    it('⌥⌘← moves an item of a group to the top level, after its group', async () => {
      mockCore({ editFavourites: () => null });
      mounted(inProjects);

      press('ArrowDown');
      press('ArrowLeft', { altKey: true, metaKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([{ favourite: 5, group: null, index: 3, kind: 'move' }]);
      });
    });

    it('⇧⌘N asks a new group', async () => {
      mockCore({ editFavourites: () => null });
      mounted(favouritesPicker);

      press('N', { metaKey: true, shiftKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([{ kind: 'new-group' }]);
      });
    });

    it('a row dropped on a group moves it there, at its end', async () => {
      mockCore({ editFavourites: () => null });
      const { model } = mounted(favouritesPicker);

      act(() => {
        model().edits?.drop(12, 13);
      });

      await waitFor(() => {
        expect(edits()).toEqual([{ favourite: 2, group: 3, index: 4_294_967_295, kind: 'move' }]);
      });
    });

    it("a right-click pops the favourite's menu up at the point", async () => {
      const menu: MenuItem[] = [{ kind: 'separator' }];
      mockCore({ favouriteMenu: () => menu });
      const { model } = mounted(favouritesPicker);

      act(() => {
        model().edits?.menu(12, { x: 5, y: 6 });
      });

      await waitFor(() => {
        expect(popup).toHaveBeenCalledWith(menu, { x: 5, y: 6 });
      });
      expect(calls()).toEqual([{ args: { favourite: 2, panel: 'left' }, command: 'favourite_menu' }]);
    });

    it('the editable list carries its hint', () => {
      expect(mounted(favouritesPicker).model().edits?.hint).toBe(
        '⌘R rename · ⌘⌫ remove · ⌃⌘ letter · ⌥⌘↑↓ move · ⇧⌘N new group',
      );
    });

    it('Escape in a group goes back to the top level', async () => {
      mockCore({ picker: () => null });
      mounted(inProjects);

      press('Escape');

      await waitFor(() => {
        expect(calls()).toEqual(sentOnce({ group: null, kind: 'enter' }));
      });
    });

    it('the highlight follows a moved row', () => {
      mockCore({ editFavourites: () => null });
      const { model, store } = mounted(favouritesPicker);

      press('ArrowDown', { altKey: true, metaKey: true });
      act(() => {
        const [docs, work, projects] = favouritesPicker.items;
        const moved = [work, docs, projects].filter((item) => item !== undefined);
        store.dispatch({ picker: { ...favouritesPicker, items: moved }, type: 'picker-changed' });
      });

      expect(highlighted(model())).toEqual(['Docs']);
    });

    it.each([
      ['on the next row', 1, 'Projects'],
      ['on the last row when the last was removed', 2, 'Work'],
    ])('after a removal the highlight stays at its place: %s', (_, downs, expected) => {
      mockCore({ editFavourites: () => null });
      const { model, store } = mounted(favouritesPicker);

      for (let at = 0; at < downs; at += 1) {
        press('ArrowDown');
      }
      press('Backspace', { metaKey: true });
      act(() => {
        const items = favouritesPicker.items.filter((_item, index) => index !== downs);
        store.dispatch({ picker: { ...favouritesPicker, items }, type: 'picker-changed' });
      });

      expect(highlighted(model())).toEqual([expected]);
    });

    it('↓ after a removal and before the core answers keeps the row it went to', () => {
      mockCore({ editFavourites: () => null });
      const { model, store } = mounted(favouritesPicker);

      press('ArrowDown');
      press('Backspace', { metaKey: true });
      press('ArrowDown');
      act(() => {
        const items = favouritesPicker.items.filter((_item, index) => index !== 1);
        store.dispatch({ picker: { ...favouritesPicker, items }, type: 'picker-changed' });
      });

      expect(highlighted(model())).toEqual(['Projects']);
    });

    it('after a move out of the group the highlight stays at its place', () => {
      mockCore({ editFavourites: () => null });
      const { model, store } = mounted({
        ...inProjects,
        items: [...inProjects.items, favouriteRow(23, 6, 'Notes')],
      });

      press('ArrowDown');
      press('ArrowLeft', { altKey: true, metaKey: true });
      act(() => {
        const items = [favouriteRow(21, 4, 'Home'), favouriteRow(23, 6, 'Notes')];
        store.dispatch({ picker: { ...inProjects, items }, type: 'picker-changed' });
      });

      expect(highlighted(model())).toEqual(['Notes']);
    });

    it('⌥⌘↓ held goes on moving the row', async () => {
      mockCore({ editFavourites: () => null });
      mounted(favouritesPicker);

      press('ArrowDown', { altKey: true, metaKey: true, repeat: true });

      await waitFor(() => {
        expect(edits()).toEqual([{ favourite: 1, group: null, index: 1, kind: 'move' }]);
      });
    });

    it('the highlight returns to the first row when the rows change', () => {
      const { model, store } = mounted(pickerView);

      press('ArrowDown');
      press('ArrowDown');
      expect(highlighted(model())).toEqual(['Documents']);
      act(() => {
        store.dispatch({
          picker: { ...pickerView, items: pickerView.items.slice(1), typed: 'o' },
          type: 'picker-changed',
        });
      });

      expect(highlighted(model())).toEqual(['Home']);
    });
  });
});
