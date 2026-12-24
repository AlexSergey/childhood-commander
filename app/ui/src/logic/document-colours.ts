import type { CodeRow } from './highlighter';
import type { CodeBlock, CodeRunModel, DocumentColours } from './models';

import { type Codes, createHighlighting, type Highlighting } from './highlighting';

/** The longest code that is coloured, in UTF-16 units: as the core's `WHOLE_TEXT` for a file shown as text. */
const LONGEST_CODE = 2_000_000;

const PLAIN: readonly CodeRunModel[] = [];

const rowsOf = (text: string): readonly CodeRow[] => {
  let start = 0;

  return text.split('\n').flatMap((line) => {
    const row = { start, text: line };

    start += line.length + 1;

    return line === '' ? [] : [row];
  });
};

/** The runs of each row in one list, in the units of the whole code. */
const runsIn = (codes: Codes): readonly CodeRunModel[] =>
  [...codes].flatMap(([start, { runs }]) =>
    runs.map(({ classes, from, to }) => ({ classes, from: start + from, to: start + to })),
  );

/**
 * The colours of the code blocks of a document. One worker is at work at a time, for one block, and is ended with it: a
 * block that takes too long, fails or is of an unknown language is plain from then on, and the next has its turn. Only
 * blocks in view are asked for, so one that left it before its turn is not parsed. `rest` ends what is at work; what is
 * asked for after it is done again.
 */
export const createDocumentColours = (): DocumentColours & { readonly rest: () => void } => {
  const told = new WeakMap<CodeBlock, readonly CodeRunModel[]>();
  const listeners = new Set<() => void>();
  const waiting = new Set<CodeBlock>();
  let working: null | { readonly block: CodeBlock; readonly highlighting: Highlighting } = null;

  const next = (): void => {
    const [block] = waiting;

    if (working !== null || block === undefined) {
      return;
    }
    const { language, text } = block;

    waiting.delete(block);
    if (language === null) {
      next();

      return;
    }
    const highlighting = createHighlighting({
      language,
      read: () => Promise.resolve(text),
      tell: (codes): void => {
        highlighting.end();
        working = null;
        told.set(block, runsIn(codes));
        for (const changed of listeners) {
          changed();
        }
        next();
      },
    });

    working = { block, highlighting };
    highlighting.ask(rowsOf(text));
  };

  return {
    ask: (block): (() => void) => {
      if (block.language !== null && block.text.length < LONGEST_CODE && !told.has(block) && working?.block !== block) {
        waiting.add(block);
        next();
      }

      return (): void => {
        waiting.delete(block);
      };
    },
    rest: (): void => {
      waiting.clear();
      working?.highlighting.end();
      working = null;
    },
    runsOf: (block): readonly CodeRunModel[] => told.get(block) ?? PLAIN,
    subscribe: (changed): (() => void) => {
      listeners.add(changed);

      return (): void => {
        listeners.delete(changed);
      };
    },
  };
};
