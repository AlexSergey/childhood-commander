import { dirname, relative } from 'node:path';
import { describe, expect, it } from 'vitest';

import { type CssFile, cssFilesUnder, declarations, varReads } from '../../../test/css';

const kitDir = dirname(import.meta.dirname);
const files = cssFilesUnder(kitDir);
const rel = (file: CssFile): string => relative(kitDir, file.path);
const named = (name: string): CssFile => {
  const file = files.find((f) => rel(f) === name);
  if (file === undefined) throw new Error(`${name} is missing`);

  return file;
};
const isTokenFile = (file: CssFile): boolean => rel(file).startsWith('tokens/');
const isComponentFile = (file: CssFile): boolean => !isTokenFile(file) && !rel(file).startsWith('base/');
const stripComments = (css: string): string => css.replace(/\/\*[\s\S]*?\*\//g, '');
const themeSelector = "[data-theme='modern'], [data-theme='modern'] ::backdrop";

const defined = new Set(
  files.flatMap((f) => [...declarations(f.text).keys(), ...declarations(f.text, 'prefers-contrast: more').keys()]),
);
const bodies = (css: string): readonly string[] =>
  [...stripComments(css).matchAll(/\{([^{}]*)\}/g)].map((m) => m[1] ?? '');
const rawLengths = (css: string): readonly string[] =>
  bodies(css).flatMap((body) =>
    [...body.matchAll(/(?<![\w.-])-?(\d+(?:\.\d+)?|\.\d+)px/g)].filter((m) => m[1] !== '1').map((m) => m[0]),
  );
const px = (map: ReadonlyMap<string, string>, name: string): number => Number.parseInt(map.get(name) ?? '', 10);

describe('modern kit token use', () => {
  describe('negative cases', () => {
    it('a colour value appears only in primitive.css', () => {
      const offenders = files.filter(
        (f) => rel(f) !== 'tokens/primitive.css' && /#[\da-f]{3,8}\b|rgba?\(|hsla?\(/i.test(stripComments(f.text)),
      );

      expect(offenders.map(rel)).toEqual([]);
    });

    it('a primitive is read only inside tokens/', () => {
      const offenders = files.filter(
        (f) => !isTokenFile(f) && varReads(f.text).some((name) => name.startsWith('--p-')),
      );

      expect(offenders.map(rel)).toEqual([]);
    });

    it('every var() the kit reads is defined by the kit', () => {
      const unknown = files.flatMap((f) => varReads(f.text).filter((name) => !defined.has(name)));

      expect(unknown).toEqual([]);
    });

    it('a component writes no px radius', () => {
      const offenders = files.filter(isComponentFile).filter((f) => /radius[^;]*\d\s*px/.test(stripComments(f.text)));

      expect(offenders.map(rel)).toEqual([]);
    });

    it('a component writes no raw length but the hairline', () => {
      const offenders = files
        .filter(isComponentFile)
        .flatMap((f) => rawLengths(f.text).map((length) => `${rel(f)}: ${length}`));

      expect(offenders).toEqual([]);
    });

    it('a token file declares its tokens on the theme and its backdrop', () => {
      const wrong = files
        .filter((f) => isTokenFile(f) || rel(f) === 'base/typography.css')
        .flatMap((f) =>
          [...stripComments(f.text).matchAll(/([^{}]+)\{([^{}]*)\}/g)]
            .filter((m) => /--[\w-]+\s*:/.test(m[2] ?? ''))
            .map((m) => (m[1] ?? '').replace(/\s+/g, ' ').trim())
            .filter((selector) => selector !== themeSelector)
            .map((selector) => `${rel(f)}: ${selector}`),
        );

      expect(wrong).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('every space is N × 4 px with -5 read as a half', () => {
      const semantic = declarations(named('tokens/semantic.css').text);
      const spaces = [...semantic.keys()]
        .map((name) => /^--space-(\d+)(-5)?$/.exec(name))
        .filter((m): m is RegExpExecArray => m !== null)
        .map((m) => ({ n: Number(m[1]) + (m[2] === undefined ? 0 : 0.5), name: m[0].slice('--space-'.length) }))
        .map((space) => ({ ...space, value: px(semantic, `--space-${space.name}`) }));

      expect(spaces.filter((space) => space.value !== space.n * 4).map((space) => space.name)).toEqual([]);
      expect([...spaces].sort((a, b) => a.value - b.value).map((space) => space.name)).toEqual(
        '0-5, 1, 1-5, 2, 3, 3-5, 4, 5, 6, 7, 8, 10, 12'.split(', '),
      );
    });

    it('the radii are 2, 3, 4, 6, 10, 14, 18, 20 px and the pill', () => {
      const semantic = declarations(named('tokens/semantic.css').text);

      expect([1, 2, 3, 4, 5, 6, 7, 8].map((n) => px(semantic, `--radius-${n}`))).toEqual([2, 3, 4, 6, 10, 14, 18, 20]);
      expect(semantic.get('--radius-pill')).toBe('9999px');
    });

    it('the type scale has its sizes and lines', () => {
      const typography = declarations(named('base/typography.css').text);
      const steps = ['label', 'caption', 'footnote', 'body', 'body-strong', 'callout', 'title-3', 'title-2'];

      expect(steps.map((step) => px(typography, `--type-${step}-size`))).toEqual([11, 11, 12, 13, 13, 15, 17, 22]);
      expect(steps.map((step) => px(typography, `--type-${step}-line`))).toEqual([14, 14, 16, 18, 18, 20, 22, 28]);
      expect([...typography.keys()].filter((name) => name.startsWith('--font-size-'))).toEqual([]);
    });

    it('the row is 24 px', () => {
      expect(declarations(named('tokens/semantic.css').text).get('--size-row')).toBe('24px');
    });

    it('the durations are 80, 120, 200, 320 and 480 ms', () => {
      const motion = declarations(named('tokens/motion.css').text);

      expect([1, 2, 3, 4, 5].map((n) => motion.get(`--duration-${n}`))).toEqual([
        '80ms',
        '120ms',
        '200ms',
        '320ms',
        '480ms',
      ]);
    });

    it('reduced motion sets every duration to 0ms, the press scale to 1 and every distance to 0', () => {
      const reduced = declarations(named('tokens/motion.css').text, 'prefers-reduced-motion: reduce');

      expect([1, 2, 3, 4, 5].map((n) => reduced.get(`--duration-${n}`))).toEqual(['0ms', '0ms', '0ms', '0ms', '0ms']);
      expect(reduced.get('--scale-press')).toBe('1');
      expect([1, 2, 3].map((n) => reduced.get(`--distance-${n}`))).toEqual(['0px', '0px', '0px']);
    });

    it('prefers-contrast more redefines the borders', () => {
      const more = declarations(named('tokens/semantic.css').text, 'prefers-contrast: more');

      expect(
        ['--border-subtle', '--border-default', '--border-strong', '--border-control'].filter(
          (name) => !more.has(name),
        ),
      ).toEqual([]);
    });
  });
});
