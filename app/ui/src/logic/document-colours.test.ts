import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { CodeBlock } from './models';

import { type PlayedWorker, playWorkers } from '../test/played-worker';
import { createDocumentColours } from './document-colours';

const code = (text: string, language: null | string = 'rust'): CodeBlock => ({ kind: 'code', language, text });
const flush = async (): Promise<void> => {
  for (let turn = 0; turn < 5; turn += 1) {
    await Promise.resolve();
  }
};
const at = (workers: readonly PlayedWorker[], index: number): PlayedWorker => {
  const worker = workers[index];

  if (worker === undefined) {
    throw new Error(`no worker ${String(index)}`);
  }

  return worker;
};

const RUN = { classes: 'tok-keyword', from: 0, to: 3 };

let workers: readonly PlayedWorker[] = [];

beforeEach(() => {
  vi.useFakeTimers();
  workers = playWorkers();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe('createDocumentColours', () => {
  describe('negative cases', () => {
    it('hundreds of blocks start one worker at a time', async () => {
      const colours = createDocumentColours();

      Array.from({ length: 300 }, (_, index) => code(`let ${String(index)}`)).forEach(colours.ask);
      await flush();
      expect(workers).toHaveLength(1);
      at(workers, 0).answer([[RUN]]);
      await flush();

      expect(workers).toHaveLength(2);
      expect(at(workers, 0).isEnded()).toBe(true);
      expect(at(workers, 1).isEnded()).toBe(false);
    });

    it('a block that takes too long stays plain and the next has its turn', async () => {
      const colours = createDocumentColours();
      const [heavy, light] = [code('heavy'), code('light')];
      colours.ask(heavy);
      colours.ask(light);
      await flush();

      vi.advanceTimersByTime(5_000);
      await flush();
      at(workers, 1).answer([[RUN]]);

      expect(at(workers, 0).isEnded()).toBe(true);
      expect([colours.runsOf(heavy), colours.runsOf(light)]).toEqual([[], [RUN]]);
      colours.ask(heavy);
      await flush();
      expect(workers).toHaveLength(2);
    });

    it('a worker that fails and a language nobody knows leave their block plain, and the next has its turn', async () => {
      const colours = createDocumentColours();
      [code('a'), code('b', 'no-such'), code('c')].forEach(colours.ask);
      await flush();

      at(workers, 0).fail();
      await flush();
      at(workers, 1).answer(null);
      await flush();

      expect(workers).toHaveLength(3);
    });

    it('a block that left the view before its turn is not parsed, and is asked for again once it is back', async () => {
      const colours = createDocumentColours();
      const [first, second] = [code('first'), code('second')];
      colours.ask(first);
      colours.ask(second)();
      await flush();
      at(workers, 0).answer([[RUN]]);
      await flush();
      expect(workers).toHaveLength(1);

      colours.ask(second);
      await flush();

      expect(workers).toHaveLength(2);
    });

    it('a block without a language, one too long and one coloured already ask for nothing', async () => {
      const colours = createDocumentColours();
      const done = code('done');

      colours.ask(code('plain', null));
      colours.ask(code('x'.repeat(2_000_000)));
      await flush();
      expect(workers).toHaveLength(0);
      colours.ask(done);
      await flush();
      at(workers, 0).answer([[RUN]]);
      colours.ask(done);
      await flush();

      expect(workers).toHaveLength(1);
    });

    it('nothing is at work once it rests, and what is asked for then is done', async () => {
      const colours = createDocumentColours();
      const block = code('one');
      colours.ask(block);
      colours.ask(code('two'));
      await flush();

      colours.rest();
      await flush();
      expect([workers.length, at(workers, 0).isEnded()]).toEqual([1, true]);
      colours.ask(block);
      await flush();
      at(workers, 1).answer([[RUN]]);

      expect(colours.runsOf(block)).toEqual([RUN]);
    });
  });

  describe('positive cases', () => {
    it('the runs of the lines are told in the units of the whole block', async () => {
      const colours = createDocumentColours();
      const block = code('let a\n\nlet b');
      const changed = vi.fn();
      const stop = colours.subscribe(changed);
      colours.ask(block);
      await flush();

      expect(at(workers, 0).requests).toEqual([
        { kind: 'text', language: 'rust', text: 'let a\n\nlet b' },
        {
          kind: 'rows',
          rows: [
            { start: 0, text: 'let a' },
            { start: 7, text: 'let b' },
          ],
        },
      ]);
      at(workers, 0).answer([[RUN], [RUN]]);

      expect(colours.runsOf(block)).toEqual([RUN, { classes: 'tok-keyword', from: 7, to: 10 }]);
      expect(colours.runsOf(block)).toBe(colours.runsOf(block));
      expect(changed).toHaveBeenCalledOnce();
      stop();
      colours.ask(code('other'));
      await flush();
      at(workers, 1).answer([[RUN]]);
      expect(changed).toHaveBeenCalledOnce();
    });
  });
});
