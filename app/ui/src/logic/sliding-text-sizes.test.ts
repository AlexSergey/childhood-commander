import { describe, expect, it } from 'vitest';

import {
  EDGE,
  type LaidOut,
  layOut,
  LINE,
  type MadeText,
  numbersFrom,
  rowsOf,
  windowAbout,
} from '../test/laid-out-text';
import { createSlidingText, type RowsAsked, type SlidingText } from './sliding-text';

const MIB = 1_048_576;
const KIB = 1024;

/** No more places than this are asked for until the text is at rest. */
const FEW = 3;

type Made = {
  readonly heights?: readonly number[];
  readonly text: MadeText;
  /** The height of the view in pixels. */
  readonly view: () => number;
};

type Opened = LaidOut & {
  readonly asked: () => number;
  /** Answers what is asked until nothing is; fails when that takes more than `most`. */
  readonly rest: (most?: number) => void;
  /** Nothing was scrolled for a while. */
  readonly settle: () => void;
  readonly text: SlidingText;
  readonly view: () => number;
};

const open = ({ heights, text: made, view }: Made): Opened => {
  const asked: RowsAsked[] = [];
  let answered = 0;
  let settle = (): void => undefined;
  const text = createSlidingText(
    (rows) => {
      asked.push(rows);

      return Promise.resolve(true);
    },
    (act): (() => void) => {
      settle = act;

      return () => undefined;
    },
  );
  const byOffset = new Map(rowsOf(made).map(({ offset }, index) => [offset, heights?.[index] ?? LINE]));
  const laidOut = layOut(text, view, (offset) => byOffset.get(offset) ?? LINE, EDGE);
  text.receive(windowAbout(made, { kind: 'start' }, 0));

  const rest = (most = FEW): void => {
    const before = asked.length;

    for (let next = asked[answered]; next !== undefined; next = asked[answered]) {
      answered += 1;
      text.receive({ ...windowAbout(made, next.at, next.before), answers: next.asked });
      // The web view tells of each scroll, those of the rows put at their place too.
      text.onScrolled();
      expect(asked.length - before, 'places asked for with no input').toBeLessThanOrEqual(most);
    }
  };
  rest();

  return {
    ...laidOut,
    asked: () => asked.length,
    rest,
    settle: (): void => {
      settle();
    },
    text,
    view,
  };
};

const evenly = (rows: number, bytes: number): MadeText => ({
  bytes: Array.from({ length: rows }, () => bytes),
  windowBytes: MIB,
});

const lines = (count: number): (() => number) => {
  const height = count * LINE;

  return () => height;
};

type Rows = readonly { readonly height: number; readonly offset: number }[];

/** How far the view is down the whole file, in pixels. */
const depthOf = ({ seen }: Opened, rows: Rows): number => {
  const { past, top } = seen() ?? { past: 0, top: 0 };

  return rows.reduce((sum, { height, offset }) => sum + (offset < top ? height : 0), past);
};

/**
 * Goes one way by steps to the end there, the answers `late` steps behind. The view moves by the whole of each step and
 * by nothing else, so no row is passed over; it stands at the end and goes nowhere from there.
 */
