import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import { composite, contrastRatio, parseColour, resolveToken, type Rgba } from '../../../test/contrast';
import { declarations } from '../../../test/css';

type Pair = { readonly bg: string; readonly fg: string; readonly min: number; readonly over?: string };
type Tokens = ReadonlyMap<string, string>;

const read = (name: string): string => readFileSync(join(import.meta.dirname, name), 'utf8');
const primitive = read('primitive.css');
const semantic = read('semantic.css');
const normal: Tokens = new Map([...declarations(primitive), ...declarations(semantic)]);
const more: Tokens = new Map([...normal, ...declarations(semantic, 'prefers-contrast: more')]);

const surfaces = ['--surface-window', '--surface-raised', '--surface-overlay', '--surface-hover'];
const listSurfaces = ['--list-surface', '--list-surface-inactive', '--list-row-hover'];
const listTexts = [
  '--list-text',
  '--list-text-secondary',
  '--list-text-hidden',
  '--list-header-text',
  '--list-selected-text',
];
const pairs = (fgs: readonly string[], bgs: readonly string[], min: number, over?: string): readonly Pair[] =>
  fgs.flatMap((fg) => bgs.map((bg) => (over === undefined ? { bg, fg, min } : { bg, fg, min, over })));

const textPairs: readonly Pair[] = [
  ...pairs(['--text-primary', '--text-secondary', '--text-tertiary'], surfaces, 4.5),
  ...pairs(['--text-danger'], ['--surface-raised'], 4.5),
  ...pairs(['--accent-text'], ['--surface-window', '--surface-raised'], 4.5),
  ...pairs(['--text-on-accent'], ['--accent-fill'], 4.5),
  ...pairs(['--text-on-accent'], ['--surface-danger'], 4.5),
  ...pairs(listTexts, listSurfaces, 4.5),
  ...pairs(listTexts, ['--list-cursor-fill'], 4.5, '--list-surface'),
];
const markPairs: readonly Pair[] = [
  { bg: '--surface-raised', fg: '--border-control', min: 3 },
  { bg: '--list-surface', fg: '--list-cursor-edge', min: 3 },
  { bg: '--list-surface-inactive', fg: '--list-cursor-inactive-edge', min: 3 },
  { bg: '--list-surface', fg: '--list-selected-mark', min: 3 },
  { bg: '--list-cursor-fill', fg: '--list-selected-mark', min: 3, over: '--list-surface' },
  { bg: '--surface-window', fg: '--accent-text', min: 3 },
];

/** A gradient token is checked at each of its stops. */
const colours = (tokens: Tokens, name: string): readonly Rgba[] => {
  const value = resolveToken(tokens, name);
  const gradient = /^linear-gradient\((.*)\)$/.exec(value);
  if (gradient?.[1] === undefined) return [parseColour(value)];

  return gradient[1]
    .split(/,\s*(?=var\()/)
    .map((stop) => parseColour(resolveToken(tokens, stop.replace(/^var\(|\)$/g, ''))));
};

const surfaceColours = (tokens: Tokens, pair: Pair): readonly Rgba[] => {
  const under = pair.over === undefined ? undefined : colours(tokens, pair.over)[0];

  return colours(tokens, pair.bg).map((bg) => (under === undefined ? bg : composite(bg, under)));
};

/** The failures of a pair, one line each, naming the pair and its ratio. */
const failures = (tokens: Tokens, pair: Pair): readonly string[] =>
  surfaceColours(tokens, pair).flatMap((bg) =>
    colours(tokens, pair.fg).flatMap((fg) => {
      const ratio = contrastRatio(composite(fg, bg), bg);

      return ratio >= pair.min
        ? []
        : [
            `${pair.fg} on ${pair.bg}${pair.over === undefined ? '' : ` over ${pair.over}`}: ${ratio.toFixed(2)} < ${pair.min}`,
          ];
    }),
  );

const allFailures = (tokens: Tokens, list: readonly Pair[]): readonly string[] =>
  list.flatMap((p) => failures(tokens, p));

const rgb = (c: Rgba): string => `rgb(${Math.round(c.r)} ${Math.round(c.g)} ${Math.round(c.b)})`;

describe('contrast arithmetic', () => {
  describe('negative cases', () => {
    it('an unknown token in a pair fails with its name', () => {
      expect(() => failures(normal, { bg: '--surface-window', fg: '--text-nope', min: 4.5 })).toThrow('--text-nope');
    });

    it('a var() cycle fails with its names', () => {
      const cycle = new Map([
        ['--a', 'var(--b)'],
        ['--b', 'var(--a)'],
      ]);
      expect(() => resolveToken(cycle, '--a')).toThrow(/--a -> --b -> --a/);
    });

    it('a colour it cannot parse fails', () => {
      expect(() => parseColour('color-mix(in srgb, red, blue)')).toThrow('color-mix');
    });

    it('grey on grey under 4.5 is reported', () => {
      const grey = new Map([
        ['--bg', '#555555'],
        ['--fg', '#777777'],
      ]);
      const found = failures(grey, { bg: '--bg', fg: '--fg', min: 4.5 });
      expect(found).toHaveLength(1);
      expect(found[0]).toMatch(/--fg on --bg: \d\.\d\d < 4\.5/);
    });
  });

  describe('positive cases', () => {
    it('black on white is 21', () => {
      expect(contrastRatio(parseColour('#000'), parseColour('#ffffff'))).toBeCloseTo(21, 5);
    });

    it('a colour on itself is 1', () => {
      expect(contrastRatio(parseColour('#5465eb'), parseColour('#5465eb'))).toBe(1);
    });

    it('white at 50 % over black is rgb(128 128 128)', () => {
      expect(rgb(composite(parseColour('rgb(255 255 255 / 50%)'), parseColour('#000000')))).toBe('rgb(128 128 128)');
    });

    it('the ratio is symmetric', () => {
      const a = parseColour('#8b98ff');
      const b = parseColour('#0e0f12');
      expect(contrastRatio(a, b)).toBe(contrastRatio(b, a));
    });
  });
});

describe('the modern kit', () => {
  describe('positive cases', () => {
    it('every text pair reaches 4.5:1', () => {
      expect(allFailures(normal, textPairs)).toEqual([]);
    });

    it('every mark reaches 3:1', () => {
      expect(allFailures(normal, markPairs)).toEqual([]);
    });

    it('every text pair reaches 4.5:1 under prefers-contrast more', () => {
      expect(allFailures(more, textPairs)).toEqual([]);
    });

    it('every mark reaches 3:1 under prefers-contrast more', () => {
      expect(allFailures(more, markPairs)).toEqual([]);
    });
  });
});
