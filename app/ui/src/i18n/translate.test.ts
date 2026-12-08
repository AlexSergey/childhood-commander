import { describe, expect, it } from 'vitest';

import type { TextArg } from '../ipc/bindings.generated';

import { EN, RU } from './fixtures';
import { translate, translateText } from './translate';

describe('translate', () => {
  describe('negative cases', () => {
    it('shows the key when it is missing everywhere', () => {
      expect(translate(EN, 'en', 'core.no.such')).toBe('core.no.such');
    });

    it('leaves an unknown placeholder as written', () => {
      expect(translate(EN, 'en', 'core.free.space', { size: { kind: 'size', value: 1500 } })).toBe(
        '1.5 kB free on {name}',
      );
    });

    it('resolves an empty list to an empty string', () => {
      expect(translate({ 'core.x.y': '[{lost}]' }, 'en', 'core.x.y', { lost: { kind: 'list', value: [] } })).toBe('[]');
    });

    it('falls back to .other when the locale category is missing', () => {
      expect(translate(EN, 'en', 'core.only', { count: { kind: 'count', value: 1 } })).toBe('only 1');
    });
  });

  describe('positive cases', () => {
    it('replaces placeholders with formatted arguments', () => {
      const text = translate(EN, 'en', 'core.free.space', {
        name: { kind: 'text', value: 'Disk' },
        size: { kind: 'size', value: 59_870_000_000 },
      });
      expect(text).toBe('59.87 GB free on Disk');
    });

    it('picks .one and .other in English', () => {
      expect(translate(EN, 'en', 'core.files.count', { count: { kind: 'count', value: 1 } })).toBe('1 file');
      expect(translate(EN, 'en', 'core.files.count', { count: { kind: 'count', value: 1200 } })).toBe('1,200 files');
    });

    it('picks .few in Russian', () => {
      expect(translate(RU, 'ru', 'core.files.count', { count: { kind: 'count', value: 3 } })).toBe('3 файла');
      expect(translate(RU, 'ru', 'core.files.count', { count: { kind: 'count', value: 5 } })).toBe('5 файлов');
    });

    it('formats dates and paths', () => {
      const dictionary = { 'core.x.y': '{when} {where}' };
      expect(
        translate(dictionary, 'en', 'core.x.y', {
          when: { kind: 'date', value: 0 },
          where: { kind: 'path', value: '/tmp' },
        }),
      ).toBe('Jan 1, 1970 /tmp');
    });

    it("joins a list in the locale's words", () => {
      const dictionary = {
        'core.metadata.permissions': 'its permissions',
        'core.metadata.tags': 'its Finder tags',
        'core.report.kept-partly': '“{name}” was copied without {lost}.',
      };
      const lost: TextArg = {
        kind: 'list',
        value: [
          { args: {}, key: 'core.metadata.permissions' },
          { args: {}, key: 'core.metadata.tags' },
        ],
      };
      expect(translate(dictionary, 'en', 'core.metadata.permissions')).toBe('its permissions');
      expect(
        translate(dictionary, 'en', 'core.report.kept-partly', { lost, name: { kind: 'text', value: 'a.txt' } }),
      ).toBe('“a.txt” was copied without its permissions and its Finder tags.');
    });

    it('translates a Text from the core', () => {
      expect(translateText(EN, 'en', { args: { count: { kind: 'count', value: 2 } }, key: 'core.files.count' })).toBe(
        '2 files',
      );
    });
  });
});
