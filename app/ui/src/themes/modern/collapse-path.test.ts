import { describe, expect, it } from 'vitest';

import { collapsePath } from './collapse-path';

const segment = (index: number): { index: number; kind: 'segment' } => ({ index, kind: 'segment' });

describe('collapsePath', () => {
  describe('negative cases', () => {
    it('no segment gives no parts', () => {
      expect(collapsePath([], 100, 20)).toEqual([]);
    });

    it('no room still keeps the first, the mark and the last', () => {
      expect(collapsePath([50, 60, 70], 10, 20)).toEqual([segment(0), { kind: 'more' }, segment(2)]);
    });

    it('a path of 30 folders keeps the first and the last', () => {
      const parts = collapsePath(
        Array.from({ length: 30 }, () => 40),
        300,
        20,
      );

      expect(parts).toEqual([segment(0), { kind: 'more' }, ...[24, 25, 26, 27, 28, 29].map(segment)]);
    });

    it('a path of two segments never collapses', () => {
      expect(collapsePath([50, 60], 10, 20)).toEqual([segment(0), segment(1)]);
    });
  });

  describe('positive cases', () => {
    it('everything fits: nothing collapses', () => {
      expect(collapsePath([50, 60, 70], 180, 20)).toEqual([segment(0), segment(1), segment(2)]);
    });

    it('keeps as many last folders as fit', () => {
      expect(collapsePath([40, 100, 100, 50, 50], 170, 20)).toEqual([
        segment(0),
        { kind: 'more' },
        segment(3),
        segment(4),
      ]);
    });
  });
});
