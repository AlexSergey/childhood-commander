import { describe, expect, it } from 'vitest';

import { shownText } from './shown-text';

describe('shownText', () => {
  describe('negative cases', () => {
    it('draws control characters by their signs', () => {
      expect(shownText('\0a\u001B[31m\u007F\r')).toBe('␀a␛[31m␡␍');
      expect(shownText('a\u0085b\u009Bc')).toBe('a\uFFFDb\uFFFDc');
    });

    it('draws what would start a new line inside a row', () => {
      expect(shownText('a\u000Bb\fc\u2028d\u2029e')).toBe('a␋b␌c\uFFFDd\uFFFDe');
    });

    it('draws what turns the direction of the text', () => {
      expect(shownText('a\u202Etxt.exe\u202C\u2066\u2069')).toBe('a\uFFFDtxt.exe\uFFFD\uFFFD\uFFFD');
    });

    it('keeps the number of characters', () => {
      const text = '\0\u202E\u2028😀\t';

      expect(shownText(text)).toHaveLength(text.length);
    });
  });

  describe('positive cases', () => {
    it('leaves a text, its tabs and the marks of written languages', () => {
      const text = 'a\tb 😀 שלום\u200F <b>&amp;</b>';

      expect(shownText(text)).toBe(text);
    });
  });
});
