import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (name: string): string => readFileSync(join(import.meta.dirname, name), 'utf8');

const tokens = read('tokens.css');
const styles = read('modern.css');

const defined = new Set([...tokens.matchAll(/(--[\w-]+)\s*:/g)].map((m) => m[1]));
const read_ = [...styles.matchAll(/var\((--[\w-]+)/g)].map((m) => m[1] ?? '');

describe('modern kit tokens', () => {
  describe('negative cases', () => {
    it('a component style uses no raw colour', () => {
      expect(styles).not.toMatch(/#[\da-f]{3,8}\b|rgba?\(|hsla?\(/i);
    });

    it('every var() a component reads is defined by the kit', () => {
      expect(read_.filter((name) => !defined.has(name))).toEqual([]);
    });

    it('a component style reads no primitive', () => {
      expect(read_.filter((name) => name.startsWith('--p-'))).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('keeps every token under the modern theme', () => {
      expect(tokens.trim().startsWith("[data-theme='modern']")).toBe(true);
    });

    it('puts spacing on a 4 px grid', () => {
      const spaces = [...tokens.matchAll(/--space-\d+:\s*(\d+)px/g)].map((m) => Number(m[1]));

      expect(spaces.length).toBeGreaterThan(0);
      expect(spaces.filter((px) => px % 4 !== 0)).toEqual([]);
    });
  });
});
