import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { CodeAnswer, CodeRow } from './highlighter';

import { playWorkers } from '../test/played-worker';
import { type Codes, createHighlighting, type Highlighting } from './highlighting';

const TEXT = 'let a = 1;\nlet b = 2;\n';
const first: CodeRow = { start: 0, text: 'let a = 1;' };
const second: CodeRow = { start: 11, text: 'let b = 2;' };
const LET = [{ classes: 'tok-keyword', from: 0, to: 3 }];

type Begun = { readonly highlighting: Highlighting; readonly reads: () => number; readonly told: readonly Codes[] };

const begun = async (read: () => Promise<string> = () => Promise.resolve(TEXT)): Promise<Begun> => {
  const told: Codes[] = [];
  let reads = 0;
  const highlighting = createHighlighting({
    language: 'Rust',
    read: () => {
      reads += 1;

      return read();
    },
    tell: (codes) => told.push(codes),
  });

  await vi.advanceTimersByTimeAsync(0);

  return { highlighting, reads: () => reads, told };
};

describe('highlighting', () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  describe('negative cases', () => {
    it('starts no worker while no rows are asked for', async () => {
      const workers = playWorkers();
      await begun();

      expect(workers).toHaveLength(0);
    });

    it('ends a worker that takes too long for the text, and starts no other', async () => {
      const workers = playWorkers();
      const { highlighting, reads, told } = await begun();
      highlighting.ask([first]);

      await vi.advanceTimersByTimeAsync(4_999);
      expect(workers[0]?.isEnded()).toBe(false);
      await vi.advanceTimersByTimeAsync(1);

      expect(workers[0]?.isEnded()).toBe(true);
      highlighting.ask([second]);
      await vi.advanceTimersByTimeAsync(60_000);
      expect([workers.length, reads(), told]).toEqual([1, 1, [new Map()]]);
    });

    it('ends a worker that takes too long for rows, whose colours go', async () => {
      const workers = playWorkers();
      const { highlighting, told } = await begun();
      highlighting.ask([first]);
      workers[0]?.answer([LET]);
      // Nothing is waited for: no time runs.
      await vi.advanceTimersByTimeAsync(60_000);
      expect(workers[0]?.isEnded()).toBe(false);

      highlighting.ask([second]);
      await vi.advanceTimersByTimeAsync(5_000);

      expect(workers[0]?.isEnded()).toBe(true);
      expect(told.at(-1)).toEqual(new Map());
    });

    it('leaves the text plain when the worker does not start', async () => {
      vi.stubGlobal(
        'Worker',
        vi.fn(() => {
          throw new Error('refused');
        }),
      );
      const { highlighting, told } = await begun();

      highlighting.ask([first]);
      highlighting.ask([second]);

      expect(told).toEqual([new Map()]);
    });

    it('leaves the text plain when the worker fails, and says nothing', async () => {
      const workers = playWorkers();
      const { highlighting, told } = await begun();
      highlighting.ask([first]);

      workers[0]?.fail();

      expect([workers[0]?.isEnded(), told]).toEqual([true, [new Map()]]);
    });

    it('leaves the text plain when it has no colours, or cannot be read', async () => {
      const workers = playWorkers();
      const unknown = await begun();
      unknown.highlighting.ask([first]);
      workers[0]?.answer(null);
      const refused = await begun(() => Promise.reject(new Error('refused')));

      expect([unknown.told, workers[0]?.isEnded()]).toEqual([[new Map()], true]);
      expect([refused.told, workers.length]).toEqual([[new Map()], 1]);
    });

    it('tells nothing once it was ended, whatever is on its way', async () => {
      const workers = playWorkers();
      const { highlighting, told } = await begun();
      highlighting.ask([first]);

      highlighting.end();

      expect(workers[0]?.isEnded()).toBe(true);
      workers[0]?.answer([LET]);
      workers[0]?.fail();
      highlighting.ask([second]);
      await vi.advanceTimersByTimeAsync(60_000);
      expect([told, workers.length]).toEqual([[], 1]);
    });

    it('starts no worker for a text that comes after the end', async () => {
      const workers = playWorkers();
      let give: (text: string) => void = () => undefined;
      const { highlighting, told } = await begun(
        () =>
          new Promise((resolve) => {
            give = resolve;
          }),
      );
      highlighting.ask([first]);
      highlighting.end();

      give(TEXT);
      await vi.advanceTimersByTimeAsync(0);

      expect([workers.length, told]).toEqual([0, []]);
    });

    it('has one question on its way, and after it the last one asked', async () => {
      const workers = playWorkers();
      const { highlighting } = await begun();
      const windows = Array.from({ length: 50 }, (_, index) => [{ start: index, text: String(index) }]);

      for (const rows of windows) {
        highlighting.ask(rows);
      }
      expect(workers[0]?.requests).toEqual([
        { kind: 'text', language: 'Rust', text: TEXT },
        { kind: 'rows', rows: windows[0] },
      ]);
      workers[0]?.answer([[]]);

      expect(workers[0]?.requests.slice(2)).toEqual([{ kind: 'rows', rows: windows[49] }]);
    });

    it('tells nothing of the rows that the answer leaves out', async () => {
      const workers = playWorkers();
      const { highlighting, reads, told } = await begun();
      highlighting.ask([first, second]);

      workers[0]?.answer([LET]);

      expect([told, reads()]).toEqual([[new Map([[0, { runs: LET, text: first.text }]])], 1]);
    });

    it('reads the text once more for a row that is not in it, and never again', async () => {
      const workers = playWorkers();
      const { highlighting, reads, told } = await begun();
      const missing: CodeAnswer = [LET, null];
      highlighting.ask([first, second]);

      workers[0]?.answer(missing);
      expect(workers[0]?.isEnded()).toBe(true);
      await vi.advanceTimersByTimeAsync(0);
      workers[1]?.answer(missing);
      highlighting.ask([second]);
      workers[1]?.answer([null]);
      await vi.advanceTimersByTimeAsync(0);

      expect([workers.length, reads(), workers[1]?.isEnded()]).toEqual([2, 2, false]);
      expect(told[1]).toEqual(
        new Map([
          [0, { runs: LET, text: first.text }],
          [11, { runs: [], text: second.text }],
        ]),
      );
    });
  });

  describe('positive cases', () => {
    it('sends the text once and tells the colours of each window', async () => {
      const workers = playWorkers();
      const { highlighting, reads, told } = await begun();

      highlighting.ask([first]);
      workers[0]?.answer([LET]);
      highlighting.ask([second]);
      workers[0]?.answer([LET]);

      expect(workers[0]?.requests.map(({ kind }) => kind)).toEqual(['text', 'rows', 'rows']);
      expect(told).toEqual([
        new Map([[0, { runs: LET, text: first.text }]]),
        new Map([[11, { runs: LET, text: second.text }]]),
      ]);
      expect(reads()).toBe(1);
    });
  });
});
