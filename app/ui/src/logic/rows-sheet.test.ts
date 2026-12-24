import { describe, expect, it, vi } from 'vitest';

import { createRowsSheet, MIDDLE, type RowsArea, type RowsSheet, type SheetDrawing } from './rows-sheet';

const LINE = 20;
const EDGE = 12;
const VIEW = 100;

const MID = { isEnd: false, isStart: false };
const START = { isEnd: false, isStart: true };
const END = { isEnd: true, isStart: false };

type Made = {
  readonly drawn: () => SheetDrawing;
  readonly scrollTo: ReturnType<typeof vi.fn<(y: number) => void>>;
  readonly sheet: RowsSheet;
  /** The rows `first` to `last`, that one excluded, are held, `height` high each. */
  readonly show: (first: number, last: number, height?: number) => void;
  readonly state: { scrollTop: number };
};

const made = (): Made => {
  const state = { scrollTop: 0 };
  let [first, last, height] = [0, 0, LINE];
  const draw = vi.fn<(drawing: SheetDrawing) => void>();
  const scrollTo = vi.fn((y: number) => {
    state.scrollTop = y;
  });
  const area: RowsArea = {
    draw,
    laid: () => ({
      height: (last - first) * height + 2 * EDGE,
      rows: Array.from({ length: last - first }, (_, index) => ({
        height,
        offset: first + index,
        top: EDGE + index * height,
      })),
    }),
    line: () => LINE,
    mark: () => null,
    scrollAcross: vi.fn(),
    scrollTo,
    scrollTop: () => state.scrollTop,
    view: () => VIEW,
  };

  return {
    drawn: () => draw.mock.lastCall?.[0] ?? { above: Number.NaN, height: Number.NaN, stops: false },
    scrollTo,
    sheet: createRowsSheet(area),
    show: (from, to, high = LINE): void => {
      [first, last, height] = [from, to, high];
    },
    state,
  };
};

const at = (offset: number, part = 0): { offset: number; part: number; past: number } => ({ offset, part, past: 0 });

