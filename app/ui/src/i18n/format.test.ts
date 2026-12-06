import { describe, expect, it } from 'vitest';

import { formatCount, formatDate, formatDateTime, formatSize } from './format';

describe('format', () => {
  describe('negative cases', () => {
    it('shows zero bytes without a fraction', () => {
      expect(formatSize(0, 'en')).toBe('0 bytes');
    });

    it('does not write one byte as a plural', () => {
      expect(formatSize(1, 'en')).toBe('1 byte');
    });

    it('stays in the largest unit for huge sizes', () => {
      expect(formatSize(5e18, 'en')).toBe('5,000 PB');
    });
  });

  describe('positive cases', () => {
    it('writes sizes under a kilobyte in plural bytes', () => {
      expect(formatSize(120, 'en')).toBe('120 bytes');
      expect(formatSize(999, 'en')).toBe('999 bytes');
    });

    it('keeps each locale its own formatter', () => {
      expect(formatSize(1500, 'en')).toBe('1.5 kB');
      expect(formatSize(1500, 'de')).toBe('1,5 kB');
      expect(formatSize(1500, 'en')).toBe('1.5 kB');
      expect(formatDate(86_400, 'de')).toBe('02.01.1970');
      expect(formatDate(86_400, 'en')).toBe('Jan 2, 1970');
    });

    it('formats sizes in decimal units', () => {
      expect(formatSize(59_870_000_000, 'en')).toBe('59.87 GB');
      expect(formatSize(1500, 'en')).toBe('1.5 kB');
    });

    it('formats counts in the locale', () => {
      expect(formatCount(1_234_567, 'en')).toBe('1,234,567');
    });

    it('formats a date and time in the locale', () => {
      const text = formatDateTime(86_400 + 13 * 3600 + 300, 'en');

      expect(text).toContain('1/2/70');
      expect(text).toContain('1:05');
    });

    it('formats dates in UTC in tests', () => {
      expect(formatDate(86_400, 'en')).toBe('Jan 2, 1970');
    });
  });
});
