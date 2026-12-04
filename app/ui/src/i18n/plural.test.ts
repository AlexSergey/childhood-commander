import { describe, expect, it } from 'vitest';

import { EN, RU } from './fixtures';
import { pluralKey } from './plural';

describe('pluralKey', () => {
  describe('negative cases', () => {
    it('returns the key itself when no form exists', () => {
      expect(pluralKey(EN, 'core.no.such', 1, 'en')).toBe('core.no.such');
    });

    it('falls back to .other when the locale category is missing', () => {
      expect(pluralKey(EN, 'core.only', 1, 'en')).toBe('core.only.other');
    });
  });

  describe('positive cases', () => {
    it('picks .one and .other in English', () => {
      expect(pluralKey(EN, 'core.files.count', 1, 'en')).toBe('core.files.count.one');
      expect(pluralKey(EN, 'core.files.count', 2, 'en')).toBe('core.files.count.other');
    });

    it('picks .few in Russian', () => {
      expect(pluralKey(RU, 'core.files.count', 2, 'ru')).toBe('core.files.count.few');
    });
  });
});
