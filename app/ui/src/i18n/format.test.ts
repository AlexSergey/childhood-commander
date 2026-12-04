import { describe, expect, it } from 'vitest';

import { formatCount, formatDate, formatSize } from './format';

describe('format', () => {
  describe('negative cases', () => {
    it('shows zero bytes without a fraction', () => {
      expect(formatSize(0, 'en')).toBe('0 byte');
    });

    it('stays in the largest unit for huge sizes', () => {
      expect(formatSize(5e18, 'en')).toBe('5,000 PB');
    });
  });

  describe('positive cases', () => {
    it('formats sizes in decimal units', () => {
      expect(formatSize(59_870_000_000, 'en')).toBe('59.87 GB');
      expect(formatSize(1500, 'en')).toBe('1.5 kB');
    });

    it('formats counts in the locale', () => {
      expect(formatCount(1_234_567, 'en')).toBe('1,234,567');
    });

    it('formats dates in UTC in tests', () => {
      expect(formatDate(86_400, 'en')).toBe('Jan 2, 1970');
    });
  });
});
