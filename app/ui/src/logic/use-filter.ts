import { useEffect, useReducer, useRef } from 'react';

import type { FilterRequest, PanelId } from '../ipc/bindings.generated';
import type { FilterBarModel } from './models';

import { useI18n } from '../i18n';
import { filter, moveCursor, openEntry } from '../ipc';
import { isComposing } from '../kit/composing';
import { useCore } from '../state/store';
import { filterKeyOf, isDeleteToStart, isFileCommandOfTheMenu } from './filter-keys';
import { filterText, filterTextOf } from './filter-text';
import { useCoreStore, useSend } from './use-send';

/** The filter's field of `panel`, through the `data-filter-field` a kit puts on it; null while none is drawn. */
const fieldOf = (panel: PanelId): HTMLElement | null =>
  document.querySelector<HTMLElement>(`[data-panel="${panel}"] [data-filter-field]`);

/**
 * Deletes what is selected in the field, else the text before the caret, as the user's own edit: the field tells its
 * change and keeps it for ⌘Z, as any deletion.
 */
const deleteToStart = (field: EventTarget | null): void => {
  if (!(field instanceof HTMLInputElement)) {
    return;
  }
  const end = field.selectionEnd ?? 0;

  if (field.selectionStart === end) {
    field.setSelectionRange(0, end);
  }
  if (end > 0) {
    // eslint-disable-next-line @typescript-eslint/no-deprecated -- the only edit from code that keeps the undo
    document.execCommand('delete');
  }
};

/** Puts the focus in the filter's field of `panel`, when it is drawn. */
export const focusFilterField = (panel: PanelId): void => {
  fieldOf(panel)?.focus();
};

/**
 * The filter bar of `panel`: shown while it was asked for (`asked`) or the core's filter has a quick text or a mask,
 * else null. Each change of the text sends the quick filter; ↑, ↓, PageUp, PageDown, Home and End move the panel's
 * cursor, Enter opens its entry; Escape clears the quick text, closes the bar (`onClosed`) and takes the focus out of
 * the field, back to the panel's keys. While a list covers the panel those keys are the list's. ⌘⌫ deletes back to the
 * start, and a file command's key does nothing in the field. When `asked` turns true the field takes the focus.
 */
export const useFilter = (panel: PanelId, asked: boolean, onClosed: () => void): FilterBarModel | null => {
  const view = useCore((state) => state.snapshot?.[panel] ?? null);
  const { t } = useI18n();
  const send = useSend();
  const store = useCoreStore();
  const quick = view?.filter.quick ?? null;
  const [{ seen, text }, change] = useReducer(filterText, quick ?? '', filterTextOf);
  const numberRef = useRef(0);

  if (seen !== (quick ?? '')) {
    change({ kind: 'shown', quick: quick ?? '' });
  }

  useEffect(() => {
    if (asked) {
      focusFilterField(panel);
    }
  }, [asked, panel]);

  if (view === null || (!asked && quick === null && view.filter.mask === null)) {
    return null;
  }

  const type = (next: string, request: FilterRequest): void => {
    numberRef.current += 1;
    const number = numberRef.current;

    change({ kind: 'typed', number, text: next });
    send(async () => {
      try {
        await filter(panel, request);
        change({ kind: 'answered', number });
      } catch (error) {
        change({ kind: 'refused', number });
        throw error;
      }
    });
  };

  const close = (request: FilterRequest): void => {
    type('', request);
    onClosed();
  };

  const onKeyDown = (event: KeyboardEvent): void => {
    const { snapshot } = store.getState();

    if (snapshot === null) {
      return;
    }
    // Left alone these go on to the native menu, whose command would run on the panel's entries; so while an input
    // method composes, when they do nothing.
    if (isDeleteToStart(event)) {
      event.preventDefault();
      if (!isComposing(event)) {
        deleteToStart(event.target);
      }

      return;
    }
    if (isFileCommandOfTheMenu(event, snapshot.keymap)) {
      event.preventDefault();

      return;
    }
    if (isComposing(event)) {
      return;
    }

    const act = filterKeyOf(event);

    // The rows are covered by a list: the key is the list's (`useWindowKeys`).
    if (act === null || snapshot.picker?.panel === panel || snapshot.breakdown?.panel === panel) {
      return;
    }
    event.preventDefault();

    switch (act.kind) {
      case 'close': {
        close({ kind: 'clear-quick' });
        fieldOf(panel)?.blur();
        break;
      }
      case 'move': {
        send(() => moveCursor(panel, act.to));
        break;
      }
      case 'open': {
        const cursor = view.cursor?.entry ?? null;

        if (cursor !== null) {
          send(() => openEntry(panel, cursor));
        }
        break;
      }
    }
  };

  const { leftOut } = view.filter;

  return {
    clear: (): void => {
      close({ kind: 'clear-all' });
    },
    clearLabel: t('ui.filter.clear'),
    clearMask: (): void => {
      send(() => filter(panel, { kind: 'clear-mask' }));
    },
    fieldLabel: t('ui.filter.field'),
    leftOut: leftOut === 0 ? null : t('ui.filter.left-out', { count: { kind: 'count', value: leftOut } }),
    mask: view.filter.mask,
    onKeyDown,
    setText: (typed): void => {
      type(typed, { kind: 'quick', text: typed });
    },
    text,
  };
};
