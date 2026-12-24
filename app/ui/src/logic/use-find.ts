import { useEffect, useRef, useState } from 'react';

import type { FindQuery, FindState, ViewerMode, ViewerView } from '../ipc/bindings.generated';
import type { FindBarModel, FindSwitchModel } from './models';
import type { SlidingText } from './sliding-text';

import { formatShare, useI18n } from '../i18n';
import { viewer as ask } from '../ipc';
import { isComposing } from '../kit/composing';
import { deleteToStart } from './delete-to-start';
import { isDeleteToStart } from './filter-keys';
import { type FindAct, onFind } from './find-acts';
import { useGoTo } from './use-go-to';
import { useSend } from './use-send';
import { askStep } from './viewer-step';

type Asked = {
  /** The bar that is open: one at a time. */
  readonly open: 'find' | 'go-to' | null;
  readonly typed: Typed;
  readonly viewer: null | number;
};

/** The field of the bar, which may be asked for before it is drawn. */
type FieldFocus = Pick<FindBarModel, 'onFocus'> & { readonly ask: () => void };

/** What is typed and every switch, those of the other mode too: they are as they were once it is back. */
type Typed = Omit<FindQuery, 'how'> & { readonly bytes: boolean; readonly regex: boolean };

const createFieldFocus = (): FieldFocus => {
  let isAsked = false;
  let give: (() => void) | null = null;

  return {
    ask: (): void => {
      if (give === null) {
        isAsked = true;
      } else {
        give();
      }
    },
    onFocus: (focus): (() => void) => {
      give = focus;
      if (isAsked) {
        isAsked = false;
        focus();
      }

      return (): void => {
        give = null;
      };
    },
  };
};

const nothingAsked = (viewer: null | number): Asked => ({
  open: null,
  typed: { bytes: false, matchCase: false, regex: false, text: '', wholeWords: false },
  viewer,
});

/** What is asked for in the mode shown, of which only its own switches count. */
const queryOf = ({ bytes, matchCase, regex, text, wholeWords }: Typed, isBytes: boolean): FindQuery =>
  isBytes
    ? { how: bytes ? 'bytes' : 'text', matchCase, text, wholeWords: false }
    : { how: regex ? 'regex' : 'text', matchCase, text, wholeWords };

const isSameQuery = (one: FindQuery, other: FindQuery | undefined): boolean =>
  one.how === other?.how &&
  one.matchCase === other.matchCase &&
  one.text === other.text &&
  one.wholeWords === other.wholeWords;

const wordsOf = (state: FindState | null, { locale, t, tText }: ReturnType<typeof useI18n>): FindBarModel['state'] => {
  switch (state?.kind) {
    case 'found':
    case undefined: {
      return null;
    }
    case 'invalid': {
      return { isPassing: false, text: tText(state.reason) };
    }
    case 'not-found': {
      return { isPassing: false, text: t('ui.viewer.find.not-found') };
    }
    case 'searching': {
      const done = { kind: 'text', value: formatShare(state.done / 10, locale) } as const;

      return { isPassing: true, text: t('ui.viewer.find.searching', { done }) };
    }
  }
};

/**
 * The bar over the text, the bytes, the table or the tree shown, which searches in it or, but in a table or a tree,
 * goes to a place of it; `null` while it is closed or none of them is shown. The texts typed and the switches are the
 * file's: another one begins with none. Asked for over a document it shows the text and opens there. A new search
 * begins at the row at the top, in a table or a tree at the one with the cursor (`beginFind`), one that goes on at the
 * place found; `awaitGoTo` readies the text for the place gone to.
 */
