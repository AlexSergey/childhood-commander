import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import en from '../locales/en.json' with { type: 'json' };
import { checkTranslation } from '../test/translations';

const SRC = join(import.meta.dirname, '..');

const isSource = (path: string): boolean =>
  /\.tsx?$/.test(path) &&
  !/\.(?:test|generated)\.tsx?$/.test(path) &&
  !path.includes('/test/') &&
  !path.endsWith('/fixtures.ts');

const sourceFiles = (dir: string): readonly string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);

    return entry.isDirectory() ? sourceFiles(path) : isSource(path) ? [path] : [];
  });

const english: Readonly<Record<string, string>> = en;

/** A plural key is used through its base: the base stands for its `.one` and `.other` forms. */
const withPluralForms = (key: string): readonly string[] =>
  `${key}.other` in english ? [`${key}.one`, `${key}.other`] : [key];

const usedKeys = (): ReadonlySet<string> =>
  new Set(
    sourceFiles(SRC).flatMap(
      (file) =>
        readFileSync(file, 'utf8')
          .match(/'ui\.[\w.-]+'/g)
          ?.flatMap((literal) => withPluralForms(literal.slice(1, -1))) ?? [],
    ),
  );

const localeFiles = (): readonly string[] =>
  readdirSync(join(SRC, 'locales')).filter((name) => name.endsWith('.json') && name !== 'en.json');

describe('UI keys', () => {
  describe('negative cases', () => {
    it('every key of en.json is used in the source', () => {
      const used = usedKeys();

      expect(Object.keys(english).filter((key) => !used.has(key))).toEqual([]);
    });

    it('every key used in the source is in en.json', () => {
      expect([...usedKeys()].filter((key) => !(key in english))).toEqual([]);
    });

    it('a translation with an unknown key is reported', () => {
      expect(checkTranslation({ 'ui.a': 'A' }, { 'ui.b': 'B' })).toEqual([{ key: 'ui.b', kind: 'unknown-key' }]);
    });

    it('a translation that drops a placeholder is reported', () => {
      expect(checkTranslation({ 'ui.a': 'Version {version}' }, { 'ui.a': 'Версия' })).toEqual([
        { key: 'ui.a', kind: 'changed-placeholders' },
      ]);
    });
  });

  describe('positive cases', () => {
    it('a plural key is used through its base', () => {
      const used = usedKeys();

      expect(used.has('ui.settings.search.matches.one')).toBe(true);
      expect(used.has('ui.settings.search.matches.other')).toBe(true);
      expect(used.has('ui.settings.search.matches')).toBe(false);
    });

    it('every shipped translation passes the check', () => {
      for (const name of localeFiles()) {
        const translation = JSON.parse(readFileSync(join(SRC, 'locales', name), 'utf8')) as Record<string, string>;

        expect({ name, problems: checkTranslation(english, translation) }).toEqual({ name, problems: [] });
      }
    });
  });
});
