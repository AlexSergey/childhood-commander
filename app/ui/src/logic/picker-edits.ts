import type { FavouriteEdit, FavouriteTabView, PickerView } from '../ipc/bindings.generated';

/** The index `Move` is given for the end of a group: the core puts an index past the end at the end. */
const AT_THE_END = 4_294_967_295;

/** A key the favourites picker takes as an edit: the edit it sends, or `null` when it cannot be made here. */
export type EditKey = { readonly edit: FavouriteEdit | null };

/** What the edit keys work on: the open favourites picker, its highlighted row, the text typed and the tabs. */
export type EditPlace = {
  readonly current: number;
  readonly tabs: readonly FavouriteTabView[];
  readonly typed: string;
  readonly view: PickerView;
};

/** What a key does to the highlighted row's favourite. */
type RowKey =
  | { readonly by: -1 | 1; readonly kind: 'move' }
  | { readonly kind: 'letter'; readonly letter: null | string }
  | { readonly kind: 'out' }
  | { readonly kind: 'remove' }
  | { readonly kind: 'rename' };

/** The row's edit `event` is (always with ⌘); `null` for any other key. */
const rowKeyOf = ({ altKey, ctrlKey, key, shiftKey }: KeyboardEvent): null | RowKey => {
  if (ctrlKey && !altKey && !shiftKey) {
    if (key === 'Backspace') {
      return { kind: 'letter', letter: null };
    }

    return key.length === 1 ? { kind: 'letter', letter: key } : null;
  }

  if (altKey && !ctrlKey && !shiftKey) {
    switch (key) {
      case 'ArrowDown': {
        return { by: 1, kind: 'move' };
      }
      case 'ArrowLeft': {
        return { kind: 'out' };
      }
      case 'ArrowUp': {
        return { by: -1, kind: 'move' };
      }
      default: {
        return null;
      }
    }
  }

  if (altKey || ctrlKey || shiftKey) {
    return null;
  }

  if (key === 'Backspace') {
    return { kind: 'remove' };
  }

  return key.toLowerCase() === 'r' ? { kind: 'rename' } : null;
};

/** One place up or down in the level shown, while nothing filters it. */
const moved = ({ current, typed, view }: EditPlace, favourite: number, by: -1 | 1): FavouriteEdit | null => {
  const index = current + by;

  if (typed !== '' || index < 0 || index >= view.items.length) {
    return null;
  }

  return { favourite, group: view.groupFavourite, index, kind: 'move' };
};

/** Out of the group shown, to the top level right after the group. */
const outOfTheGroup = ({ tabs, view }: EditPlace, favourite: number): FavouriteEdit | null => {
  const group = tabs.findIndex((tab) => tab.id === view.groupFavourite);

  return view.groupFavourite === null || group < 0 ? null : { favourite, group: null, index: group + 1, kind: 'move' };
};

const rowEdit = (key: RowKey, place: EditPlace, favourite: number): FavouriteEdit | null => {
  switch (key.kind) {
    case 'letter': {
      return { favourite, kind: 'set-letter', letter: key.letter };
    }
    case 'move': {
      return moved(place, favourite, key.by);
    }
    case 'out': {
      return outOfTheGroup(place, favourite);
    }
    case 'remove': {
      return { favourite, kind: 'remove' };
    }
    case 'rename': {
      return { favourite, kind: 'rename' };
    }
  }
};

/**
 * The edit a key asks for in the favourites picker (always with ⌘), the same whether or not the list may be written (a
 * read-only list's core refuses it with its notice; the key never falls back to a letter's pick): ⌘R rename, ⌘⌫ remove,
 * ⌃⌘ and a letter or ⌫ the letter, ⌥⌘↑ / ⌥⌘↓ a move in the level, ⌥⌘← out of the group, ⇧⌘N a new group. `null` when
 * `event` is no edit key here; an edit key on a row without a favourite, or one that cannot move, is taken with no edit.
 */
export const editKey = (event: KeyboardEvent, place: EditPlace): EditKey | null => {
  const { view } = place;

  if (view.kind !== 'favourites' || !event.metaKey) {
    return null;
  }

  if (event.shiftKey && !event.altKey && !event.ctrlKey && event.key.toLowerCase() === 'n') {
    return { edit: { kind: 'new-group' } };
  }

  const key = rowKeyOf(event);

  if (key === null) {
    return null;
  }

  const favourite = view.items[place.current]?.favourite ?? null;

  return { edit: favourite === null ? null : rowEdit(key, place, favourite) };
};

/** A row dropped on another: into the other at its end when that one is a group and the two differ. */
export const dropEdit = (view: PickerView, dragged: number, on: number): FavouriteEdit | null => {
  const from = view.items.find((item) => item.id === dragged)?.favourite ?? null;
  const into = view.items.find((item) => item.id === on);

  if (from === null || into?.kind !== 'group' || into.favourite === null || dragged === on) {
    return null;
  }

  return { favourite: from, group: into.favourite, index: AT_THE_END, kind: 'move' };
};
