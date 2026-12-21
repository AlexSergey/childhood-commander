import { useCallback, useEffect, useRef, useState } from 'react';

import type { PanelId } from '../ipc/bindings.generated';
import type { QuickSearchModel } from './models';

import { useI18n } from '../i18n';
import { quickSearch } from '../ipc';
import { isComposing } from '../kit/composing';
import { useCore } from '../state/store';
import { useSend } from './use-send';
import { withoutLast } from './without-last';

/** How long after the last key the typed text is forgotten. */
export const QUICK_SEARCH_PAUSE_MS = 1000;

type Typed = { readonly found: boolean; readonly text: string };

const NOTHING: Typed = { found: true, text: '' };

export type QuickSearch = {
  /**
   * Offers a key press, `bound` telling whether the keymap binds it; `true` when the quick search took it: a
   * character no binding wants (no ⌘, ⌃ or ⌥), and, while a text is typed, any character but Space, Escape, and
   * Backspace, held until the text is empty and further too.
   */
  readonly key: (event: KeyboardEvent, bound: boolean) => boolean;
  /** The text over the panel's foot; null while none is typed. */
  readonly model: null | QuickSearchModel;
};

/**
 * The quick search of `panel` (the active one): the text typed is kept here, each change goes to the core, which
 * moves the cursor to the first shown name that starts with it, else holds it. The text is forgotten after
 * `QUICK_SEARCH_PAUSE_MS` of silence, by Escape, and when the panel or its folder changes.
 */
export const useQuickSearch = (panel: PanelId): QuickSearch => {
  const { t } = useI18n();
  const send = useSend();
  const place = useCore((state) => {
    const view = state.snapshot?.[panel];

    return view === undefined ? '' : JSON.stringify([panel, view.zone, view.folder.segments]);
  });
  const [typed, setTyped] = useState<Typed>(NOTHING);
  const [seen, setSeen] = useState(place);
  // The key held now is the Backspace that took characters of the text: it never goes on to its command.
  const emptyingRef = useRef(false);
  const timerRef = useRef<null | ReturnType<typeof setTimeout>>(null);

  if (seen !== place) {
    setSeen(place);
    setTyped(NOTHING);
  }

  const stopTimer = useCallback((): void => {
    if (timerRef.current !== null) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
    }
  }, []);

  useEffect(() => stopTimer, [stopTimer]);

  const change = useCallback(
    (text: string): void => {
      stopTimer();
      setTyped({ found: true, text });

      if (text === '') {
        return;
      }

      timerRef.current = setTimeout(() => {
        timerRef.current = null;
        setTyped(NOTHING);
      }, QUICK_SEARCH_PAUSE_MS);
      send(async () => {
        const found = await quickSearch(panel, text);

        setTyped((now) => (now.text === text ? { found, text } : now));
      });
    },
    [panel, send, stopTimer],
  );

  const key = useCallback(
    (event: KeyboardEvent, bound: boolean): boolean => {
      const emptying = emptyingRef.current && event.repeat && event.key === 'Backspace';
      emptyingRef.current = false;

      if (isComposing(event) || event.metaKey || event.ctrlKey || event.altKey) {
        return false;
      }

      if (typed.text !== '' && event.key === 'Escape') {
        change('');

        return true;
      }

      if (event.key === 'Backspace' && (typed.text !== '' || emptying)) {
        emptyingRef.current = true;

        if (typed.text !== '') {
          change(withoutLast(typed.text));
        }

        return true;
      }

      // A name may hold a character that is a command's key (`my-notes`): once a text is typed it goes on with it, but
      // for Space, which selects what was found.
      if (event.key.length !== 1 || (bound && (typed.text === '' || event.key === ' '))) {
        return false;
      }
      change(typed.text + event.key);

      return true;
    },
    [change, typed.text],
  );

  const model: null | QuickSearchModel =
    typed.text === ''
      ? null
      : {
          found: typed.found,
          label: t('ui.quick-search.label'),
          notFound: typed.found ? null : t('ui.quick-search.not-found', { text: { kind: 'text', value: typed.text } }),
          text: typed.text,
        };

  return { key, model };
};
