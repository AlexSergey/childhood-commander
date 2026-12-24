import { describe, expect, it } from 'vitest';

import { byteColumns, bytesText, endAt } from './hex-columns';

describe('the columns of the bytes', () => {
  describe('negative cases', () => {
    it('outside the pane it is the first and the last end', () => {
      expect(endAt(-20)).toBe(0);
      expect(endAt(900)).toBe(16);
    });

    it('no bytes are no text', () => {
      expect(bytesText([])).toBe('');
    });
  });

  describe('positive cases', () => {
    it('writes pairs in two groups of eight', () => {
      const bytes = Array.from({ length: 16 }, (_, index) => index * 17);

      expect(bytesText(bytes)).toBe('00 11 22 33 44 55 66 77  88 99 AA BB CC DD EE FF');
      expect(bytesText([10, 0])).toBe('0A 00');
    });

    it('a run covers its bytes and what is between them, and nothing beside', () => {
      const text = bytesText(Array.from({ length: 16 }, (_, index) => index));

      for (const [from, to, drawn] of [
        [0, 1, '00'],
        [6, 9, '06 07  08'],
        [15, 16, '0F'],
      ] as const) {
        const { from: first, to: last } = byteColumns({ from, to });

        expect(text.slice(first, last)).toBe(drawn);
      }
    });

    it('the nearest end is before the first half of a byte and after the other', () => {
      for (let byte = 0; byte < 16; byte += 1) {
        const { from } = byteColumns({ from: byte, to: byte + 1 });

        expect(endAt(from + 0.5)).toBe(byte);
        expect(endAt(from + 1.5)).toBe(byte + 1);
      }
    });
  });
});
