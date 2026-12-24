import { describe, expect, it } from 'vitest';

import type { HexRow } from '../ipc/bindings.generated';

import { hexBody } from '../test/fixtures';
import { drawnHexRow, foundRow, hexWindow } from './hex-window';

const rowOf = (over: Partial<HexRow> = {}): HexRow => ({
  bytes: Array.from({ length: 16 }, () => 65),
  marks: [],
  offset: 16,
  text: 'A'.repeat(16),
  ...over,
});
const foundAt = (from: number, to: number): Parameters<typeof foundRow>[0] => ({
  column: 0,
  kind: 'found',
  offset: from,
  to: { column: 0, offset: to },
});

describe('the window of bytes', () => {
  describe('negative cases', () => {
    it('an empty file has no rows', () => {
      expect(hexWindow(hexBody()).rows).toEqual([]);
    });

    it('without a match found no mark is the current place', () => {
      expect(drawnHexRow(rowOf({ marks: [[1, 3]] }), null).marks).toEqual([{ current: false, from: 1, to: 3 }]);
    });

    it('a match right before a row and right after it marks nothing in it as current', () => {
      const row = rowOf({ marks: [[0, 16]] });

      for (const found of [foundAt(12, 16), foundAt(32, 34)]) {
        expect(drawnHexRow(row, found).marks).toEqual([{ current: false, from: 0, to: 16 }]);
      }
    });
  });

  describe('positive cases', () => {
    it('each row ends after its last byte', () => {
      const body = hexBody({ rows: [rowOf({ offset: 0 }), rowOf({ bytes: [1, 2], text: '..' })], size: 18 });

      expect(hexWindow(body).rows.map(({ end, offset }) => [offset, end])).toEqual([
        [0, 16],
        [16, 18],
      ]);
    });

    it('the match found is the current place inside a longer mark, in both rows it is in', () => {
      const found = foundAt(30, 33);

      expect(drawnHexRow(rowOf({ marks: [[12, 16]] }), found).marks).toEqual([
        { current: false, from: 12, to: 14 },
        { current: true, from: 14, to: 16 },
      ]);
      expect(drawnHexRow(rowOf({ marks: [[0, 4]], offset: 32 }), found).marks).toEqual([
        { current: true, from: 0, to: 1 },
        { current: false, from: 1, to: 4 },
      ]);
    });

    it('a place found is in the row that holds its first byte, above 4 GiB too', () => {
      expect(foundRow(foundAt(35, 36))).toBe(32);
      expect(foundRow(foundAt(2 ** 52 + 17, 2 ** 52 + 18))).toBe(2 ** 52 + 16);
    });
  });
});