const goThrough = (opened: Opened, rows: Rows, step: number, late = 0): void => {
  const whole = rows.reduce((sum, { height }) => sum + height, 0);
  const writes = opened.writes();
  let depth = depthOf(opened, rows);
  let guard = 0;
  const heightAt = new Map(rows.map(({ height, offset }) => [offset, height]));
  const held = (): number =>
    (opened.text.rows() ?? []).reduce((sum, { offset }) => sum + (heightAt.get(offset) ?? 0), 0);
  const isThere = (): boolean => {
    const { bottom, bottomPart, past, top } = opened.seen() ?? { bottom: 0, bottomPart: 0, past: 1, top: 0 };

    return step > 0 ? bottom === rows.at(-1)?.offset && bottomPart === 1 : top === 0 && past <= 0;
  };

  while (!isThere()) {
    opened.scroll(step);
    guard += 1;
    // With late answers it may be above the first row by then, which comes to its top.
    if (!isThere() && depth + step >= -EDGE) {
      expect(depthOf(opened, rows)).toBeCloseTo(depth + step);
    }
    if (guard % (late + 1) === 0) {
      const before = depthOf(opened, rows);
      // Rows that no window held come in half a window at a time.
      opened.rest(late === 0 ? FEW + 1 + Math.ceil((3 * Math.abs(step)) / held()) : 50);
      const after = depthOf(opened, rows);
      // Beyond the last row there is nothing: the view comes back to it.
      if (after < whole - opened.view() && before >= 0) {
        expect(after).toBeCloseTo(before);
      }
    }
    if (guard % 40 === 0) {
      const { bottom, bottomPart, past, top } = opened.seen() ?? {};
      opened.settle();
      expect(opened.seen()).toMatchObject({ bottom, bottomPart, past, top });
    }
    depth = depthOf(opened, rows);
    expect(guard, 'steps').toBeLessThan(200_000);
  }
  opened.rest(50);
  opened.scroll(step + Math.sign(step) * EDGE);
  opened.rest();
  expect(opened.seen()).toMatchObject(step > 0 ? { bottom: rows.at(-1)?.offset } : { top: 0 });
  if (step < 0) {
    expect(opened.seen()?.past).toBe(-EDGE);
  }
  expect(opened.writes() - writes, 'scrolls of the rows themselves').toBeLessThanOrEqual(Math.floor(guard / 40));
};

