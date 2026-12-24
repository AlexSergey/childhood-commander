import { describe, expect, it } from 'vitest';

import type { HexPane, HexPoint } from './hex-selection';

import { bytesSelected, hexPressed, hexTaken, isSameHex } from './hex-selection';

/** The pointer over the byte `byte` of a pane, in its first half: the end before it is the nearest. */
const over = (byte: number, pane: HexPane = 'bytes', ends = { bytes: byte, text: byte }): HexPoint => ({
  byte,
  ends,
  pane,
});
const row = { bytes: Array.from({ length: 16 }, () => 0), offset: 32 };

describe('the selection of bytes', () => {
  describe('negative cases', () => {
    it('one press selects no byte', () => {
      expect(bytesSelected(row, hexPressed(over(34), 1))).toBeNull();
    });

    it('a row before, after and right beside what is selected has nothing of it', () => {
      for (const [from, to] of [
        [0, 32],
        [48, 60],
        [60, 48],
        [100, 200],
      ] as const) {
        expect(bytesSelected(row, { from, pane: 'bytes', to })).toBeNull();
      }
      expect(bytesSelected(row, null)).toBeNull();
    });

    it('a row without all its bytes is selected to its last one', () => {
      const last = { bytes: [1, 2, 3], offset: 32 };

      expect(bytesSelected(last, { from: 33, pane: 'text', to: 900 })).toEqual({ from: 1, to: 3 });
      expect(bytesSelected(last, { all: true })).toEqual({ from: 0, to: 3 });
      expect(bytesSelected({ bytes: [], offset: 0 }, { all: true })).toBeNull();
    });

    it('a drag stays in the pane it began in', () => {
      const begun = hexPressed(over(3, 'text'), 1);

      expect(hexTaken(begun, over(9, 'bytes', { bytes: 9, text: 16 }))).toEqual({ from: 3, pane: 'text', to: 16 });
    });
  });

  describe('positive cases', () => {
    it('a second press selects the byte and a third one its row', () => {
      // The nearest end is after the byte: it is selected all the same.
      const point = over(37, 'text', { bytes: 38, text: 38 });

      expect(hexPressed(point, 2)).toEqual({ from: 37, pane: 'text', to: 38 });
      expect(hexPressed(point, 3)).toEqual({ from: 32, pane: 'text', to: 48 });
    });

    it('a drag either way selects the bytes between its ends, over rows', () => {
      const down = hexTaken(hexPressed(over(20), 1), over(40));
      const up = hexTaken(hexPressed(over(40), 1), over(20));

      expect(down).toEqual({ from: 20, pane: 'bytes', to: 40 });
      expect(bytesSelected(row, down)).toEqual({ from: 0, to: 8 });
      expect(bytesSelected(row, up)).toEqual({ from: 0, to: 8 });
      expect(bytesSelected({ ...row, offset: 16 }, up)).toEqual({ from: 4, to: 16 });
    });

    it('⇧ takes the end, from the start of the file after all', () => {
      expect(hexTaken({ all: true }, over(7, 'text'))).toEqual({ from: 0, pane: 'text', to: 7 });
      expect(hexTaken(null, over(7))).toEqual({ from: 7, pane: 'bytes', to: 7 });
    });

    it('counts above 4 GiB as below', () => {
      const offset = 2 ** 52;

      expect(hexPressed(over(offset + 5), 3)).toEqual({ from: offset, pane: 'bytes', to: offset + 16 });
      expect(bytesSelected({ ...row, offset }, { from: offset + 1, pane: 'bytes', to: offset + 2 })).toEqual({
        from: 1,
        to: 2,
      });
    });

    it('tells whether two are the same', () => {
      const one = { from: 1, pane: 'bytes', to: 2 } as const;

      expect(isSameHex(one, { ...one })).toBe(true);
      expect(isSameHex(one, { ...one, to: 3 })).toBe(false);
    });
  });
});
