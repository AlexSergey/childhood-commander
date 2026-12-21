import { useLayoutEffect, useRef, useState } from 'react';

import type {
  FavouriteEdit,
  FavouriteTabView,
  PanelId,
  PickerItemId,
  PickerView,
  PickTarget,
} from '../ipc/bindings.generated';
import type { PickerEditsModel, PickerModel, PickerRowModel } from './models';
import type { NativeMenuApi } from './use-native-menu';

import { useI18n } from '../i18n';
import { CommandRefused, editFavourites, picker } from '../ipc';
import { useCore } from '../state/store';
import { dropEdit, editKey } from './picker-edits';
import { useSend } from './use-send';
import { useFocusReturn, useWindowKeys } from './use-view-keys';
import { withoutLast } from './without-last';
import { popFavouriteMenu } from './zone-menu';

/**
 * The highlight is the UI's own, an index into the rows shown; it belongs to the rows it was made on (their ids). When
 * those change it goes back to the first row, unless the user has gone to a row or edited one (`kept`).
 */
type Highlight = { readonly index: number; readonly kept: Kept | null; readonly rows: string };

/**
 * The row the user went to, moved or took out of the list: while the same `level` of the same list is shown the
 * highlight stays on it (`item`), or at its place once it is gone.
 */
type Kept = { readonly item: null | PickerItemId; readonly level: string };

// No tabs before the snapshot: one array, so the selector returns the same value each time.
const NO_TABS: readonly FavouriteTabView[] = [];

const rowsOf = (view: PickerView): string => view.items.map((item) => item.id).join(',');

/** The group shown and the text that filters it: what an edit of a row leaves as it is. */
const levelOf = (view: PickerView): string => JSON.stringify([view.groupFavourite, view.typed]);

/** The highlighted row's index in `view`'s rows. */
const highlightIn = (view: PickerView, { index, kept, rows: made }: Highlight, rows: string): number => {
  if (made === rows) {
    return index;
  }

  // An id is never given twice: with no row left of those it was made on, this is another list or another opening.
  const madeOn = made.split(',');

  if (kept?.level !== levelOf(view) || !view.items.some((item) => madeOn.includes(String(item.id)))) {
    return 0;
  }

  const followed = view.items.findIndex((item) => item.id === kept.item);

  return followed < 0 ? Math.max(Math.min(index, view.items.length - 1), 0) : followed;
};

/** The texts sent and not yet shown back by the core, oldest first: the next text is made on the last of them. */
type InFlight = { texts: string[] };

type Keys = {
  readonly current: number;
  /** Sends an edit of the favourites; a row moved keeps the highlight, one taken away leaves it at its place. */
  readonly edit: (edit: FavouriteEdit) => void;
  readonly flight: InFlight;
  readonly move: (to: number) => void;
  readonly pick: (id: PickerItemId, target: PickTarget) => void;
  readonly send: Send;
  readonly tabs: readonly FavouriteTabView[];
  readonly view: PickerView;
};

type Send = ReturnType<typeof useSend>;

/** What is typed now: the last text sent, or the core's when none is on its way. */
const typedNow = ({ flight, view }: Keys): string => flight.texts.at(-1) ?? view.typed;

/**
 * Sends a text. A request of the UI's own keeps the notice, and one that comes after the list is closed
 * (`no-picker`) says nothing.
 */
const sendTyped = ({ flight, send }: Keys, text: string, target: PickTarget): void => {
  flight.texts.push(text);
  send(async () => {
    try {
      await picker({ kind: 'typed', target, text });
    } catch (error) {
      const at = flight.texts.lastIndexOf(text);

      if (at >= 0) {
        flight.texts.splice(at, 1);
      }

      if (!(error instanceof CommandRefused && error.refusal.code === 'no-picker')) {
        throw error;
      }
    }
  }, 'keeps');
};

/** Whether a row shown has the letter `key`. */
const isLetterOf = (view: PickerView, key: string): boolean =>
  view.items.some((item) => item.letter?.toLowerCase() === key.toLowerCase());

/**
 * A character typed (no ⌃): it filters; ⌘ alone, with nothing typed, picks by a row's letter for the other panel. ⌘ and
 * any other letter is not the list's: ⌘Q quits.
 */
const typing = (event: KeyboardEvent, keys: Keys): boolean => {
  if (event.key.length !== 1 || event.ctrlKey) {
    return false;
  }

  if (!event.metaKey) {
    sendTyped(keys, typedNow(keys) + event.key, 'this-panel');

    return true;
  }

  if (!event.shiftKey && !event.altKey && typedNow(keys) === '' && isLetterOf(keys.view, event.key)) {
    sendTyped(keys, event.key, 'other-panel');

    return true;
  }

  return false;
};

/** The keys that are not characters; `true` when `event` was one the picker took. */
const named = (event: KeyboardEvent, keys: Keys): boolean => {
  const { current, move, pick, send } = keys;
  const bare = !event.altKey && !event.ctrlKey && !event.metaKey;

  switch (event.key) {
    case 'ArrowDown':
    case 'ArrowUp': {
      if (bare && !event.shiftKey) {
        move(current + (event.key === 'ArrowDown' ? 1 : -1));
      }

      return bare && !event.shiftKey;
    }
    case 'Backspace': {
      const text = typedNow(keys);

      if (bare && text !== '') {
        sendTyped(keys, withoutLast(text), 'this-panel');

        return true;
      }

      return false;
    }
    case 'Enter': {
      const item = keys.view.items[current];

      if (!event.altKey && !event.ctrlKey && !event.shiftKey && item !== undefined) {
        pick(item.id, event.metaKey ? 'other-panel' : 'this-panel');

        return true;
      }

      return false;
    }
    case 'Escape': {
      if (bare) {
        send(() => picker(keys.view.group === null ? { kind: 'close' } : { group: null, kind: 'enter' }));
      }

      return bare;
    }
    case 'Tab': {
      // The focus stays on the list: a moved focus would leave Enter to a focused button.
      return bare;
    }
    default: {
      return false;
    }
  }
};

