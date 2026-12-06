import { describe, expect, it } from 'vitest';

import { splitName } from './split-name';

describe('splitName', () => {
  describe('negative cases', () => {
    it('a name without an extension is all stem', () => {
      expect(splitName('Makefile', '')).toEqual({ stem: 'Makefile', tail: '' });
    });

    it('a dot-name keeps its whole name as the stem', () => {
      expect(splitName('.zshrc', '')).toEqual({ stem: '.zshrc', tail: '' });
    });

    it('a name no longer than its tail is all stem', () => {
      expect(splitName('.txt', 'txt')).toEqual({ stem: '.txt', tail: '' });
    });

    it('a name that does not end with its extension is all stem', () => {
      expect(splitName('archive.tar.gz', 'zip')).toEqual({ stem: 'archive.tar.gz', tail: '' });
    });
  });

  describe('positive cases', () => {
    it('a name of 255 characters keeps its extension', () => {
      const name = `${'a'.repeat(251)}.txt`;

      expect(splitName(name, 'txt')).toEqual({ stem: 'a'.repeat(251), tail: '.txt' });
    });

    it('only the last extension is the tail', () => {
      expect(splitName('archive.tar.gz', 'gz')).toEqual({ stem: 'archive.tar', tail: '.gz' });
    });
  });
});