export const useFind = (
  view: null | ViewerView,
  beginFind: SlidingText['beginFind'],
  awaitGoTo: SlidingText['awaitGoTo'],
): FindBarModel | null => {
  const words = useI18n();
  const send = useSend();
  const viewer = view?.viewer ?? null;
  const isBytes = view?.body.kind === 'hex';
  // A table and a tree have neither lines nor offsets to go to.
  const hasPlaces = isBytes || view?.body.kind === 'text';
  const hasRows = hasPlaces || view?.body.kind === 'table' || view?.body.kind === 'tree';
  const mode = view?.mode ?? null;
  const [asked, setAsked] = useState(() => nothingAsked(viewer));
  const [field] = useState(createFieldFocus);
  const [placeField] = useState(createFieldFocus);
  const goTo = useGoTo(viewer, isBytes, awaitGoTo, () => {
    setAsked((now) => (now.viewer === viewer && now.open === 'go-to' ? { ...now, open: null } : now));
  });

  if (asked.viewer !== viewer) {
    setAsked(nothingAsked(viewer));
  }
  const { open, typed } = asked;
  const query = queryOf(typed, isBytes);
  // How many searches were left: what one had still to ask for is not asked for.
  const leftRef = useRef(0);
  const modeRef = useRef<null | ViewerMode>(mode);

  useEffect(() => {
    modeRef.current = mode;
  }, [mode]);

  const { t, tText } = words;
  const find = view?.find ?? null;
  const answered = isSameQuery(query, find?.query) ? (find?.state ?? null) : null;

  const go = (back: boolean): void => {
    if (viewer === null || query.text === '') {
      return;
    }
    const { asked: number, begun } = beginFind(answered?.kind === 'found');
    const leftBefore = leftRef.current;

    send(async () => {
      if ((await begun) && leftRef.current === leftBefore && modeRef.current === mode) {
        await askStep({ asked: number, back, kind: 'find', query, viewer });
      }
    });
  };

  /** Shows `next` in place of the bar that is open; a search that is left ends. */
  const show = (next: Asked['open']): void => {
    setAsked((now) => ({ ...now, open: next }));
    if (open === 'find' && next !== 'find' && viewer !== null) {
      leftRef.current += 1;
      send(() => askStep({ kind: 'end-find', viewer }));
    }
  };

  const close = (): void => {
    show(null);
  };

  const run = (act: FindAct): boolean => {
    // A document and a page are searched as their text: the bar is there once that is shown.
    if ((view?.body.kind === 'markdown' || view?.body.kind === 'html') && act !== 'close' && act !== 'go-to') {
      setAsked((now) => ({ ...now, open: 'find' }));
      field.ask();
      send(() => ask({ kind: 'set-mode', mode: 'text', viewer: view.viewer }));

      return true;
    }
    // The bar that goes to a place is not drawn where there is none: nothing is there to be closed.
    const isShown = open === 'find' || (open === 'go-to' && hasPlaces);

    if (!hasRows || (act === 'close' && !isShown) || (act === 'go-to' && !hasPlaces)) {
      return false;
    }
    if (act === 'close') {
      close();

      return true;
    }
    if (act === 'go-to') {
      show('go-to');
      placeField.ask();

      return true;
    }
    show('find');
    if (act === 'open' || query.text === '') {
      field.ask();
    } else {
      go(act === 'previous');
    }

    return true;
  };

  const runRef = useRef(run);

  useEffect(() => {
    runRef.current = run;
  });

  useEffect(() => onFind((act) => runRef.current(act)), []);

  if (!hasRows || open === null || (open === 'go-to' && !hasPlaces)) {
    return null;
  }

  /** The keys of either field: ⌘⌫ deletes to its start, Enter asks. */
  const keys =
    (enter: (event: KeyboardEvent) => void) =>
    (event: KeyboardEvent): void => {
      if (isDeleteToStart(event)) {
        event.preventDefault();
        if (!isComposing(event)) {
          deleteToStart(event.target);
        }
      } else if (event.key === 'Enter' && !isComposing(event) && !event.repeat) {
        event.preventDefault();
        enter(event);
      }
    };

  if (open === 'go-to') {
    return {
      close,
      label: t(isBytes ? 'ui.viewer.go-to.bytes' : 'ui.viewer.go-to'),
      onFocus: placeField.onFocus,
      onKeyDown: keys(goTo.submit),
      search: null,
      setText: goTo.setText,
      state: goTo.refusal === null ? null : { isPassing: false, text: tText(goTo.refusal) },
      text: goTo.text,
    };
  }

  const setQuery = (change: Partial<Typed>): void => {
    setAsked((now) => ({ ...now, typed: { ...now.typed, ...change } }));
  };

  const switchOf = (
    id: FindSwitchModel['id'],
    label: string,
    is: 'bytes' | 'matchCase' | 'regex' | 'wholeWords',
  ): FindSwitchModel => ({
    id,
    label,
    on: typed[is],
    toggle: (): void => {
      setQuery({ [is]: !typed[is] });
    },
  });
  const matchCase = switchOf('match-case', t('ui.viewer.find.match-case'), 'matchCase');
  const switches: readonly FindSwitchModel[] = isBytes
    ? [switchOf('bytes', t('ui.viewer.find.bytes'), 'bytes'), matchCase]
    : [
        switchOf('regex', t('ui.viewer.find.regex'), 'regex'),
        matchCase,
        switchOf('whole-words', t('ui.viewer.find.whole-words'), 'wholeWords'),
      ];

  return {
    close,
    label: t('ui.viewer.find.text'),
    onFocus: field.onFocus,
    onKeyDown: keys((event) => {
      go(event.shiftKey);
    }),
    search: {
      next: (): void => {
        go(false);
      },
      previous: (): void => {
        go(true);
      },
      switches,
    },
    setText: (text): void => {
      setQuery({ text });
    },
    state: wordsOf(answered, words),
    text: query.text,
  };
};
