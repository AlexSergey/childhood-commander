import { describe, expect, it } from 'vitest';

import type { TextRow } from '../ipc/bindings.generated';

import { textBody } from '../test/fixtures';
import { isSame } from './text-body';

const row: TextRow = { end: 2, line: 1, marks: [], offset: 0, start: null, text: 'a' };

describe('isSame', () => {
  describe('negative cases', () => {
    it('rows that now say where in the whole text they are are drawn anew', () => {
      const plain = textBody({ rows: [row] });

      expect(isSame(plain, textBody({ rows: [{ ...row, start: 0 }], whole: true }))).toBe(false);
      expect(isSame(plain, textBody({ rows: [row], whole: true }))).toBe(false);
      expect(isSame(plain, textBody({ language: 'Rust', rows: [row] }))).toBe(false);
    });
  });

  describe('positive cases', () => {
    it('the same rows told again are not', () => {
      expect(isSame(textBody({ rows: [row] }), textBody({ answers: 3, rows: [{ ...row }] }))).toBe(true);
    });
  });
});
