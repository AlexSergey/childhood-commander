import { useEffect, useLayoutEffect, useRef, useState } from 'react';

import type { BreakdownLine, BreakdownView, PanelId } from '../ipc/bindings.generated';
import type { BreakdownLineModel, BreakdownModel, BreakdownOthersModel } from './models';

import { formatShare, formatSize, useI18n } from '../i18n';
import { breakdown } from '../ipc';
import { useCore } from '../state/store';
import { sizeText } from './size-text';
import { isAppKey, runnable } from './use-keymap';
import { useCoreStore, useSend } from './use-send';

// The highlighted line is the UI's own, kept per folder (its segments joined by `/`): Back finds the line it left.
type Highlights = ReadonlyMap<string, number>;

/** The index of the folder's highlighted line: the first one when none is kept or the line is no longer shown. */
const highlightedIndex = (view: BreakdownView, highlights: Highlights): number => {
  const kept = highlights.get(view.segments.join('/'));

  return Math.max(
    view.lines.findIndex((line) => line.line === kept),
    0,
  );
};

type Acts = {
  readonly back: () => void;
  readonly close: () => void;
  /** The index of the highlighted line. */
  readonly current: number;
  readonly highlight: (line: BreakdownLine) => void;
  readonly into: (line: BreakdownLine) => () => void;
  readonly onKeyDown: (event: KeyboardEvent) => void;
};

type Send = ReturnType<typeof useSend>;

/** What the breakdown's keys, clicks and buttons do on `shown`. */
const actsOn = (
  shown: BreakdownView,
  highlights: Highlights,
  setHighlights: (update: (kept: Highlights) => Highlights) => void,
  send: Send,
): Acts => {
  const current = highlightedIndex(shown, highlights);
  const highlight = (line: BreakdownLine): void => {
    setHighlights((kept) => new Map(kept).set(shown.segments.join('/'), line.line));
  };
  const move = (to: number): void => {
    const line = shown.lines[Math.min(Math.max(to, 0), shown.lines.length - 1)];

    if (line !== undefined) {
      highlight(line);
    }
  };
  const into = (line: BreakdownLine) => (): void => {
    highlight(line);
    send(() => breakdown({ kind: 'into', line: line.line }));
  };
  const back = (): void => {
    send(() => breakdown({ kind: 'back' }));
  };
  const close = (): void => {
    send(() => breakdown({ kind: 'close' }));
  };
  const onKeyDown = (event: KeyboardEvent): void => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) {
      return;
    }
    switch (event.key) {
      case 'ArrowDown': {
        event.preventDefault();
        move(current + 1);
        break;
      }
      case 'ArrowUp': {
        event.preventDefault();
        move(current - 1);
        break;
      }
      case 'Backspace': {
        event.preventDefault();
        back();
        break;
      }
      case 'End': {
        event.preventDefault();
        move(shown.lines.length - 1);
        break;
      }
      case 'Enter': {
        event.preventDefault();
        const line = shown.lines[current];

        if (line?.kind === 'folder') {
          into(line)();
        }
        break;
      }
      case 'Escape': {
        event.preventDefault();
        close();
        break;
      }
      case 'Home': {
        event.preventDefault();
        move(0);
        break;
      }
      default: {
        break;
      }
    }
  };

  return { back, close, current, highlight, into, onKeyDown };
};

/**
 * The model of the breakdown open over `panel`; `null` when none is, or it is the other panel's. While it is open and
 * not `paused` (a sheet of the UI's own takes the keys) its keys are taken on the window, wherever the focus is but a
 * text field, a dialog or a focused button (`isAppKey`).
 */
export const useBreakdown = (panel: PanelId, paused: boolean): BreakdownModel | null => {
  const view = useCore((state) => state.snapshot?.breakdown ?? null);
  const store = useCoreStore();
  const { locale, t, tText } = useI18n();
  const send = useSend();
  const [highlights, setHighlights] = useState<Highlights>(() => new Map());
  const returnToRef = useRef<Element | null>(null);
  const keysRef = useRef<((event: KeyboardEvent) => void) | null>(null);
  const shown = view?.panel === panel ? view : null;
  const open = shown !== null;
  const acts = shown === null ? null : actsOn(shown, highlights, setHighlights, send);

  // Taken before the breakdown's own list takes the focus (layout effects run before the children's effects).
  useLayoutEffect(() => {
    if (open) {
      returnToRef.current = document.activeElement;
    }
  }, [open]);

  useEffect(() => {
    if (!open) {
      return;
    }

    return (): void => {
      if (returnToRef.current instanceof HTMLElement) {
        returnToRef.current.focus();
      }
    };
  }, [open]);

  // The listener stays bound while the breakdown is open; it reaches the keys of the last render.
  useLayoutEffect(() => {
    keysRef.current = acts?.onKeyDown ?? null;
  });

  useEffect(() => {
    if (!open || paused) {
      return;
    }

    const onKeyDown = (event: KeyboardEvent): void => {
      if (runnable(store.getState(), false) !== null && isAppKey(event)) {
        keysRef.current?.(event);
      }
    };

    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [open, paused, store]);

  if (shown === null || acts === null) {
    return null;
  }

  const share = (perMille: number): string =>
    t('ui.breakdown.share', { share: { kind: 'text', value: formatShare(perMille, locale) } });
  const lines = shown.lines.map((line, index): BreakdownLineModel => ({
    folder: line.kind === 'folder',
    highlighted: index === acts.current,
    line: line.line,
    name: line.name,
    open: line.kind === 'folder' ? acts.into(line) : null,
    press: (): void => {
      acts.highlight(line);
    },
    // A line still counted has no share yet.
    share: line.size.kind === 'counting' ? '' : share(line.share),
    shareValue: line.share,
    size: sizeText(line.size, { locale, t }),
  }));
  const others: BreakdownOthersModel | null =
    shown.others === null
      ? null
      : {
          name: tText(shown.others.text),
          share: share(shown.others.share),
          shareValue: shown.others.share,
          size: formatSize(shown.others.bytes, locale),
        };

  return {
    back: shown.segments.length > 1 ? acts.back : null,
    close: acts.close,
    focusKey: shown,
    lines,
    note: shown.note === null ? null : tText(shown.note),
    others,
    title: tText(shown.title),
    total:
      shown.total.kind === 'counting'
        ? t('ui.breakdown.counting')
        : t('ui.breakdown.total', { size: { kind: 'text', value: sizeText(shown.total, { locale, t }) } }),
  };
};
