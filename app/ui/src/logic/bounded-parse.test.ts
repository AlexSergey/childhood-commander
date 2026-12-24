import { describe, expect, it } from 'vitest';

import { MOST_KEPT, parseWithin, type Steps } from './bounded-parse';

const TREE = 'the tree';

/** A parse of `count` steps, each of which changes what the parse says of itself, and how many of them were made. */
const steps = (
  count: number,
  change: (parse: Record<string, unknown>, step: number) => void = () => undefined,
): { readonly made: () => number; readonly parse: Steps<string> } => {
  let made = 0;
  const parse = {
    advance: (): null | string => {
      made += 1;
      change(parse, made);

      return made < count ? null : TREE;
    },
  };

  return { made: () => made, parse };
};

/** A stack that counts as `kept`. */
const stackOf = (kept: number): object => ({ stack: { length: kept - 60 } });

const TENTH = MOST_KEPT / 10;

describe('parseWithin', () => {
  describe('negative cases', () => {
    it('gives up once the stacks made one after another are too much', () => {
      const { made, parse } = steps(100, (own) => {
        own.stacks = [stackOf(TENTH)];
      });

      expect([parseWithin(parse), made()]).toEqual([null, 11]);
    });

    it('gives up once too many parsers were made inside', () => {
      const { made, parse } = steps(100, (own, step) => {
        own.inner = { length: (step * TENTH) / 600 };
      });

      expect([parseWithin(parse), made()]).toEqual([null, 11]);
    });

    it('counts the parser that is at work inside others', () => {
      const base = steps(100, (own) => {
        own.baseParse = { baseParse: { stacks: [stackOf(TENTH)] }, inner: [] };
      });
      const inner = steps(100, (own) => {
        own.baseParse = null;
        own.innerDone = 1;
        own.inner = [{ parse: {} }, { parse: { stacks: [stackOf(TENTH)] } }];
      });

      expect([parseWithin(base.parse), base.made()]).toEqual([null, 11]);
      // The two parsers made count too.
      expect([parseWithin(inner.parse), inner.made()]).toEqual([null, 10]);
    });
  });

  describe('positive cases', () => {
    it('goes on to the tree where nothing is known of what the parser keeps', () => {
      const changes = [
        {},
        { inner: 3, stacks: 7 },
        { stacks: [] },
        { stacks: [null] },
        { stacks: [{ stack: 'none' }] },
        { baseParse: 'none', inner: [{}], innerDone: 'none' },
      ];

      for (const change of changes) {
        const { parse } = steps(1_000, (own) => Object.assign(own, structuredClone(change)));

        expect(parseWithin(parse)).toBe(TREE);
      }
    });

    it('counts a stack that stays once', () => {
      const stack = stackOf(TENTH);
      const { parse } = steps(1_000, (own) => {
        own.stacks = [stack];
      });

      expect(parseWithin(parse)).toBe(TREE);
    });

    it('takes what comes to just the most', () => {
      const { parse } = steps(11, (own) => {
        own.stacks = [stackOf(TENTH)];
      });

      expect(parseWithin(parse)).toBe(TREE);
    });
  });
});
