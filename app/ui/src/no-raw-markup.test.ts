import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

// The ways to have a text read as markup. A shown file is untrusted: what it says is drawn as text.
const RAW = /dangerouslySetInnerHTML|innerHTML|outerHTML|insertAdjacentHTML/;

const srcDir = dirname(fileURLToPath(import.meta.url));

const sources = (): readonly string[] =>
  readdirSync(srcDir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name))
    .map((entry) => join(entry.parentPath, entry.name));

describe('raw markup', () => {
  describe('negative cases', () => {
    it('no source has a text read as markup', () => {
      const found = sources().filter((file) => RAW.test(readFileSync(file, 'utf8')));

      expect(found.map((file) => relative(srcDir, file))).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('finds the sources and knows each way', () => {
      expect(sources().map((file) => relative(srcDir, file))).toContain(join('themes', 'modern', 'viewer.tsx'));
      for (const way of ['dangerouslySetInnerHTML', 'innerHTML', 'outerHTML', 'insertAdjacentHTML']) {
        expect(RAW.test(way)).toBe(true);
      }
    });
  });
});
