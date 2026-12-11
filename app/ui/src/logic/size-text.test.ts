import { describe, expect, it } from 'vitest';

import type { I18n } from '../i18n/i18n-context';

import { translate } from '../i18n/translate';
import en from '../locales/en.json' with { type: 'json' };
import { sizeText } from './size-text';

const i18n: Pick<I18n, 'locale' | 't'> = {
  locale: 'en',
  t: (key, args) => translate(en, 'en', key, args),
};

describe('sizeText', () => {
  describe('negative cases', () => {
    it('an unknown size is empty', () => {
      expect(sizeText({ kind: 'unknown' }, i18n)).toBe('');
    });

    it('a partial count says at least', () => {
      expect(sizeText({ bytes: 1500, kind: 'counted', partial: true }, i18n)).toBe('≥ 1.5 kB');
    });
  });

  describe('positive cases', () => {
    it("a file's bytes are formatted", () => {
      expect(sizeText({ bytes: 120, kind: 'bytes' }, i18n)).toBe('120 bytes');
    });

    it('a whole count is formatted as bytes', () => {
      expect(sizeText({ bytes: 4096, kind: 'counted', partial: false }, i18n)).toBe('4.1 kB');
    });

    it('a folder being sized says Counting…', () => {
      expect(sizeText({ kind: 'counting' }, i18n)).toBe('Counting…');
    });
  });
});
