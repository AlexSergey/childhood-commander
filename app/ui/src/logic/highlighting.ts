import type { CodeAnswer, CodeRequest, CodeRow } from './highlighter';
import type { CodeRunModel } from './models';

/**
 * How long the worker has for an answer, in milliseconds, the parsing before the first one counted: a text made to be hard
 * would keep it at work for minutes, and its tree grow all that time.
 */
const PATIENCE = 5_000;

/** The runs of rows, by their place in the text, with what each says; a row that was not answered is not among them. */
export type Codes = ReadonlyMap<number, { readonly runs: readonly CodeRunModel[]; readonly text: string }>;

/** The colours of one text. */
export type Highlighting = {
  /** Asks for the colours of these rows, the first of them first, in place of the rows that still wait to be asked for. */
  readonly ask: (rows: readonly CodeRow[]) => void;
  /** Ends the worker at once, whatever it does: nothing is told any more. */
  readonly end: () => void;
};

type Question = {
  /** The text of `language` whose rows are asked for, read once and once more when a row is not in it. */
  readonly language: string;
  readonly read: () => Promise<string>;
  /** Takes the colours of the rows asked for last, in place of those told before; none once there are none to come. */
  readonly tell: (codes: Codes) => void;
};

const codesOf = (rows: readonly CodeRow[], answer: NonNullable<CodeAnswer>): Codes =>
  new Map(
    answer.flatMap((runs, index) => {
      const row = rows[index];

      return row === undefined ? [] : [[row.start, { runs: runs ?? [], text: row.text }] as const];
    }),
  );

/**
 * Has a text parsed in a worker of its own, which keeps it: here it is let go of once it was sent. One question waits for
 * its answer at a time. A worker that does not start, fails or takes too long is ended and leaves the text plain.
 */
export const createHighlighting = ({ language, read, tell }: Question): Highlighting => {
  let text: null | string = null;
  let worker: null | Worker = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let asked: null | readonly CodeRow[] = null;
  let wanted: null | readonly CodeRow[] = null;
  let isReadAgain = false;
  let isEnded = false;

  const stop = (): void => {
    clearTimeout(timer);
    worker?.terminate();
    worker = null;
    asked = null;
  };

  const end = (): void => {
    isEnded = true;
    text = null;
    wanted = null;
    stop();
  };

  const giveUp = (): void => {
    if (!isEnded) {
      end();
      tell(new Map());
    }
  };

  const post = (to: Worker, request: CodeRequest): void => {
    to.postMessage(request);
  };

  const start = (whole: string): Worker => {
    const started = new Worker(new URL('highlight-worker.ts', import.meta.url), { type: 'module' });

    started.addEventListener('message', ({ data }: MessageEvent<CodeAnswer>) => {
      // What an ended worker had sent already may still come.
      if (worker === started) {
        take(data);
      }
    });
    started.addEventListener('error', (event) => {
      event.preventDefault();
      if (worker === started) {
        giveUp();
      }
    });
    post(started, { kind: 'text', language, text: whole });

    return started;
  };

  const goOn = (): void => {
    if (wanted === null || asked !== null) {
      return;
    }
    if (worker === null && text !== null) {
      try {
        worker = start(text);
      } catch {
        giveUp();

        return;
      }
      text = null;
    }
    if (worker !== null) {
      asked = wanted;
      wanted = null;
      post(worker, { kind: 'rows', rows: asked });
      timer = setTimeout(giveUp, PATIENCE);
    }
  };

  const begin = (): void => {
    void read()
      .then((whole) => {
        if (!isEnded) {
          text = whole;
          goOn();
        }
      })
      .catch(giveUp);
  };

  const take = (answer: CodeAnswer): void => {
    const rows = asked ?? [];

    clearTimeout(timer);
    asked = null;
    if (answer === null) {
      giveUp();

      return;
    }
    tell(codesOf(rows, answer));
    // A row that is not in the text was read after it. One with a wrong byte beside a cut never is, so that is once.
    if (answer.includes(null) && !isReadAgain) {
      isReadAgain = true;
      stop();
      wanted ??= rows;
      begin();
    }
    goOn();
  };

  begin();

  return {
    ask: (rows): void => {
      if (!isEnded) {
        wanted = rows;
        goOn();
      }
    },
    end,
  };
};