describe('a sliding text in a view of any height', () => {
  describe('negative cases', () => {
    it.each([
      [160, 100],
      [161, 100],
      [213, 100],
      [255, 100],
      // Fewer rows than the view has room for.
      [300, 100],
      // Windows cut by their bytes: of 128, 64 and 42 rows.
      [34, 8 * KIB],
      [67, 8 * KIB],
      [76, 8 * KIB],
      [140, 8 * KIB],
      [34, 16 * KIB],
      [67, 16 * KIB],
      [34, 24 * KIB],
      [67, 24 * KIB],
    ])('%i rows in the view, rows of %i bytes: a jump comes to rest where it was asked', (view, bytes) => {
      const opened = open({ text: evenly(4_000, bytes), view: lines(view) });
      const before = opened.asked();

      opened.text.jump({ kind: 'fraction', of: 5_000 });
      opened.rest();

      expect(opened.top()).toBe(2_000 * bytes);
      expect(opened.asked() - before).toBeLessThanOrEqual(2);
    });

    it.each([97, 120, 140, 159, 160, 200])('%i rows in the view: not a window for each new top row', (view) => {
      const opened = open({ text: evenly(4_000, 100), view: lines(view) });
      opened.text.jump({ kind: 'fraction', of: 5_000 });
      opened.rest();
      const before = opened.asked();

      for (let turn = 0; turn < 200; turn += 1) {
        opened.scroll(LINE);
        opened.rest();
      }
      expect(opened.top()).toBe(2_200 * 100);
      expect(opened.asked() - before).toBeLessThanOrEqual(20);

      for (let turn = 0; turn < 200; turn += 1) {
        opened.scroll(-LINE);
        opened.rest();
      }
      expect(opened.top()).toBe(2_000 * 100);
      expect(opened.asked() - before).toBeLessThanOrEqual(40);
    });

    it.each([
      [67, 16 * KIB, 64],
      [97, 24 * KIB, 42],
      [300, 100, 256],
    ])('%i rows in the view, windows of fewer: a page key goes by the window less a row', (view, bytes, window) => {
      const opened = open({ text: evenly(4_000, bytes), view: lines(view) });
      opened.text.jump({ kind: 'fraction', of: 5_000 });
      opened.rest();
      const from = opened.top();
      const before = opened.asked();

      opened.text.onKey('PageUp');
      opened.rest(4);
      expect(opened.top()).toBe(from - (window - 1) * bytes);
      expect(opened.asked() - before).toBeLessThanOrEqual(4);
      opened.text.onKey('PageDown');
      opened.rest(4);

      expect(opened.top()).toBe(from);
    });

    it('a place inside the rows, too near to their end to fill the view, is at the top all the same', () => {
      const opened = open({ text: evenly(4_000, 100), view: lines(40) });

      opened.text.jump({ kind: 'offset', offset: 240 * 100 });
      expect(opened.top()).toBe(240 * 100);
      opened.rest();

      expect(opened.top()).toBe(240 * 100);
      expect(opened.seen()).toMatchObject({ bottom: 279 * 100, bottomPart: 1 });
    });

    it('a view made higher keeps the row at the top and is filled', () => {
      let height = 20 * LINE;
      const opened = open({ text: evenly(4_000, 100), view: () => height });
      opened.text.jump({ kind: 'fraction', of: 5_000 });
      opened.rest();
      const before = opened.asked();

      height = 200 * LINE;
      opened.text.onResized();
      opened.rest();

      expect(opened.seen()).toMatchObject({ bottom: 2_199 * 100, bottomPart: 1, top: 2_000 * 100 });
      expect(opened.asked() - before).toBeLessThanOrEqual(1);
    });
  });

  describe('positive cases', () => {
    it.each([160, 213, 240])('%i rows in the view are all filled', (view) => {
      const opened = open({ text: evenly(4_000, 100), view: lines(view) });

      opened.text.jump({ kind: 'fraction', of: 5_000 });
      opened.rest();

      expect(opened.seen()).toMatchObject({ bottom: (2_000 + view - 1) * 100, bottomPart: 1 });
    });

    it.each(Array.from({ length: 60 }, (_, index) => index + 1))(
      'any rows in any view: a jump comes to rest, and each row is reached by the wheel (%i)',
      // The heaviest seed takes 2 s with the coverage, and three times that beside every other test.
      { timeout: 30_000 },
      (seed) => {
        const next = numbersFrom(seed * 7_919);
        const count = 300 + next(500);
        const view = LINE * (2 + next(next(2) === 0 ? 70 : 300)) + next(LINE);
        // A window of 20 rows and more: the core's are never of fewer.
        const windowBytes = 100 * (20 + next(next(2) === 0 ? 120 : 500));
        const isEven = next(2) === 0;
        const isWrapped = next(2) === 0;
        const bytes = Array.from({ length: count }, () => (isEven ? 100 : 1 + next(100)));
        const heights = Array.from({ length: count }, () =>
          isWrapped ? LINE * (1 + (next(12) === 0 ? next(Math.ceil((view / LINE) * 2)) : next(3))) : LINE,
        );
        const text = { bytes, windowBytes };
        const rows = rowsOf(text).map((row, index) => ({ ...row, height: heights[index] ?? LINE }));
        const opened = open({ heights, text, view: () => view });

        for (let turn = 0; turn < 12; turn += 1) {
          const wished = next(count);
          opened.text.jump({ kind: 'offset', offset: rows[wished]?.offset ?? 0 });
          opened.rest();
          // The row asked for, or the last one that can be at the top.
          let left = view - EDGE;
          let last = count;
          while (left > 0 && last > 0) {
            last -= 1;
            left -= heights[last] ?? LINE;
          }
          // Where the last rows do not fill the view with one to spare, it is empty under them: any row can be there.
          const held = windowAbout(text, { kind: 'end' }, 0).rows.length;
          const canFill = heights.slice(1 - held).reduce((sum, height) => sum + height, EDGE) >= view;
          last = canFill ? last : count;
          expect(opened.top()).toBe(rows[Math.min(wished, last)]?.offset);
        }
        opened.text.jump({ kind: 'end' });
        opened.rest();
        expect(opened.seen()).toMatchObject({ bottom: rows.at(-1)?.offset, bottomPart: 1 });
        opened.text.jump({ kind: 'start' });
        opened.rest();
        const step = 1 + next(view);
        goThrough(opened, rows, step);
        goThrough(opened, rows, -step);
        const late = next(4);
        opened.text.jump({ kind: 'fraction', of: next(10_000) });
        opened.rest();
        goThrough(opened, rows, -step, late);
        goThrough(opened, rows, step, late);
      },
    );
  });
});
