import { describe, expect, it } from 'vitest';

import { findRanges, markParts, normalizeQuery, type SearchSection, searchSettings } from './settings-search';

const sections: readonly SearchSection[] = [
  {
    id: 'core.general',
    settings: [
      { description: 'The look of the whole window.', key: 'core.ui.theme', label: 'Theme' },
      {
        description: "The language of the app's texts. Takes effect at once.",
        key: 'core.ui.language',
        label: 'Language',
      },
    ],
    title: 'General',
  },
  {
    id: 'module.demo',
    settings: [{ description: 'Turns the demo on.', key: 'module.demo.flag', label: 'Demo flag' }],
    title: 'Demo',
  },
];

describe('settingsSearch', () => {
  describe('negative cases', () => {
    it('a blank query finds nothing', () => {
      expect(searchSettings('', sections)).toEqual([]);
      expect(searchSettings('   ', sections)).toEqual([]);
      expect(normalizeQuery('  ')).toBeNull();
    });

    it('a query that matches nothing keeps no section', () => {
      expect(searchSettings('xyz', sections)).toEqual([]);
    });

    it('the setting key is not searched', () => {
      expect(searchSettings('core.ui', sections)).toEqual([]);
    });

    it('a section matching nothing is left out', () => {
      expect(searchSettings('flag', sections).map((section) => section.id)).toEqual(['module.demo']);
    });

    it('a text whose lower case changes its length is not marked wrongly', () => {
      expect(findRanges('İstanbul', 'stan')).toEqual([{ end: 8, start: 0 }]);
      expect(findRanges('İx', 'q')).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('upper or lower case does not matter', () => {
      const lower = searchSettings('lang', sections);
      expect(lower).not.toEqual([]);
      expect(searchSettings('LANG', sections)).toEqual(lower);
      expect(searchSettings('Lang', sections)).toEqual(lower);
    });

    it('the query is trimmed', () => {
      expect(searchSettings('  lang ', sections)).toEqual(searchSettings('lang', sections));
      expect(normalizeQuery('  lang ')).toBe('lang');
    });

    it('a description matches', () => {
      expect(searchSettings('window', sections)).toEqual([
        {
          id: 'core.general',
          settings: [{ description: [{ end: 28, start: 22 }], key: 'core.ui.theme', label: [] }],
          title: [],
        },
      ]);
    });

    it('every match is ranged', () => {
      expect(findRanges('a banana', 'an')).toEqual([
        { end: 5, start: 3 },
        { end: 7, start: 5 },
      ]);
      expect(findRanges('aaa', 'aa')).toEqual([{ end: 2, start: 0 }]);
      expect(findRanges('abc', '')).toEqual([]);
    });

    it("sections and settings keep the core's order", () => {
      const found = searchSettings('the', sections);
      expect(found.map((section) => section.id)).toEqual(['core.general', 'module.demo']);
      expect(found[0]?.settings.map((setting) => setting.key)).toEqual(['core.ui.theme', 'core.ui.language']);
    });

    it('a section is kept by its title alone with no matching setting', () => {
      expect(searchSettings('gener', sections)).toEqual([
        { id: 'core.general', settings: [], title: [{ end: 5, start: 0 }] },
      ]);
    });

    it('markParts splits a text at its ranges', () => {
      expect(markParts('a banana', [{ end: 5, start: 3 }])).toEqual([
        { mark: false, text: 'a b' },
        { mark: true, text: 'an' },
        { mark: false, text: 'ana' },
      ]);
      expect(markParts('abc', [])).toEqual([{ mark: false, text: 'abc' }]);
      expect(markParts('', [])).toEqual([]);
      expect(
        markParts('abcd', [
          { end: 1, start: 0 },
          { end: 4, start: 3 },
        ]),
      ).toEqual([
        { mark: true, text: 'a' },
        { mark: false, text: 'bc' },
        { mark: true, text: 'd' },
      ]);
    });
  });
});
