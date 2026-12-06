import { describe, expect, it } from 'vitest';

import { scrollToShow, visibleRange, type VisibleRangeInput } from './virtual-range';

const base: VisibleRangeInput = {
  overscan: 8,
  rowHeight: 24,
  scrollTop: 0,
  total: 1000,
  viewportHeight: 480,
};

describe('visibleRange', () => {
  describe('negative cases', () => {
    it('zero total gives no rows', () => {
      expect(visibleRange({ ...base, total: 0 })).toEqual({ count: 0, first: 0 });
    });

    it('a zero-height viewport gives no rows', () => {
      expect(visibleRange({ ...base, viewportHeight: 0 })).toEqual({ count: 0, first: 0 });
    });

    it('a zero row height gives no rows', () => {
      expect(visibleRange({ ...base, rowHeight: 0 })).toEqual({ count: 0, first: 0 });
    });

    it('a negative scroll top counts as the top', () => {
      expect(visibleRange({ ...base, scrollTop: -40 })).toEqual(visibleRange(base));
    });

    it('a scroll past the end shows the last rows', () => {
      expect(visibleRange({ ...base, scrollTop: 1_000_000, total: 100 })).toEqual({
        count: 28,
        first: 72,
      });
    });

    it('the overscan never reaches before the first row', () => {
      expect(visibleRange({ ...base, scrollTop: 0 }).first).toBe(0);
    });

    it('the overscan never reaches past the last row', () => {
      const range = visibleRange({ ...base, scrollTop: 1_000_000 });
      expect(range.first + range.count).toBe(base.total);
    });

    it('a row in view needs no scroll', () => {
      expect(scrollToShow({ index: 5, rowHeight: 24, scrollTop: 0, viewportHeight: 480 })).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('shows the rows of the viewport and the overscan', () => {
      expect(visibleRange({ ...base, scrollTop: 240 })).toEqual({ count: 36, first: 2 });
    });

    it('a row cut by the bottom edge is drawn', () => {
      expect(visibleRange({ ...base, overscan: 0, scrollTop: 12 }).count).toBe(21);
    });

    it('fewer rows than the viewport are all drawn', () => {
      expect(visibleRange({ ...base, total: 5 })).toEqual({ count: 5, first: 0 });
    });

    it('scrolls up to a row above the view', () => {
      expect(scrollToShow({ index: 3, rowHeight: 24, scrollTop: 240, viewportHeight: 480 })).toBe(72);
    });

    it('scrolls down to a row below the view', () => {
      expect(scrollToShow({ index: 40, rowHeight: 24, scrollTop: 0, viewportHeight: 480 })).toBe(504);
    });

    it('100 000 rows cost no more than the viewport and the overscan', () => {
      const total = 100_000;
      for (const scrollTop of [0, 12, 1_234_567, 1_000_000_000]) {
        expect(visibleRange({ ...base, scrollTop, total }).count).toBeLessThanOrEqual(37);
      }
    });
  });
});
