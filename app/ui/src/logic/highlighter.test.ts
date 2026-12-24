import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import { type CodeAnswer, type CodeRow, createHighlighter, MOST_RUNS, type RowRuns } from './highlighter';

const names = JSON.parse(
  readFileSync(join(import.meta.dirname, '../../../../fixtures/viewer/languages.json'), 'utf8'),
) as readonly string[];

const RUST = 'fn main() {\n    let answer = "forty two"; // told\n}\n';

/** One half of a character without the other. */
const HALF = /\p{Surrogate}/u;

const answerTo = (text: string, language: string, rows: readonly CodeRow[]): Promise<CodeAnswer> =>
  new Promise((resolve) => {
    const highlighter = createHighlighter(resolve);

    highlighter({ kind: 'text', language, text });
    highlighter({ kind: 'rows', rows });
  });

/** The rows of `text`, as the core cuts it. */
const rowsOf = (text: string): readonly CodeRow[] => {
  let start = 0;

  return text.split('\n').map((line) => {
    const row = { start, text: line };

    start += line.length + 1;

    return row;
  });
};

/** What is coloured of a row, and how. */
const words = (row: string, runs: RowRuns | undefined): readonly (readonly [string, string])[] =>
  (runs ?? []).map(({ classes, from, to }) => [row.slice(from, to), classes]);

