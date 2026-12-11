import { describe, expect, it } from 'vitest';

import { formatCount, formatDate, formatDateTime, formatDuration, formatShare, formatSize } from './format';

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

describe('formatDuration', () => {
  describe('negative cases', () => {
    it('zero seconds reads as 0 seconds', () => {
      expect(formatDuration(0, 'en')).toBe('0 seconds');
    });

    it('a fraction rounds up', () => {
      expect(formatDuration(0.2, 'en')).toBe('1 second');
      expect(formatDuration(59.5, 'en')).toBe('1 minute');
    });
  });

  describe('positive cases', () => {
    it('45 seconds', () => {
      expect(formatDuration(45, 'en')).toBe('45 seconds');
    });

    it('150 seconds read as 3 minutes', () => {
      expect(formatDuration(150, 'en')).toBe('3 minutes');
    });

    it('7500 seconds read as 2 hours, 5 minutes', () => {
      expect(formatDuration(7500, 'en')).toBe('2 hours, 5 minutes');
    });

    it('whole hours read without minutes', () => {
      expect(formatDuration(7200, 'en')).toBe('2 hours');
    });
  });
});

describe('formatShare', () => {
  describe('negative cases', () => {
    it('a share of nothing is 0%', () => {
      expect(formatShare(0, 'en')).toBe('0%');
    });
  });

  describe('positive cases', () => {
    it('a share is a percentage with at most one decimal', () => {
      expect(formatShare(600, 'en')).toBe('60%');
      expect(formatShare(4, 'en')).toBe('0.4%');
      expect(formatShare(1000, 'en')).toBe('100%');
    });
  });
});
