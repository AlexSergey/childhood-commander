// The only file that imports the parsers. It runs in a worker of its own (`highlight-worker.ts`), so a parser that
// takes long holds nothing that is drawn; each language is a chunk of its own. The window takes the types alone.
import { LanguageDescription, StreamLanguage } from '@codemirror/language';
import { languages } from '@codemirror/language-data';
import { classHighlighter, highlightTree } from '@lezer/highlight';

import type { CodeRunModel } from './models';

import { parseWithin } from './bounded-parse';

/**
 * The runs of each row asked for, in the order asked; `null` for a text that has no colours. The rows past the most runs
 * an answer may have are not in it.
 */
export type CodeAnswer = null | readonly RowRuns[];

/** What the worker is sent: its one text first, then rows whose colours are asked for. */
export type CodeRequest =
  | { readonly kind: 'rows'; readonly rows: readonly CodeRow[] }
  | { readonly kind: 'text'; readonly language: string; readonly text: string };

/** A row of the text: what it says, and the UTF-16 units before it in the text. */
export type CodeRow = { readonly start: number; readonly text: string };

/** The runs of a row, in its own units; `null` for a row that is not in the text at its place. */
export type RowRuns = null | readonly CodeRunModel[];

/**
 * How many runs one answer has at most: each is a part of the page, and a window of rows of a data file would have
 * hundreds of thousands. The rows past them are plain until they are asked for first.
 */
export const MOST_RUNS = 20_000;

/**
 * The longest line that an older parser is given, in UTF-16 units. It reads a line by regular expressions, and a worker
 * that is ended goes on until the one at work is done: for a line of 400 000 digits that was half a minute,
 * for one of 100 000 characters 17 s in the slowest of them, and for one of this length a tenth of a second.
 */
const LONGEST_LINE = 20_000;

type Tree = Parameters<typeof highlightTree>[0];

const NONE: readonly CodeRunModel[] = [];

/** `at`, or the place after it when it is between the two halves of a character. */
const wholeAt = (text: string, at: number): number => ((text.codePointAt(at - 1) ?? 0) > 0xff_ff ? at + 1 : at);

const runsOf = (tree: Tree, { start, text }: CodeRow): readonly CodeRunModel[] => {
  const runs: CodeRunModel[] = [];
  const add = (from: number, to: number, classes: string): void => {
    // The parsers read by units: a run may end inside a character.
    const first = wholeAt(text, Math.max(from - start, 0));
    const last = wholeAt(text, Math.min(to - start, text.length));

    if (first < last) {
      runs.push({ classes, from: first, to: last });
    }
  };

  try {
    highlightTree(tree, classHighlighter, add, start, start + text.length);
  } catch {
    // A tree too deep to be walked.
    return NONE;
  }

  return runs;
};

/**
 * The runs of each of `rows`, up to the one that would make them more than `MOST_RUNS`. A row that has more by itself is
 * plain, so that those after it are not kept from theirs.
 */
const answerTo = (whole: string, tree: Tree, rows: readonly CodeRow[]): readonly RowRuns[] => {
  const answer: RowRuns[] = [];
  let left = MOST_RUNS;

  for (const row of rows) {
    const runs = whole.startsWith(row.text, row.start) ? runsOf(tree, row) : null;
    const drawn = runs !== null && runs.length > MOST_RUNS ? NONE : runs;

    left -= drawn?.length ?? 0;
    if (left < 0) {
      break;
    }
    answer.push(drawn);
  }

  return answer;
};

/** Whether a line of `text` is longer than `most`; the older parsers know no other end of a line than this. */
const hasLongerLine = (text: string, most: number): boolean => {
  for (let from = 0; text.length - from > most;) {
    const end = text.indexOf('\n', from);

    if (end === -1 || end - from > most) {
      return true;
    }
    from = end + 1;
  }

  return false;
};

const parse = async (text: string, name: string): Promise<null | Tree> => {
  const description = LanguageDescription.matchLanguageName(languages, name, false);

  if (description === null) {
    return null;
  }
  const { language } = await description.load();

  return language instanceof StreamLanguage && hasLongerLine(text, LONGEST_LINE)
    ? null
    : parseWithin(language.parser.startParse(text));
};

/** Takes what the worker is sent, and answers each question about rows by `answer`, in their order. */
export const createHighlighter = (answer: (runs: CodeAnswer) => void): ((request: CodeRequest) => void) => {
  let whole = '';
  let parsed = Promise.resolve<null | Tree>(null);

  return (request) => {
    if (request.kind === 'text') {
      whole = request.text;
      // A chunk that does not load and a parser that throws leave the text plain.
      parsed = parse(whole, request.language).catch(() => null);

      return;
    }
    void parsed.then((tree) => {
      answer(tree === null ? null : answerTo(whole, tree, request.rows));
    });
  };
};
