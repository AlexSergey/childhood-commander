import { describe, expect, it } from 'vitest';

import { ordered, selectedIn, wordAt } from './text-selection';

const point = (offset: number, column: number): { readonly column: number; readonly offset: number } => ({
  column,
  offset,
});
const row = { offset: 10, text: 'second' };

describe('text-selection', () => {
  describe('negative cases', () => {
    it('selects nothing without a selection, in an empty one and in the rows beside it', () => {
      expect(selectedIn(row, null)).toBeNull();
      expect(selectedIn(row, { from: point(10, 3), to: point(10, 3) })).toBeNull();
      expect(selectedIn(row, { from: point(0, 0), to: point(10, 0) })).toBeNull();
      expect(selectedIn(row, { from: point(0, 0), to: point(4, 2) })).toBeNull();
      expect(selectedIn(row, { from: point(20, 0), to: point(30, 2) })).toBeNull();
      // Both past the text of the row.
      expect(selectedIn(row, { from: point(10, 7), to: point(10, 9) })).toBeNull();
    });

    it('a column past the text is its end', () => {
      expect(selectedIn(row, { from: point(10, 4), to: point(10, 99) })).toEqual({ from: 4, lineEnd: false, to: 6 });
    });

    it('no word is in an empty row', () => {
      expect(wordAt('', 0)).toEqual([0, 0]);
      expect(wordAt('', 4)).toEqual([0, 0]);
    });

    it('a word past the text is the last one', () => {
      expect(wordAt('one two', 99)).toEqual([4, 7]);
    });
  });

  describe('positive cases', () => {
    it('orders two places by the row, then by the column', () => {
      expect(ordered(point(10, 9), point(20, 1))).toEqual([point(10, 9), point(20, 1)]);
      expect(ordered(point(20, 1), point(10, 9))).toEqual([point(10, 9), point(20, 1)]);
      expect(ordered(point(10, 9), point(10, 1))).toEqual([point(10, 1), point(10, 9)]);
    });

    it('selects a part of a row in either order', () => {
      expect(selectedIn(row, { from: point(10, 1), to: point(10, 4) })).toEqual({ from: 1, lineEnd: false, to: 4 });
      expect(selectedIn(row, { from: point(10, 4), to: point(10, 1) })).toEqual({ from: 1, lineEnd: false, to: 4 });
    });

    it('selects the end of a row whose next one is reached, also of an empty one', () => {
      expect(selectedIn(row, { from: point(10, 2), to: point(20, 0) })).toEqual({ from: 2, lineEnd: true, to: 6 });
      expect(selectedIn(row, { from: point(10, 6), to: point(20, 3) })).toEqual({ from: 6, lineEnd: true, to: 6 });
      expect(selectedIn({ offset: 10, text: '' }, { from: point(0, 0), to: point(20, 0) })).toEqual({
        from: 0,
        lineEnd: true,
        to: 0,
      });
    });

    it('selects a row between the two whole, and every row of all', () => {
      const whole = { from: 0, lineEnd: true, to: 6 };

      expect(selectedIn(row, { from: point(30, 1), to: point(0, 2) })).toEqual(whole);
      expect(selectedIn(row, { all: true })).toEqual(whole);
    });

    it.each([
      ['one two', 1, 'one'],
      ['one two', 4, 'two'],
      // A press on the right half of the last letter is after it.
      ['one two', 3, 'one'],
      ['one  two', 4, '  '],
      ['a_b-c', 1, 'a_b'],
      ['Це слово', 5, 'слово'],
      ['e\u0301tude x', 3, 'e\u0301tude'],
      ['a 😀b', 3, '😀'],
      ['(x)', 0, '('],
    ])('in %j the word about %i is %j', (text, column, word) => {
      const [from, to] = wordAt(text, column);

      expect(text.slice(from, to)).toBe(word);
    });
  });
});
