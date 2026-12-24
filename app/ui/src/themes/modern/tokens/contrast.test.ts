import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

import {
  colours,
  composite,
  contrastRatio,
  parseColour,
  resolveToken,
  type Rgba,
  type Tokens,
} from '../../../test/contrast';
import { declarations } from '../../../test/css';

type Pair = { readonly bg: string; readonly fg: string; readonly min: number; readonly over?: string };

const read = (name: string): string => readFileSync(join(import.meta.dirname, name), 'utf8');
const primitive = read('primitive.css');
const semantic = read('semantic.css');
const normal: Tokens = new Map([...declarations(primitive), ...declarations(semantic)]);
const more: Tokens = new Map([...normal, ...declarations(semantic, 'prefers-contrast: more')]);

const surfaces = ['--surface-window', '--surface-raised', '--surface-overlay', '--surface-hover'];
const texts = ['--text-primary', '--text-secondary', '--text-tertiary'];
const listSurfaces = ['--list-surface', '--list-surface-inactive'];
const listTexts = [
  '--list-text',
  '--list-text-secondary',
  '--list-text-hidden',
  '--list-header-active-text',
  '--list-header-text',
  '--list-selected-text',
];
const pairs = (fgs: readonly string[], bgs: readonly string[], min: number, over?: string): readonly Pair[] =>
  fgs.flatMap((fg) => bgs.map((bg) => (over === undefined ? { bg, fg, min } : { bg, fg, min, over })));

const codeTexts = ['keyword', 'string', 'number', 'comment', 'name', 'type', 'meta', 'invalid'].map(
  (kind) => `--code-${kind}`,
);
// The rows of a text, and what may lie under its letters there. Under the current match and under what is selected of a
// marked run the letters take the colour of the mark or of the text.
const rows = '--elevation-2-surface';

const textPairs: readonly Pair[] = [
  ...pairs(codeTexts, [rows], 4.5),
  ...pairs(codeTexts, ['--find-mark', '--text-selection'], 4.5, rows),
  ...pairs(texts, surfaces, 4.5),
  ...pairs(texts, ['--surface-sidebar', '--surface-tile'], 4.5),
  ...pairs(['--text-primary', '--text-secondary'], ['--surface-pressed'], 4.5),
  ...pairs(texts, ['--surface-raised-sheen'], 4.5, '--surface-raised'),
  ...pairs(texts, ['--surface-raised-sheen'], 4.5, '--surface-overlay'),
  ...pairs(['--text-danger'], ['--surface-raised'], 4.5),
  ...pairs(['--text-warning'], ['--surface-raised'], 4.5),
  ...pairs(['--text-danger'], ['--surface-raised-sheen'], 4.5, '--surface-raised'),
  ...pairs(['--accent-text'], ['--surface-window', '--surface-raised', '--surface-overlay', '--surface-sidebar'], 4.5),
  ...pairs(['--text-on-accent'], ['--accent-fill', '--danger-fill'], 4.5),
  ...pairs(['--menu-item-active-text'], ['--menu-item-active'], 4.5),
  ...pairs(['--text-primary', '--text-secondary'], ['--notice-warning-surface'], 4.5),
  ...pairs(['--text-primary'], ['--find-mark'], 4.5, '--surface-raised'),
  ...pairs(['--find-mark-current-text'], ['--find-mark-current'], 4.5),
  ...pairs(['--text-primary'], ['--text-selection', '--text-selection-weak'], 4.5, '--surface-raised'),
  ...pairs(['--find-mark-current-text'], ['--text-selection', '--text-selection-weak'], 4.5, '--find-mark-current'),
  ...pairs(listTexts, listSurfaces, 4.5),
  ...pairs(listTexts, ['--list-row-hover'], 4.5, '--list-surface'),
  ...pairs(listTexts, ['--list-row-stripe'], 4.5, '--list-surface'),
  ...pairs(listTexts, ['--list-row-stripe'], 4.5, '--list-surface-inactive'),
  ...pairs(listTexts, ['--list-cursor-fill'], 4.5, '--list-surface'),
];
const markPairs: readonly Pair[] = [
  { bg: '--surface-raised', fg: '--border-control', min: 3 },
  { bg: '--surface-window', fg: '--border-control', min: 3 },
  { bg: '--list-surface', fg: '--list-cursor-edge', min: 3 },
  { bg: '--list-surface-inactive', fg: '--list-cursor-inactive-edge', min: 3 },
  { bg: '--list-surface', fg: '--list-selected-mark', min: 3 },
  { bg: '--list-cursor-fill', fg: '--list-selected-mark', min: 3, over: '--list-surface' },
  { bg: '--surface-window', fg: '--accent-text', min: 3 },
  { bg: '--surface-sidebar', fg: '--accent-text', min: 3 },
  { bg: '--notice-warning-surface', fg: '--notice-warning-icon', min: 3 },
  { bg: '--accent-fill', fg: '--text-on-accent', min: 3 },
  { bg: '--surface-pressed', fg: '--text-secondary', min: 3 },
];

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

    it('a gradient stop that is not a colour fails with its text', () => {
      const bad = new Map([
        ['--a', '#000000'],
        ['--g', 'linear-gradient(180deg, var(--a), nope 50%)'],
      ]);
      expect(() => colours(bad, '--g')).toThrow('nope');
    });

    it('a layered value over a translucent bottom layer fails with its name', () => {
      const bad = new Map([
        ['--fill', 'rgba(0, 0, 0, 0.5)'],
        ['--layered', 'rgba(255, 255, 255, 0.5), var(--fill)'],
      ]);
      expect(() => colours(bad, '--layered')).toThrow('the bottom layer of --layered is not opaque');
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

    it('a gradient with an angle and stop positions is read at each stop', () => {
      const map = new Map([
        ['--a', '#000000'],
        ['--b', '#ffffff'],
        ['--g', 'linear-gradient(115deg, var(--a) 45%, var(--b) 100%)'],
      ]);
      expect(colours(map, '--g').map(rgb)).toEqual(['rgb(0 0 0)', 'rgb(255 255 255)']);
    });

    it('a radial gradient is read at each stop', () => {
      const map = new Map([
        ['--a', '#000000'],
        ['--b', '#ffffff'],
        ['--g', 'radial-gradient(ellipse at 50% 0%, var(--b), var(--a) 70%)'],
      ]);
      expect(colours(map, '--g').map(rgb)).toEqual(['rgb(255 255 255)', 'rgb(0 0 0)']);
    });

    it('a layered fill composites its top layer over the bottom', () => {
      const map = new Map([
        ['--a', '#000000'],
        ['--fill', 'var(--a)'],
        ['--layered', 'var(--sheen), var(--fill)'],
        ['--sheen', 'linear-gradient(180deg, rgba(255, 255, 255, 0.5), rgba(255, 255, 255, 0) 48%)'],
      ]);
      expect(colours(map, '--layered')).toEqual([
        { a: 1, b: 127.5, g: 127.5, r: 127.5 },
        { a: 1, b: 0, g: 0, r: 0 },
      ]);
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

    it('every glow token is none under prefers-contrast more, and the focus ring has no halo', () => {
      const overrides = new Map(declarations(semantic, 'prefers-contrast: more'));
      const glows = ['--glow-accent', '--glow-danger', '--accent-sheen-shadow', '--list-cursor-glow'];
      expect(glows.map((name) => [name, overrides.get(name)])).toEqual(glows.map((name) => [name, 'none']));
      expect(overrides.get('--focus-ring')).toBeDefined();
      expect(overrides.get('--focus-ring')).not.toContain('16px');
    });
  });
});
