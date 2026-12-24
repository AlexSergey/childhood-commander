import { useCallback, useEffect, useRef, useState } from 'react';

import type { TextBody, TextRow, ViewerId } from '../ipc/bindings.generated';
import type { CodeRow } from './highlighter';
import type { CodeRunModel } from './models';
import type { SeenRows } from './sliding-rows';

import { readViewerText } from '../ipc';
import { type Codes, createHighlighting, type Highlighting } from './highlighting';

/** The runs of a row of the text shown, in its own units. */
export type CodeOf = (row: TextRow) => readonly CodeRunModel[];

/** Has a function called with the rows in view each time the scroll came to rest; what it gives takes that back. */
export type SubscribeRest = (rested: (seen: Pick<SeenRows, 'bottom' | 'top'>) => void) => () => void;

/** What was asked for last: the rows drawn, from the one at the index `from` on. */
type Asked = { readonly from: number; readonly rows: readonly TextRow[] };

/** The colours told last, and which text they are of. */
type Told = { readonly codes: Codes; readonly key: string };

const PLAIN: readonly CodeRunModel[] = [];

/** Which text the colours are of: another file, reading, encoding or language is another one. */
const keyOf = (viewer: null | ViewerId, body: null | TextBody): null | string =>
  viewer === null || body === null || !body.whole || body.language === null
    ? null
    : JSON.stringify([viewer, body.read, body.encoding, body.language]);

/** The rows about the one at `top`, which are asked for from it on. */
const askedAbout = (rows: readonly TextRow[], top: number): Asked => ({
  from: Math.max(
    rows.findIndex(({ offset }) => offset >= top),
    0,
  ),
  rows,
});

/** The rows whose place in the text is known: those from `from` on, then those before it, as the first are seen. */
const codeRows = ({ from, rows }: Asked): readonly CodeRow[] =>
  [...rows.slice(from), ...rows.slice(0, from)].flatMap(({ start, text }) => (start === null ? [] : [{ start, text }]));

/**
 * The colours of the rows drawn of the text shown, by its language: the text is asked for once it is kept whole, and is
 * parsed off the window's thread. A row is plain until its colours are told, where it is not the one at its place in
 * the text, and where the rows before it have as many runs as a window may. Those are asked for anew, from the row at the
 * top on, once the scroll is at rest and one in view had no answer.
 */
export const useHighlight = (
  viewer: null | ViewerId,
  body: null | TextBody,
  rows: null | readonly TextRow[],
  subscribeRest: SubscribeRest,
): CodeOf => {
  const key = keyOf(viewer, body);
  const language = body?.language ?? null;
  const anchor = body?.anchor ?? 0;
  const [told, setTold] = useState<null | Told>(null);
  const highlightingRef = useRef<Highlighting | null>(null);
  const askedRef = useRef<Asked | null>(null);

  // The colours go with what they were of.
  if (told !== null && told.key !== key) {
    setTold(null);
  }

  useEffect(() => {
    if (viewer === null || key === null || language === null) {
      return;
    }
    const highlighting = createHighlighting({
      language,
      read: () => readViewerText(viewer),
      tell: (codes) => {
        setTold({ codes, key });
      },
    });

    highlightingRef.current = highlighting;

    return (): void => {
      highlightingRef.current = null;
      highlighting.end();
    };
  }, [key, language, viewer]);

  // After the effect that begins them: the rows of a text that is new are asked for too.
  useEffect(() => {
    if (key !== null && rows !== null) {
      askedRef.current = askedAbout(rows, anchor);
      highlightingRef.current?.ask(codeRows(askedRef.current));
    }
  }, [anchor, key, rows]);

  useEffect(() => {
    if (key === null || rows === null) {
      return;
    }
    const codes = told?.key === key ? told.codes : null;

    return subscribeRest(({ bottom, top }) => {
      const isLeftOut = rows.some(
        ({ offset, start }) => offset >= top && offset <= bottom && start !== null && codes?.has(start) !== true,
      );
      const asked = askedAbout(rows, top);

      // The same question has the same answer, or waits for it.
      if (isLeftOut && (askedRef.current?.rows !== rows || askedRef.current.from !== asked.from)) {
        askedRef.current = asked;
        highlightingRef.current?.ask(codeRows(asked));
      }
    });
  }, [key, rows, subscribeRest, told]);

  return useCallback<CodeOf>(
    ({ start, text }) => {
      const code = told?.key === key && start !== null ? told.codes.get(start) : undefined;

      return code?.text === text ? code.runs : PLAIN;
    },
    [key, told],
  );
};
