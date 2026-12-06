import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import { declarations } from '../../test/css';
import { OVERSCAN, ROW_HEIGHT } from './list-metrics';

const css = (name: string): string => readFileSync(join(import.meta.dirname, name), 'utf8');

// Each `@container` rule of modern.css as the width it starts under and the columns it hides.
const containerRules = (): readonly { readonly hides: readonly string[]; readonly under: number }[] =>
  [...css('modern.css').matchAll(/@container \(not \(min-width: (\d+)px\)\) \{([\s\S]*?)\n\}/g)].map((rule) => ({
    hides: [...(rule[2] ?? '').matchAll(/\.mk-cell-(\w+) \{\s*display: none;/g)].map((hidden) => hidden[1] ?? ''),
    under: Number(rule[1]),
  }));

describe('list metrics', () => {
  describe('negative cases', () => {
    it('ROW_HEIGHT equals --size-row', () => {
      expect(declarations(css('tokens/semantic.css')).get('--size-row')).toBe(`${ROW_HEIGHT}px`);
    });

    it('the columns hide Extension first, then Date, then Size', () => {
      expect(containerRules()).toEqual([
        { hides: ['ext'], under: 520 },
        { hides: ['date'], under: 360 },
        { hides: ['size'], under: 240 },
      ]);
      expect(css('modern.css')).not.toMatch(/\.mk-cell-name \{\s*display: none/);
    });
  });

  describe('positive cases', () => {
    it('the overscan draws rows beyond the viewport', () => {
      expect(OVERSCAN).toBeGreaterThan(0);
    });
  });
});
