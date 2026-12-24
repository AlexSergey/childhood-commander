import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { CodeRunModel, SelectedModel, TextMarkModel } from '../../logic/models';

import { RowText } from './row-text';

const mark = (from: number, to: number, current = false): TextMarkModel => ({ current, from, to });

const chosen = (from: number, to: number): SelectedModel => ({ from, lineEnd: false, to });

/** What `parent` holds with each marked run in brackets, the current one in braces, and what is selected in bars. */
const written = (parent: Node): string =>
  [...parent.childNodes]
    .map((node) => {
      if (!(node instanceof HTMLElement)) {
        return node.textContent;
      }
      const content = written(node);

      if (node.className.startsWith('tok-')) {
        return `<${node.className.slice('tok-'.length)}:${content}>`;
      }
      // What only holds the runs of a part together.
      if (node.className === '' && node.tagName === 'SPAN') {
        return content;
      }

      return node.tagName !== 'MARK' ? `|${content}|` : 'current' in node.dataset ? `{${content}}` : `[${content}]`;
    })
    .join('');

const run = (from: number, to: number, classes = 'tok-keyword'): CodeRunModel => ({ classes, from, to });

const drawn = (
  text: string,
  marks: readonly TextMarkModel[],
  selected: null | SelectedModel = null,
  code: readonly CodeRunModel[] = [],
): string => {
  const { container, unmount } = render(<RowText code={code} marks={marks} selected={selected} text={text} />);
  const runs = written(container);
  unmount();

  return runs;
};

describe('RowText', () => {
  describe('negative cases', () => {
    it('a mark past the text is cut or left out', () => {
      expect(drawn('abc', [mark(2, 9), mark(5, 9), mark(3, 3)])).toBe('ab[c]');
    });

    it('marks that overlap draw no character twice', () => {
      expect(drawn('abcdef', [mark(0, 3), mark(2, 5), mark(2, 4)])).toBe('[abc][de]f');
    });

    it('marks that touch stay apart', () => {
      expect(drawn('aab', [mark(0, 1), mark(1, 2, true)])).toBe('[a]{a}b');
    });

    it('a text without a mark is drawn as it is', () => {
      expect(drawn('a\tb', [])).toBe('a\tb');
      expect(drawn('', [])).toBe('');
    });

    it('nothing is drawn for a selection of nothing or past the text', () => {
      expect(drawn('abc', [mark(1, 2)], chosen(2, 2))).toBe('a[b]c');
      expect(drawn('abc', [], chosen(3, 9))).toBe('abc');
      expect(drawn('abc', [], chosen(2, 9))).toBe('ab|c|');
    });

    it('a run of the language past the text is cut or left out', () => {
      expect(drawn('abc', [], null, [run(2, 9), run(5, 9), run(3, 3)])).toBe('ab<keyword:c>');
    });
  });

  describe('positive cases', () => {
    it('counts in UTF-16 units', () => {
      expect(drawn('😀x e\u0301x', [mark(2, 3), mark(4, 7, true)])).toBe('😀[x] {e\u0301x}');
      expect(drawn('a😀b', [], chosen(1, 3))).toBe('a|😀|b');
    });

    it('a mark inside a selection stays marked', () => {
      expect(drawn('abcdef', [mark(2, 4)], chosen(1, 5))).toBe('a|b|[|cd|]|e|f');
    });

    it('a selection that ends inside a mark parts it without parting the mark', () => {
      expect(drawn('abcdef', [mark(1, 4, true)], chosen(2, 6))).toBe('a{b|cd|}|ef|');
      expect(drawn('abcdef', [mark(1, 4)], chosen(2, 3))).toBe('a[b|c|d]ef');
    });

    it('cuts by the language, the marks and the selection together', () => {
      const code = [run(0, 3), run(4, 8, 'tok-string tok-string2')];

      expect(drawn('let text!', [mark(2, 6)], chosen(5, 8), code)).toBe(
        '<keyword:le>[<keyword:t> <string tok-string2:t>|<string tok-string2:e>|]|<string tok-string2:xt>|!',
      );
    });
  });
});
