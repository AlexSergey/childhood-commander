import { describe, expect, it } from 'vitest';

import { nextFocus } from './focus-trap';

describe('nextFocus', () => {
  describe('negative cases', () => {
    it('no control gives zero', () => {
      expect(nextFocus(0, 0, false)).toBe(0);
      expect(nextFocus(0, -1, true)).toBe(0);
    });

    it('a current outside gives zero', () => {
      expect(nextFocus(3, -1, false)).toBe(0);
      expect(nextFocus(3, 3, true)).toBe(0);
    });
  });

  describe('positive cases', () => {
    it('Tab moves on and wraps', () => {
      expect(nextFocus(3, 0, false)).toBe(1);
      expect(nextFocus(3, 1, false)).toBe(2);
      expect(nextFocus(3, 2, false)).toBe(0);
    });

    it('Shift+Tab moves back and wraps', () => {
      expect(nextFocus(3, 2, true)).toBe(1);
      expect(nextFocus(3, 1, true)).toBe(0);
      expect(nextFocus(3, 0, true)).toBe(2);
    });
  });
});
