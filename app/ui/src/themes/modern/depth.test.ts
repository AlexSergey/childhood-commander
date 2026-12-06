import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { cssFilesUnder } from '../../test/css';

const files = cssFilesUnder(dirname(fileURLToPath(import.meta.url)));
const allCss = files.map((file) => file.text.replaceAll(/\/\*[\s\S]*?\*\//g, '')).join('\n');
const controls = files.find((file) => file.path.endsWith('controls.css'))?.text ?? '';

type Rule = { readonly body: string; readonly selector: string };

const rulesOf = (css: string): readonly Rule[] =>
  [...css.replaceAll(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
    body: m[2] ?? '',
    selector: (m[1] ?? '').trim(),
  }));

const declarationsOf = (css: string): readonly { readonly name: string; readonly value: string }[] =>
  [...css.matchAll(/(?:^|[;{\s])([\w-]+)\s*:([^;{}]+);/g)].map((m) => ({
    name: m[1] ?? '',
    value: (m[2] ?? '').trim(),
  }));

const GLOW = /--(?:glow-accent|glow-danger|accent-sheen-shadow|list-cursor-glow)\b/;

describe('depth', () => {
  describe('negative cases', () => {
    it('a glow token is the only value of its box-shadow', () => {
      const shadows = declarationsOf(allCss).filter((d) => d.name === 'box-shadow' && GLOW.test(d.value));

      expect(shadows.length).toBeGreaterThan(0);
      for (const shadow of shadows) {
        expect(shadow.value).toMatch(/^var\(--[\w-]+\)$/);
      }
    });

    it('no transition names box-shadow', () => {
      const transitions = declarationsOf(allCss).filter((d) => d.name.startsWith('transition'));

      expect(transitions.length).toBeGreaterThan(0);
      for (const transition of transitions) {
        expect(transition.value).not.toContain('box-shadow');
      }
    });

    it('a danger button never glows', () => {
      const danger = rulesOf(controls).filter((rule) => rule.selector.includes("[data-variant='danger']"));

      expect(danger.length).toBeGreaterThan(0);
      for (const rule of danger) {
        expect(rule.body).not.toMatch(/--glow-/);
        expect(rule.selector).not.toContain('::after');
      }
    });
  });

  describe('positive cases', () => {
    it('the primary glow sits on a pseudo-element faded by opacity', () => {
      const rules = rulesOf(controls);
      const after = rules.find((rule) => rule.selector.endsWith("[data-variant='primary']::after"));
      const hover = rules.find((rule) => rule.selector.endsWith("[data-variant='primary']:hover::after"));

      expect(after?.body).toContain('--glow-accent');
      expect(hover?.body).toMatch(/opacity:\s*1/);
    });

    it('the focus ring of a button is declared after its variants', () => {
      const ring = controls.indexOf('.mk-button:focus-visible');

      expect(ring).toBeGreaterThan(controls.lastIndexOf('[data-variant='));
    });
  });
});
