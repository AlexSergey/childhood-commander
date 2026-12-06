import { dirname, relative } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

import { cssFilesUnder } from './css';
import { cssProblems, type CssRule } from './css-rules';

const rulesOf = (css: string): readonly CssRule[] => cssProblems(css).map((problem) => problem.rule);
const srcDir = dirname(dirname(fileURLToPath(import.meta.url)));

describe('CSS guard', () => {
  describe('negative cases', () => {
    it('rejects color-mix()', () => {
      expect(rulesOf('a { color: color-mix(in srgb, red, blue); }')).toEqual(['color-mix']);
    });

    it('rejects @property', () => {
      expect(rulesOf('@property --x { syntax: "<length>"; inherits: false; initial-value: 0px; }')).toEqual([
        'at-property',
      ]);
    });

    it('rejects the linear() easing', () => {
      expect(rulesOf('a { transition: opacity 1s linear(0, 1); }')).toEqual(['linear-easing']);
    });

    it('rejects @starting-style', () => {
      expect(rulesOf('a { opacity: 1; @starting-style { opacity: 0; } }')).toContain('starting-style');
    });

    it('rejects a nested rule', () => {
      expect(rulesOf('a { color: red; b { color: blue; } }')).toEqual(['nesting']);
    });

    it('rejects transition: all', () => {
      expect(rulesOf('a { transition: all 1s; }')).toEqual(['transition-all']);
    });

    it('rejects transition-property: all', () => {
      expect(rulesOf('a { transition-property: all; }')).toEqual(['transition-all']);
    });

    it('rejects backdrop-filter without its -webkit- twin', () => {
      expect(rulesOf('a { backdrop-filter: blur(4px); }')).toEqual(['backdrop-filter-unprefixed']);
    });

    it('rejects a transition of width', () => {
      expect(rulesOf('a { transition: opacity 1s, width 1s ease; }')).toEqual(['motion-on-layout']);
    });

    it('rejects a keyframe that moves top', () => {
      expect(rulesOf('@keyframes slide { from { top: 0; } to { top: 10px; } }')).toEqual([
        'motion-on-layout',
        'motion-on-layout',
      ]);
    });

    it('reports the line of the problem', () => {
      expect(cssProblems('a {\n  color: red;\n}\n\n/* note\n   more */\nb {\n  transition: all 1s;\n}\n')).toEqual([
        { line: 8, rule: 'transition-all' },
      ]);
    });
  });

  describe('positive cases', () => {
    it('accepts linear-gradient() and the linear keyword', () => {
      expect(rulesOf('a { background: linear-gradient(red, blue); transition: opacity 1s linear; }')).toEqual([]);
    });

    it('accepts a rule inside @media and @container', () => {
      expect(
        rulesOf('@media (min-width: 1px) { a { color: red; } } @container (min-width: 1px) { b { color: red; } }'),
      ).toEqual([]);
    });

    it('accepts transitions of transform, opacity and colours', () => {
      expect(
        rulesOf(
          'a { transition: transform 1s, opacity 1s, color 1s, background-color 1s, box-shadow 1s; }' +
            ' b { transition-property: border-color, outline-color, fill, stroke; }' +
            ' @keyframes fade { from { opacity: 0; transform: none; animation-timing-function: ease; } to { opacity: 1; } }',
        ),
      ).toEqual([]);
    });

    it('accepts backdrop-filter with its twin', () => {
      expect(rulesOf('a { -webkit-backdrop-filter: blur(4px); backdrop-filter: blur(4px); }')).toEqual([]);
    });

    it('ignores a rule written in a comment', () => {
      expect(
        rulesOf('/* a { transition: all 1s; color: color-mix(in srgb, red, blue); } */ a { color: red; }'),
      ).toEqual([]);
    });

    it('every CSS file of src/ passes', () => {
      const files = cssFilesUnder(srcDir);
      const found = files.flatMap((file) =>
        cssProblems(file.text).map(
          (problem) => `${relative(srcDir, file.path)}:${String(problem.line)} ${problem.rule}`,
        ),
      );

      expect(files.length).toBeGreaterThan(0);
      expect(found).toEqual([]);
    });
  });
});