/** Whether a key held goes on with `edit`: a row moved in its level; every other edit is made once a press. */
const repeats = (edit: FavouriteEdit, view: PickerView): boolean =>
  edit.kind === 'move' && edit.group === view.groupFavourite;

/** An edit key of the favourites picker (`editKey`); `true` when `event` was one, sent or not. */
const editing = (event: KeyboardEvent, keys: Keys): boolean => {
  const taken = editKey(event, { current: keys.current, tabs: keys.tabs, typed: typedNow(keys), view: keys.view });

  if (taken?.edit != null && (!event.repeat || repeats(taken.edit, keys.view))) {
    keys.edit(taken.edit);
  }

  return taken !== null;
};

const STATE_TEXT = {
  missing: 'ui.picker.state.missing',
  'zone-absent': 'ui.picker.state.zone-absent',
} as const;

/**
 * The model of the picker open over `panel`; `null` when none is, or it is the other panel's. While it is open and not
 * `paused` (a sheet of the UI's own takes the keys) its keys are taken on the window, wherever the focus is but a text
 * field, a dialog or a focused button (`isAppKey`). Keys typed before the core answers the last one all count. The
 * favourites, while they may be written, are edited from it: its edit keys, a drop on a group and a right-click
 * (`popup` shows the favourite's menu).
 */
export const usePicker = (panel: PanelId, popup: NativeMenuApi['popup'], paused: boolean): null | PickerModel => {
  const view = useCore((state) => state.snapshot?.picker ?? null);
  const tabs = useCore((state) => state.snapshot?.favourites.tabs ?? NO_TABS);
  const { t, tText } = useI18n();
  const send = useSend();
  const [highlight, setHighlight] = useState<Highlight>({ index: 0, kept: null, rows: '' });
  const flightRef = useRef<InFlight>({ texts: [] });
  const shown = view?.panel === panel ? view : null;
  const open = shown !== null;
  const rows = shown === null ? '' : rowsOf(shown);
  // The first row again whenever the rows change under another text or group; else the row the user is on.
  const current = shown === null ? 0 : highlightIn(shown, highlight, rows);

  // A view from the core shows a text sent: that one and the older ones are done; any other text is the core's.
  useLayoutEffect(() => {
    const { texts } = flightRef.current;
    const seen = shown === null ? -1 : texts.indexOf(shown.typed);

    texts.splice(0, seen >= 0 ? seen + 1 : texts.length);
  }, [shown]);

  useFocusReturn(open);

  let keys: ((event: KeyboardEvent) => void) | null = null;

  if (shown !== null) {
    const count = shown.items.length;
    const highlightAt = (index: number): void => {
      setHighlight({ index, kept: { item: shown.items[index]?.id ?? null, level: levelOf(shown) }, rows });
    };
    const all: Keys = {
      current,
      edit: (edit): void => {
        if (edit.kind === 'move' || edit.kind === 'remove') {
          highlightAt(current);
        }

        send(() => editFavourites(edit));
      },
      flight: flightRef.current,
      move: (to): void => {
        if (count > 0) {
          highlightAt(((to % count) + count) % count);
        }
      },
      pick: (item, target): void => {
        send(() => picker({ item, kind: 'pick', target }));
      },
      send,
      tabs,
      view: shown,
    };

    keys = (event): void => {
      if (editing(event, all) || named(event, all) || typing(event, all)) {
        event.preventDefault();
      }
    };
  }

  useWindowKeys(panel, open, paused, keys);

  if (shown === null) {
    return null;
  }

  const edits: null | PickerEditsModel =
    shown.kind === 'favourites' && shown.editable
      ? {
          drop: (dragged, on): void => {
            const edit = dropEdit(shown, dragged, on);

            if (edit !== null) {
              send(() => editFavourites(edit));
            }
          },
          hint: t('ui.picker.favourites-hint'),
          menu: (item, point): void => {
            const favourite = shown.items.find((row) => row.id === item)?.favourite ?? null;

            if (favourite !== null) {
              send(() => popFavouriteMenu(panel, favourite, point, popup));
            }
          },
        }
      : null;

  return {
    close: (): void => {
      send(() => picker({ kind: 'close' }));
    },
    edits,
    empty: shown.items.length === 0 ? t('ui.picker.empty') : null,
    pick: (item): void => {
      send(() => picker({ item, kind: 'pick', target: 'this-panel' }));
    },
    placeholder: t('ui.picker.filter'),
    rows: shown.items.map((item, index): PickerRowModel => ({
      current: item.current,
      detail: item.detail,
      highlighted: index === current,
      id: item.id,
      label: tText(item.label),
      letter: item.letter,
      state: item.state,
      stateText: item.state === 'here' ? null : t(STATE_TEXT[item.state]),
    })),
    title: tText(shown.title),
    typed: shown.typed,
  };
};
