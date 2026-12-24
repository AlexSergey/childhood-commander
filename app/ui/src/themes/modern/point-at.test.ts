import { afterEach, describe, expect, it } from 'vitest';

import { pointAt } from './point-at';

// jsdom lays nothing out and finds no caret: both are given here, so what is held is how the two are used. Where a
// browser finds the caret is held by e2e/viewer-copy.spec.ts.
const boxed = <Drawn extends HTMLElement>(element: Drawn, box: DOMRect): Drawn => {
  element.getBoundingClientRect = (): DOMRect => box;

  return element;
};

/** A row 20 high, its number to 40 and its text, in runs, to 200. */
const rowOf = (index: number, runs: readonly string[]): HTMLElement => {
  const row = boxed(document.createElement('div'), new DOMRect(0, index * 20, 200, 20));
  const number = boxed(document.createElement('span'), new DOMRect(0, index * 20, 40, 20));
  const line = boxed(document.createElement('span'), new DOMRect(40, index * 20, 160, 20));

  row.className = 'mk-text-row';
  row.dataset.offset = String(index * 100);
  line.append(
    ...runs.map((run) => {
      const mark = document.createElement('mark');
      mark.textContent = run;

      return mark;
    }),
  );
  row.append(number, line);

  return row;
};

/** Three rows in a view that shows them down to 50. */
const shown = (rows: readonly HTMLElement[]): HTMLElement => {
  const element = boxed(document.createElement('div'), new DOMRect(0, 0, 190, 50));

  element.append(...rows);
  document.body.append(element);

  return element;
};

type Asked = readonly [number, number];

/** Has the caret found at `column` of `node`, by the way of WebKit; the places it was asked for. */
const caretIn = (node: Node | null | undefined, column: number): readonly Asked[] => {
  const asked: Asked[] = [];

  Object.assign(document, {
    caretRangeFromPoint: (x: number, y: number): null | Range => {
      asked.push([x, y]);
      if (node == null) {
        return null;
      }
      const range = document.createRange();
      range.setStart(node, column);

      return range;
    },
  });

  return asked;
};

const textIn = (row: HTMLElement | undefined, run: number): Node | null | undefined =>
  row?.lastElementChild?.children[run]?.firstChild;

describe('pointAt', () => {
  afterEach(() => {
    document.body.replaceChildren();
    Reflect.deleteProperty(document, 'caretRangeFromPoint');
    Reflect.deleteProperty(document, 'caretPositionFromPoint');
  });

  describe('negative cases', () => {
    it('is nowhere without rows', () => {
      expect(pointAt(shown([]), 50, 10)).toBeNull();
    });

    it('is the start of the row where no caret is found in its text', () => {
      const rows = [rowOf(0, ['one']), rowOf(1, [])];
      const element = shown(rows);

      caretIn(null, 0);
      expect(pointAt(element, 50, 30)).toEqual({ column: 0, offset: 100 });
      caretIn(textIn(rows[0], 0), 2);
      expect(pointAt(element, 50, 30)).toEqual({ column: 0, offset: 100 });
    });

    it('looks no further than the text that is seen of the row nearest to the point', () => {
      const rows = [rowOf(0, ['one']), rowOf(1, ['two']), rowOf(2, ['three'])];
      const element = shown(rows);
      const asked = caretIn(textIn(rows[2], 0), 1);

      expect(pointAt(element, 900, 900)).toEqual({ column: 1, offset: 200 });
      pointAt(element, -900, -900);

      // Past the number on the left, before the edge of the view on the right.
      expect(asked).toEqual([
        [189, 49],
        [41, 1],
      ]);
    });
  });

  describe('positive cases', () => {
    it('counts the units of every run before the caret', () => {
      const rows = [rowOf(0, ['a😀', 'e\u0301', 'end'])];
      const element = shown(rows);

      caretIn(textIn(rows[0], 2), 1);

      expect(pointAt(element, 90, 10)).toEqual({ column: 6, offset: 0 });
    });

    it('finds the caret by the way of the standard where it is the only one', () => {
      const rows = [rowOf(0, ['one'])];
      const element = shown(rows);

      Object.assign(document, {
        caretPositionFromPoint: () => ({ offset: 2, offsetNode: textIn(rows[0], 0) }),
      });

      expect(pointAt(element, 90, 10)).toEqual({ column: 2, offset: 0 });
    });
  });
});