describe('highlighter', () => {
  describe('negative cases', () => {
    it('a name nobody knows has no colours', async () => {
      for (const name of ['', 'Plain text', 'Rus', 'rust-lang']) {
        await expect(answerTo(RUST, name, rowsOf(RUST))).resolves.toBeNull();
      }
    });

    it('rows asked for without a text have no colours', async () => {
      await expect(
        new Promise((resolve) => {
          createHighlighter(resolve)({ kind: 'rows', rows: [] });
        }),
      ).resolves.toBeNull();
    });

    it('a row that is not in the text at its place is told', async () => {
      const answer = await answerTo(RUST, 'Rust', [
        { start: 0, text: 'fn main() {' },
        { start: 1, text: 'fn main() {' },
        { start: 900, text: 'fn' },
      ]);

      expect(answer?.map((runs) => runs === null)).toEqual([false, true, true]);
    });

    it('a broken text parses', async () => {
      for (const text of ['fn (((( "open', '}}}} let', '\u0000\uFFFD', '']) {
        await expect(answerTo(text, 'Rust', rowsOf(text))).resolves.not.toBeNull();
      }
    });

    it('no run ends inside a character', async () => {
      const cut = [
        ['Python', String.raw`"a\😀b"`],
        ['R', String.raw`"\😀"`],
        ['Ruby', '?😀'],
        ['Erlang', '$😀'],
        ['Groovy', 'a.😀'],
      ] as const;

      for (const [language, text] of cut) {
        const [runs] = (await answerTo(text, language, [{ start: 0, text }])) ?? [];

        expect(runs).not.toEqual([]);
        for (const [word] of words(text, runs)) {
          expect(word).not.toMatch(HALF);
        }
      }
    });

    it('the rows from the one with too many runs on are not answered', async () => {
      const line = '1,'.repeat(1_000);
      const text = `[\n${`${line}\n`.repeat(30)}1]`;
      const rows = rowsOf(text);
      const answer = (await answerTo(text, 'JSON', rows)) ?? [];
      const counts = answer.map((runs) => runs?.length ?? 0);

      expect(answer.length).toBeGreaterThan(5);
      expect(answer.length).toBeLessThan(rows.length);
      expect(counts).not.toContain(0);
      expect(counts.reduce((sum, count) => sum + count, 0)).toBeLessThanOrEqual(MOST_RUNS);
    });

    it('a row with more runs than an answer may have is plain, and those after it are answered', async () => {
      const text = `[\n${'1,'.repeat(MOST_RUNS)}\n1]`;
      const answer = (await answerTo(text, 'JSON', rowsOf(text))) ?? [];

      expect(answer.map((runs) => runs?.length)).toEqual([1, 0, 2]);
    });

    it('a text of one of the older modes with a line too long for them has no colours', async () => {
      const line = 'echo "a" '.repeat(3_000).slice(0, 20_001);

      for (const text of [line, `echo\n${line}`, `echo\n${line}\necho`]) {
        await expect(answerTo(text, 'Shell', [{ start: 0, text: 'echo' }])).resolves.toBeNull();
      }
    });

    it('a parser that keeps a stack for each error is given up', { timeout: 30_000 }, async () => {
      await expect(answerTo('if('.repeat(20_000), 'C', [{ start: 0, text: 'if(' }])).resolves.toBeNull();
    });

    it('a parser that makes one more for each place is given up', { timeout: 30_000 }, async () => {
      await expect(answerTo('<a>'.repeat(100_000), 'Markdown', [{ start: 0, text: '<a>' }])).resolves.toBeNull();
    });
  });

  describe('positive cases', () => {
    it('knows every language of the core', { timeout: 30_000 }, async () => {
      expect(names.length).toBeGreaterThan(50);
      for (const name of names) {
        await expect(answerTo('x\n', name, rowsOf('x\n'))).resolves.not.toBeNull();
      }
    });

    it('tells the runs of a row by its own places', async () => {
      const rows = rowsOf(RUST);
      const answer = await answerTo(RUST, 'Rust', rows);
      const told = words(rows[1]?.text ?? '', answer?.[1]);

      expect(told).toContainEqual(['let', 'tok-keyword']);
      expect(told).toContainEqual(['"forty two"', 'tok-string']);
      expect(told).toContainEqual(['// told', 'tok-comment']);
    });

    it('the runs of a row are those of the whole text', async () => {
      // A row may begin and end inside a run.
      const [from, to] = [RUST.indexOf('rty'), RUST.indexOf('told')];
      const [all, part] =
        (await answerTo(RUST, 'Rust', [
          { start: 0, text: RUST },
          { start: from, text: RUST.slice(from, to) },
        ])) ?? [];
      const clipped = (all ?? [])
        .filter((run) => run.from < to && run.to > from)
        .map((run) => ({ ...run, from: Math.max(run.from, from) - from, to: Math.min(run.to, to) - from }));

      expect(clipped).not.toEqual([]);
      expect(part).toEqual(clipped);
    });

    it('colours a long table and a long list of a Markdown text', async () => {
      for (const line of ['| `one` | **two** |', '1. an item with `code`']) {
        const text = `| a | b |\n| --- | --- |\n${`${line}\n`.repeat(2_000)}`;
        const row = { start: text.lastIndexOf(line), text: line };

        expect((await answerTo(text, 'Markdown', [row]))?.[0]).not.toEqual([]);
      }
    });

    it('reads a language of one of the older modes', async () => {
      const text = 'echo "hello" # said';
      const [runs] = (await answerTo(text, 'Shell', [{ start: 0, text }])) ?? [];

      expect(words(text, runs)).toContainEqual(['# said', 'tok-comment']);
    });

    it('a line as long as the older modes may read, and many of them, have their colours', async () => {
      const line = 'echo "a" '.repeat(3_000).slice(0, 20_000);
      const [runs] = (await answerTo(`${line}\n${line}`, 'Shell', [{ start: 0, text: 'echo "a"' }])) ?? [];

      expect(words('echo "a"', runs)).toContainEqual(['"a"', 'tok-string']);
    });

    it('a parser of the other kind reads a line of any length', async () => {
      const text = `[${'1,'.repeat(100_000)}1]`;
      const [runs] = (await answerTo(text, 'JSON', [{ start: text.length - 2, text: '1]' }])) ?? [];

      expect(words('1]', runs)).toContainEqual(['1', 'tok-number']);
    });

    it('answers each question in its order', async () => {
      const answers: CodeAnswer[] = [];

      await new Promise<void>((resolve) => {
        const highlighter = createHighlighter((answer) => {
          if (answers.push(answer) === 2) {
            resolve();
          }
        });

        highlighter({ kind: 'text', language: 'Rust', text: RUST });
        highlighter({ kind: 'rows', rows: [{ start: 0, text: 'fn' }] });
        highlighter({ kind: 'rows', rows: [] });
      });

      expect(answers).toEqual([[[{ classes: 'tok-keyword', from: 0, to: 2 }]], []]);
    });
  });
});
