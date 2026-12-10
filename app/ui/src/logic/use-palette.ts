import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

import type { KeyCommand, PaletteEntry } from '../ipc/bindings.generated';
import type { PaletteLineModel, PaletteModel, TextPart } from './models';

import { useI18n } from '../i18n';
import { findCommands } from '../ipc';
import { send } from '../state/connect';
import { keyLabel } from './key-label';
import { keyPressOf } from './question-keys';
import { markParts } from './settings-search';
import { useCoreStore } from './use-send';

// The lines of the last answer that is still the newest; `settled` is false until one has arrived.
type Answer = { readonly entries: readonly PaletteEntry[]; readonly highlight: number; readonly settled: boolean };

type PaletteOptions = {
  /** Runs a chosen command once the palette is closed (the screen calls `runCommand` after the re-render). */
  readonly choose: (command: KeyCommand) => void;
  /** Closes the palette; the focus goes back to what had it when it opened. */
  readonly close: () => void;
  readonly open: boolean;
};

const NO_ANSWER: Answer = { entries: [], highlight: 0, settled: false };

const answerOf = (entries: readonly PaletteEntry[]): Answer => ({
  entries,
  highlight: Math.max(
    0,
    entries.findIndex((entry) => entry.enabled),
  ),
  settled: true,
});

// The core counts characters, not UTF-16 units: the marks are moved to the units `markParts` cuts by.
const partsOf = (title: string, marks: readonly (readonly [number, number])[]): readonly TextPart[] => {
  const units: number[] = [0];
  for (const character of Array.from(title)) {
    units.push((units.at(-1) ?? 0) + character.length);
  }
  const last = units.length - 1;

  return markParts(
    title,
    marks.map(([start, end]) => ({
      end: units[Math.min(end, last)] ?? title.length,
      start: units[Math.min(start, last)] ?? 0,
    })),
  );
};

/** The palette's model, `null` while it is closed. */
export const usePalette = ({ choose, close, open }: PaletteOptions): null | PaletteModel => {
  const store = useCoreStore();
  const { t, tText } = useI18n();
  const [query, setQuery] = useState('');
  const [answer, setAnswer] = useState<Answer>(NO_ANSWER);
  // The number of the last request: an answer that is not the last one sent is dropped.
  const latestRef = useRef(0);
  const returnToRef = useRef<Element | null>(null);

  const request = useCallback(
    (text: string): void => {
      latestRef.current += 1;
      const turn = latestRef.current;

      void send(store, async () => {
        const entries = await findCommands(text);

        if (turn === latestRef.current) {
          setAnswer(answerOf(entries));
        }
      }).then((refusal) => {
        if (refusal !== null && turn === latestRef.current) {
          setAnswer(NO_ANSWER);
        }
      });
    },
    [store],
  );

  // Taken before the palette's own field takes the focus (layout effects run before the children's effects).
  useLayoutEffect(() => {
    if (open) {
      returnToRef.current = document.activeElement;
    }
  }, [open]);

  useEffect(() => {
    if (!open) {
      return;
    }
    request('');

    return (): void => {
      latestRef.current += 1;
      if (returnToRef.current instanceof HTMLElement) {
        returnToRef.current.focus();
      }
    };
  }, [open, request]);

  // A closed palette keeps nothing: it opens on an empty query.
  if (!open) {
    if (query !== '' || answer !== NO_ANSWER) {
      setQuery('');
      setAnswer(NO_ANSWER);
    }

    return null;
  }

  const { entries, highlight } = answer;
  const run = (entry: PaletteEntry | undefined): void => {
    if (entry?.enabled === true) {
      close();
      choose(entry.command);
    }
  };
  const move = (to: number): void => {
    setAnswer((before) => ({ ...before, highlight: to }));
  };
  const last = entries.length - 1;

  const lines = entries.map((entry, index): PaletteLineModel => ({
    choose: (): void => {
      run(entry);
    },
    chord: entry.chord === null ? null : keyLabel(entry.chord),
    enabled: entry.enabled,
    highlighted: index === highlight,
    key: JSON.stringify(entry.command),
    place: entry.place.map(tText),
    title: partsOf(tText(entry.title), entry.marks),
  }));

  return {
    close,
    empty: answer.settled && entries.length === 0 ? t('ui.palette.none') : null,
    lines,
    onKeyDown: (event): void => {
      if (keyPressOf(event).composing || event.altKey || event.ctrlKey || event.metaKey) {
        return;
      }
      switch (event.key) {
        case 'ArrowDown': {
          event.preventDefault();
          move(highlight >= last ? 0 : highlight + 1);
          break;
        }
        case 'ArrowUp': {
          event.preventDefault();
          move(highlight <= 0 ? Math.max(last, 0) : highlight - 1);
          break;
        }
        case 'End': {
          event.preventDefault();
          move(Math.max(last, 0));
          break;
        }
        case 'Enter': {
          event.preventDefault();
          run(entries[highlight]);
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
    },
    placeholder: t('ui.palette.placeholder'),
    query,
    setQuery: (next): void => {
      setQuery(next);
      request(next);
    },
  };
};
