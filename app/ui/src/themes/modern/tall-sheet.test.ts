import { describe, expect, it } from 'vitest';

import { ROW_HEIGHT } from './list-metrics';
import { heightOf, SHEET_LIMIT, sheetOf } from './tall-sheet';

const VIEW = 600;
const MANY = 2_000_000;

describe('sheetOf', () => {
  describe('negative cases', () => {
    it('no sheet is higher than a browser can draw', () => {
      expect(heightOf(MANY)).toBe(SHEET_LIMIT);
    });

    it('a view higher than its rows is not scrolled', () => {
      const { placeOf, scrollOf } = sheetOf(3, VIEW);

      expect([placeOf(0), scrollOf(0)]).toEqual([0, 0]);
    });

    it('a place beyond the ends is one of them', () => {
      const { placeOf } = sheetOf(MANY, VIEW);

      expect([placeOf(-50), placeOf(SHEET_LIMIT)]).toEqual([0, MANY * ROW_HEIGHT - VIEW]);
    });
  });

  describe('positive cases', () => {
    it('the rows of an ordinary sheet are where the scroll is', () => {
      const { placeOf, scrollOf } = sheetOf(1_000_000, VIEW);

      expect(heightOf(1_000_000)).toBe(1_000_000 * ROW_HEIGHT);
      expect([placeOf(12_345), scrollOf(12_345)]).toEqual([12_345, 12_345]);
    });

    it('a sheet with too many rows goes from the first to the last', () => {
      const { placeOf, scrollOf } = sheetOf(MANY, VIEW);

      expect([placeOf(0), placeOf(SHEET_LIMIT - VIEW)]).toEqual([0, MANY * ROW_HEIGHT - VIEW]);
      expect(scrollOf(MANY * ROW_HEIGHT - VIEW)).toBe(SHEET_LIMIT - VIEW);
      expect(placeOf(scrollOf(30_000_000))).toBeCloseTo(30_000_000, 3);
    });
  });
});