describe('rows on a sheet', () => {
  describe('negative cases', () => {
    it('has nothing to measure without rows', () => {
      const { sheet } = made();

      sheet.put(at(0), START);

      expect(sheet.measure()).toBeNull();
    });

    it('scrolls nothing as rows come and go about the one that stays', () => {
      const { scrollTo, sheet, show, state } = made();
      show(100, 200);
      sheet.put(at(150), MID);
      scrollTo.mockClear();
      state.scrollTop += 7;
      const seen = sheet.measure();

      for (const [first, last] of [
        [140, 240],
        [120, 160],
        [60, 151],
      ] as const) {
        show(first, last);
        sheet.keep(at(150, 0.35), MID);
        expect(sheet.measure()).toMatchObject({ past: 7, top: seen?.top });
      }

      expect(scrollTo).not.toHaveBeenCalled();
    });

    it('nothing lies above the first row of the file, and it goes on from there at once', () => {
      const { drawn, sheet, show, state } = made();
      show(10, 110);
      sheet.put(at(20), MID);
      show(0, 100);
      sheet.keep(at(20), START);
      expect(drawn().stops).toBe(true);

      state.scrollTop -= 1_000;
      expect(sheet.measure()).toMatchObject({ past: -EDGE, top: 0 });
      state.scrollTop += 52;

      expect(sheet.measure()).toMatchObject({ past: 0, top: 2 });
    });

    it('nothing lies under the last row of the file', () => {
      const { drawn, sheet, show } = made();
      show(0, 100);
      sheet.put(at(50), END);

      expect(drawn().height - drawn().above).toBe(100 * LINE + 2 * EDGE);
    });

    it('rows that lie where they should are not brought back', () => {
      const { scrollTo, sheet, show } = made();
      show(0, 100);
      sheet.put(at(50), START);
      show(40, 140);
      sheet.keep(at(50), MID);
      scrollTo.mockClear();

      sheet.settle();

      expect(scrollTo).not.toHaveBeenCalled();
    });

    it('rows laid out anew at the start of the file are not brought back once it was left', () => {
      const { scrollTo, sheet, show } = made();
      show(0, 100);
      sheet.put(at(0), START);
      // As the size of the view is first told of: no row is above those held.
      sheet.layAnew();
      sheet.keep(at(0), START);
      show(40, 140);
      sheet.keep(at(50), MID);
      scrollTo.mockClear();

      sheet.settle();

      expect(scrollTo).not.toHaveBeenCalled();
    });

    it('the same rows drawn once more are not brought back: a wish may be answered by the window that is held', () => {
      const { scrollTo, sheet, show } = made();
      show(0, 100);
      sheet.put(at(50), START);
      show(40, 140);
      sheet.keep(at(50), MID);
      sheet.keep(at(50), MID);
      scrollTo.mockClear();

      sheet.settle();

      expect(scrollTo).not.toHaveBeenCalled();
    });

    it('a file shorter than the view is as high as it, with nothing to scroll', () => {
      const { drawn, sheet, show } = made();
      show(0, 2);
      sheet.put(at(0), { isEnd: true, isStart: true });

      expect(drawn()).toEqual({ above: 0, height: VIEW, stops: true });
    });
  });

  describe('positive cases', () => {
    it('measures the first and the last row seen', () => {
      const { sheet, show, state } = made();
      show(100, 200);
      sheet.put(at(150), MID);
      state.scrollTop += 5;

      expect(sheet.measure()).toEqual({ bottom: 155, bottomPart: 0.25, past: 5, top: 150, topPart: 0.25 });
    });

    it('puts a row at the top, the start at its edge and the end at the bottom', () => {
      const { drawn, sheet, show, state } = made();
      show(0, 100);
      sheet.put({ offset: 0, part: 0, past: -1e9 }, START);
      expect(state.scrollTop).toBe(0);
      sheet.put({ offset: 50, part: 0.5, past: 3 }, START);
      expect(state.scrollTop).toBe(EDGE + 1_013);

      sheet.put({ offset: 99, part: 0, past: 1e9 }, END);

      expect(state.scrollTop).toBe(MIDDLE + 100 * LINE + 2 * EDGE - VIEW);
      expect(drawn().height).toBe(state.scrollTop + VIEW);
    });

    it('the last row held comes to the very top where the rows do not fill the view', () => {
      const { sheet, show } = made();
      show(97, 100);

      sheet.put(at(99), END);
      expect(sheet.measure()).toMatchObject({ past: 0, top: 99 });
      // The end is under all rows but the first.
      sheet.put({ offset: 99, part: 0, past: 1e9 }, END);

      expect(sheet.measure()).toMatchObject({ bottom: 99, past: 0, top: 98 });
    });

    it('the row at the top stays there when the rows come to be higher', () => {
      const { sheet, show, state } = made();
      show(100, 200);
      sheet.put(at(150), MID);
      state.scrollTop += 10;
      const { scrollTop } = state;

      show(100, 200, 3 * LINE);
      sheet.keep(at(150, 0.5), MID);

      expect(sheet.measure()).toMatchObject({ past: 30, top: 150 });
      expect(state.scrollTop).toBe(scrollTop);
    });

    it('goes by a line, and by a page less a line of what is seen', () => {
      const { sheet, show, state } = made();
      show(100, 200);
      sheet.put(at(150), MID);
      const from = state.scrollTop;
      const went = (['line-down', 'page-down', 'page-up', 'line-up'] as const).map((step) => {
        sheet.scroll(step);

        return state.scrollTop - from;
      });

      expect(went).toEqual([20, 100, 20, 0]);
      show(150, 153);
      sheet.put(at(150), MID);
      sheet.scroll('page-down');
      expect(sheet.measure()).toMatchObject({ past: 0, top: 152 });
    });

    it('at rest the first row of the file comes to the top of the sheet, and nothing is seen of it', () => {
      const { drawn, sheet, show, state } = made();
      show(10, 110);
      sheet.put(at(20), MID);
      show(0, 100);
      sheet.keep(at(20), START);
      const seen = sheet.measure();

      sheet.settle();

      expect(drawn().above).toBe(0);
      expect(state.scrollTop).toBe(EDGE + 20 * LINE);
      expect(sheet.measure()).toEqual(seen);
    });

    it('where the sheet has no room left above, the rows and the view go down it together', () => {
      const { drawn, sheet, show, state } = made();
      show(0, 100);
      sheet.put(at(50), START);
      show(50, 150, 2 * LINE);
      sheet.keep(at(50), MID);
      // Higher than they were as they went by.
      show(0, 100, 2 * LINE);
      sheet.keep(at(50), START);

      expect(drawn().above).toBe(0);
      expect(state.scrollTop).toBe(EDGE + 50 * 2 * LINE);
      expect(sheet.measure()).toMatchObject({ past: 0, top: 50 });
    });

    it('at rest rows near the top of the sheet are brought back to its middle', () => {
      const { drawn, sheet, show } = made();
      show(50_000, 50_100);
      sheet.put(at(50_000), MID);
      show(4_000, 50_100);
      sheet.keep(at(50_000), MID);
      expect(drawn().above).toBe(MIDDLE - 46_000 * LINE);
      const seen = sheet.measure();

      sheet.settle();

      expect(drawn().above).toBe(MIDDLE);
      expect(sheet.measure()).toEqual(seen);
    });

    it('at rest they are brought back when only rows above them may have wrapped anew', () => {
      const { drawn, scrollTo, sheet, show } = made();
      show(0, 1_100);
      sheet.put(at(1_050), START);
      show(1_000, 1_100);
      sheet.keep(at(1_050), MID);
      scrollTo.mockClear();
      // Those held are as high as they were.
      sheet.layAnew();
      sheet.keep(at(1_050), MID);
      expect(scrollTo).not.toHaveBeenCalled();
      const seen = sheet.measure();

      sheet.settle();

      expect(drawn().above).toBe(MIDDLE);
      expect(sheet.measure()).toEqual(seen);
    });
  });
});
