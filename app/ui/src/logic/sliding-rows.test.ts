import { describe, expect, it } from 'vitest';

import {
  beforeOf,
  beforeSlide,
  endsOf,
  placeIn,
  type RowsWindow,
  type SeenRows,
  slideFrom,
  startsInside,
  thumbOf,
} from './sliding-rows';

const END = { kind: 'end' } as const;

/** Rows `first` to `last` (that one excluded) of eight bytes each, of a file of `total`. */
const windowOf = (first: number, last: number, total: number, anchor = first): RowsWindow => ({
  anchor: anchor * 8,
  rows: Array.from({ length: last - first }, (_, index) => ({
    end: (first + index + 1) * 8,
    offset: (first + index) * 8,
  })),
  size: total * 8,
});

const seen = (top: number, bottom: number, over: Partial<SeenRows> = {}): SeenRows => ({
  bottom: bottom * 8,
  bottomPart: 1,
  past: 0,
  top: top * 8,
  topPart: 0,
  ...over,
});

const EMPTY: RowsWindow = { anchor: 0, rows: [], size: 0 };

describe('sliding rows', () => {
  describe('negative cases', () => {
    it('asks for no slide at either end of the file', () => {
      expect(slideFrom(windowOf(0, 256, 1000), seen(3, 40))).toBeNull();
      expect(slideFrom(windowOf(744, 1000, 1000), seen(960, 999))).toBeNull();
    });

    it('asks for no slide while enough rows are left on both sides', () => {
      expect(slideFrom(windowOf(300, 556, 1000), seen(364, 491))).toBeNull();
    });

    it('never asks for the window that it has', () => {
      // Of ten rows cut by their bytes: the side that is short has all there is about the row at the top.
      const shown = windowOf(300, 310, 1000, 301);

      expect(slideFrom(shown, seen(301, 309))).toBeNull();
      expect(slideFrom(shown, seen(302, 309))).toBe(302 * 8);
    });

    it('asks for no row above when the text has only gone down since', () => {
      const shown = windowOf(398, 654, 1000, 400);

      expect(slideFrom(shown, seen(401, 440))).toBeNull();
      expect(slideFrom(shown, seen(399, 438))).toBe(399 * 8);
    });

    it('asks nothing of a file without rows, whose thumb is everything', () => {
      expect(slideFrom(EMPTY, seen(0, 0))).toBeNull();
      expect(thumbOf(EMPTY, seen(0, 0))).toEqual({ from: 0, length: 1 });
      expect(placeIn(EMPTY, null, null).offset).toBe(0);
      expect(startsInside(EMPTY, END)).toBe(true);
    });

    it('a top row that is gone is the row that holds its place now, or the row asked for', () => {
      const shown: RowsWindow = { ...windowOf(0, 10, 10, 9) };

      expect(placeIn(shown, { offset: 27, part: 0, past: 5 }, null)).toEqual({ offset: 24, part: 0, past: 0 });
      expect(placeIn(shown, { offset: 4000, part: 0, past: 5 }, null)).toEqual({ offset: 72, part: 0, past: 0 });
    });
  });

  describe('positive cases', () => {
    it('asks for a slide from the top row near an edge of the window', () => {
      const shown = windowOf(300, 556, 1000, 400);

      expect(slideFrom(shown, seen(340, 377))).toBe(340 * 8);
      expect(slideFrom(shown, seen(480, 517))).toBe(480 * 8);
    });

    it('wishes for fewer rows above the more are seen, and for one where the view was not filled', () => {
      const shown = windowOf(300, 556, 1000, 400);

      expect(beforeOf(null, null)).toBe(96);
      expect(beforeOf(shown, seen(400, 419))).toBe(96);
      expect(beforeOf(shown, seen(340, 499))).toBe(48);
      expect(beforeOf(shown, seen(400, 555))).toBe(1);
      expect(slideFrom(shown, seen(400, 555))).toBe(400 * 8);
    });

    it('wishes for half a window at least where the view went above the rows', () => {
      const shown = windowOf(300, 556, 1000, 400);

      expect(beforeSlide(shown, seen(300, 309, { past: -90 }))).toBe(245);
      expect(beforeSlide(shown, seen(300, 555, { past: -90 }))).toBe(128);
      expect(beforeSlide(shown, seen(340, 499))).toBe(48);
      expect(beforeSlide(windowOf(0, 256, 1000), seen(0, 19, { past: -12 }))).toBe(96);
    });

    it('knows the ends of the file among the rows', () => {
      expect(endsOf(windowOf(0, 10, 10))).toEqual({ isEnd: true, isStart: true });
      expect(endsOf(windowOf(300, 556, 1000))).toEqual({ isEnd: false, isStart: false });
      expect(endsOf(EMPTY)).toEqual({ isEnd: true, isStart: true });
    });

    it('keeps the top row where it was', () => {
      const before = { offset: 330 * 8, part: 0, past: 5 };

      expect(placeIn(windowOf(234, 490, 1000, 330), before, null)).toEqual(before);
    });

    it('a jump puts its row at the top, and the end at the bottom', () => {
      const before = { offset: 0, part: 0, past: 5 };
      const jump = { kind: 'offset', offset: 4000 } as const;

      expect(placeIn(windowOf(404, 660, 1000, 500), before, jump)).toEqual({
        offset: 4000,
        part: 0,
        past: 0,
      });
      const end = placeIn(windowOf(744, 1000, 1000, 999), before, END);
      expect(end.offset).toBe(999 * 8);
      expect(end.past).toBeGreaterThan(1_000_000);
    });

    it('a part of the file inside a long row is that part of the row', () => {
      const shown: RowsWindow = { anchor: 0, rows: [{ end: 16_000, offset: 0 }], size: 16_000 };

      expect(placeIn(shown, null, { kind: 'fraction', of: 2_500 })).toEqual({
        offset: 0,
        part: 0.25,
        past: 0,
      });
    });

    it('knows which places its rows hold', () => {
      const shown = windowOf(300, 556, 1000);

      expect(startsInside(shown, { kind: 'start' })).toBe(false);
      expect(startsInside(shown, END)).toBe(false);
      expect(startsInside(shown, { kind: 'fraction', of: 4_000 })).toBe(true);
      expect(startsInside(shown, { kind: 'fraction', of: 6_000 })).toBe(false);
      expect(startsInside(windowOf(0, 10, 10), { kind: 'start' })).toBe(true);
    });

    it('the thumb is at the start, at the end and between', () => {
      expect(thumbOf(windowOf(0, 256, 1000), seen(0, 99))).toEqual({ from: 0, length: 0.1 });
      expect(thumbOf(windowOf(300, 556, 1000), seen(400, 499, { bottomPart: 0.5, topPart: 0.5 }))).toEqual({
        from: 0.4005,
        length: 0.09899999999999998,
      });
      const end = thumbOf(windowOf(744, 1000, 1000), seen(900, 999));
      expect(end.from + end.length).toBe(1);
    });
  });
});
