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
    it('spacing is on a 4 px grid', () => {
      const semantic = declarations(named('tokens/semantic.css').text);
      const spaces = [1, 2, 3, 4, 5, 6, 7, 8].map((n) => px(semantic, `--space-${n}`));

      expect(spaces.filter((value) => !(value > 0 && value % 4 === 0))).toEqual([]);
    });

    it('the radii are 2, 3, 4, 6, 10 and 14 px', () => {
      const semantic = declarations(named('tokens/semantic.css').text);

      expect([1, 2, 3, 4, 5, 6].map((n) => px(semantic, `--radius-${n}`))).toEqual([2, 3, 4, 6, 10, 14]);
    });

    it('the row is 24 px', () => {
      expect(declarations(named('tokens/semantic.css').text).get('--size-row')).toBe('24px');
    });

    it('the durations are 80, 120, 200 and 320 ms', () => {
      const motion = declarations(named('tokens/motion.css').text);

      expect([1, 2, 3, 4].map((n) => motion.get(`--duration-${n}`))).toEqual(['80ms', '120ms', '200ms', '320ms']);
    });

    it('reduced motion sets every duration to 0ms', () => {
      const reduced = declarations(named('tokens/motion.css').text, 'prefers-reduced-motion: reduce');

      expect([1, 2, 3, 4].map((n) => reduced.get(`--duration-${n}`))).toEqual(['0ms', '0ms', '0ms', '0ms']);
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
