import type { KeyBinding, PickerItemView, PickerView, Snapshot } from '../../src/ipc/bindings.generated';

import { browseSnapshot, text } from './browse';

// The pickers on the mocked core: the lists as the core sends them, over the left panel of the browse snapshot.

const name = (value: string): PickerItemView['label'] => text('core.picker.name', { name: { kind: 'text', value } });

const item = (id: number, over: Partial<PickerItemView>): PickerItemView => ({
  current: false,
  detail: null,
  favourite: null,
  id,
  kind: 'folder',
  label: name('Photos'),
  letter: null,
  state: 'here',
  ...over,
});

/** The places: the disk shown, a disk not connected, then the Mac's folders, one of them gone. */
export const PLACES: PickerView = {
  editable: false,
  group: null,
  groupFavourite: null,
  items: [
    item(1, { current: true, kind: 'zone', label: name('Macintosh HD'), letter: 'a' }),
    item(2, { kind: 'zone', label: name('Backup'), letter: 'b', state: 'zone-absent' }),
    item(3, { detail: '~', kind: 'place', label: text('core.place.home'), letter: 'h' }),
    item(4, { detail: '~/Documents', kind: 'place', label: text('core.place.documents'), letter: 'd' }),
    item(5, {
      detail: '~/Downloads',
      kind: 'place',
      label: text('core.place.downloads'),
      letter: 'w',
      state: 'missing',
    }),
  ],
  kind: 'places',
  panel: 'left',
  title: text('core.picker.places'),
  typed: '',
};

/** The history of the left panel: the folder shown, an earlier one and one that is gone. */
export const HISTORY: PickerView = {
  editable: false,
  group: null,
  groupFavourite: null,
  items: [
    item(1, { current: true, detail: '~', label: name('Home') }),
    item(2, { detail: '~/Documents/Work', label: name('Work') }),
    item(3, { detail: '~/Old project', label: name('Old project'), state: 'missing' }),
  ],
  kind: 'history',
  panel: 'left',
  title: text('core.picker.history'),
  typed: '',
};

/** The favourites, editable: two folders and the group `Projects`. */
export const FAVOURITES: PickerView = {
  editable: true,
  group: null,
  groupFavourite: null,
  items: [
    item(1, { detail: '~/Documents', favourite: 1, label: name('Docs'), letter: 'd' }),
    item(2, { detail: '~/Music', favourite: 2, label: name('Music'), letter: 'm' }),
    item(3, { favourite: 3, kind: 'group', label: name('Projects'), letter: 'p' }),
  ],
  kind: 'favourites',
  panel: 'left',
  title: text('core.picker.favourites'),
  typed: '',
};

/** The group `Projects` of the favourites, entered. */
export const GROUP: PickerView = {
  ...FAVOURITES,
  group: 'Projects',
  groupFavourite: 3,
  items: [item(4, { detail: '~/Site', favourite: 4, label: name('Site'), letter: 's' })],
  title: text('core.picker.favourites-group', { group: { kind: 'text', value: 'Projects' } }),
};

const history: KeyBinding = {
  chord: { key: 'ArrowDown', modifiers: ['option'] },
  command: { kind: 'show-picker', list: 'history', panel: null },
};

const places: KeyBinding = {
  chord: { key: 'F1', modifiers: ['option'] },
  command: { kind: 'show-picker', list: 'places', panel: 'left' },
};

/** The browse snapshot with ⌥↓ (the history) and ⌥F1 (the places) bound. */
export const pickersSnapshot = (): Snapshot => {
  const shown = browseSnapshot();

  return { ...shown, keymap: [...shown.keymap, history, places] };
};
