import { fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { TreeModel, TreeRowModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { withLayout } from '../../test/layout';
import { plainKit } from '../../test/plain-kit';
import { Tree } from './tree';

const KITS = [
  ['modern', Tree],
  ['plain', plainKit.Tree],
] as const;

const rowOf = (at: number, over: Partial<TreeRowModel> = {}): TreeRowModel => ({
  at,
  children: 0,
  depth: 1,
  joint: ': ',
  kind: 'text',
  marked: false,
  name: `name ${String(at)}`,
  node: at,
  of: 9,
  open: false,
  toggle: null,
  value: `"value ${String(at)}"`,
  ...over,
});

/** The rows of an XML file as they are drawn: an element, its attribute, a text and a comment beside the root. */
const XML: readonly TreeRowModel[] = [
  rowOf(0, { depth: 0, joint: ' ', kind: 'element', name: '<feed>', toggle: vi.fn(), value: '(2)' }),
  rowOf(1, { joint: '=', kind: 'attribute', name: 'lang', value: '"en"' }),
  rowOf(2, { name: null, value: '"One"' }),
  rowOf(3, { depth: 0, kind: 'comment', name: null, value: '<!-- news -->' }),
];

const modelOf = (over: Partial<TreeModel> = {}): TreeModel => ({
  all: false,
  cursor: 0,
  label: 'Tree of a.json',
  moves: 1,
  point: vi.fn(),
  rowAt: (at) => rowOf(at),
  said: null,
  showRows: vi.fn(),
  top: 0,
  total: 3,
  ...over,
});

const drawn = (model: TreeModel): { readonly draw: (next: TreeModel) => void } => {
  const { rerender } = render(<Tree model={model} />, {
    wrapper: ({ children }) => (
      <I18nProvider core={dictionary} locale="en">
        {children}
      </I18nProvider>
    ),
  });

  return {
    draw: (next): void => {
      rerender(<Tree model={next} />);
    },
  };
};

const tree = (): HTMLElement => screen.getByRole('tree', { name: 'Tree of a.json' });
const items = (): readonly HTMLElement[] => within(tree()).getAllByRole('treeitem');
const item = (at: number): HTMLElement => {
  const found = items()[at];

  if (found === undefined) {
    throw new Error('no such row');
  }

  return found;
};

describe('Tree', () => {
  let restore = (): void => undefined;

  beforeEach(() => {
    // Ten rows.
    restore = withLayout({ height: 240, width: 400 });
  });

  afterEach(() => {
    restore();
  });

  describe('negative cases', () => {
    it.each(KITS)('a comment with markup is drawn as text, by the %s kit', (_, Kit) => {
      const markup = '<!--<img src=x onerror=alert(1)>-->';
      const row = rowOf(0, { depth: 0, kind: 'comment', name: null, value: markup });

      render(<Kit model={modelOf({ rowAt: () => row, total: 1 })} />, {
        wrapper: ({ children }) => (
          <I18nProvider core={dictionary} locale="en">
            {children}
          </I18nProvider>
        ),
      });

      expect(item(0).textContent).toBe(markup);
      expect(screen.queryByRole('img')).not.toBeInTheDocument();
    });

    it('a value with markup is drawn as text', () => {
      const markup = '<img src=x onerror=alert(1)>';

      drawn(modelOf({ rowAt: (at) => rowOf(at, { name: markup, value: markup }), total: 1 }));

      expect(item(0)).toHaveTextContent(`${markup}: ${markup}`);
      expect(screen.queryByRole('img')).not.toBeInTheDocument();
    });

    it('draws only the rows in view, and a few about them', () => {
      const model = modelOf({ total: 1_000_000 });
      drawn(model);

      expect(items()).toHaveLength(18);
      expect(model.showRows).toHaveBeenLastCalledWith(0, 10);
      tree().scrollTop = 24 * 500_000;
      fireEvent.scroll(tree());

      expect(items()).toHaveLength(26);
      expect(item(8)).toHaveTextContent('name 500000: "value 500000"');
      expect(model.showRows).toHaveBeenLastCalledWith(500_000, 10);
    });

    it('more rows than a sheet holds stay where they are as their number changes', () => {
      const { draw } = drawn(modelOf({ total: 2_000_000 }));
      tree().scrollTop = 20_000_000;
      fireEvent.scroll(tree());
      const [before, shown] = [item(8).textContent, vi.fn()];

      draw(modelOf({ showRows: shown, total: 1_500_000 }));

      expect(item(8).textContent).toBe(before);
      expect(Number.parseFloat(item(8).style.top)).toBeCloseTo(tree().scrollTop, -2);
    });

    it('a scroll that is not told yet is not undone as the rows change', () => {
      const { draw } = drawn(modelOf({ total: 1_000 }));

      tree().scrollTop = 2_400;
      draw(modelOf({ total: 900 }));

      expect(tree().scrollTop).toBe(2_400);
    });

    it('a row that is not held yet is an empty one', () => {
      drawn(modelOf({ rowAt: () => null }));

      expect(items().map(({ textContent }) => textContent)).toEqual(['', '', '']);
      expect(item(0)).not.toHaveAttribute('aria-expanded');
    });

    it('names no row with the cursor while it is out of view', () => {
      drawn(modelOf({ cursor: 500, total: 1_000 }));

      expect(tree()).not.toHaveAttribute('aria-activedescendant');
    });

    it('a deep row moves in no further than one of 40 levels', () => {
      const depths = [39, 40, 512];
      drawn(modelOf({ rowAt: (at) => rowOf(at, { depth: depths[at] ?? 0 }) }));
      const [less, most, deep] = items().map(({ style }) => Number.parseInt(style.paddingInlineStart, 10));

      expect(less).toBeLessThan(most ?? 0);
      expect(deep).toBe(most);
      expect(item(2)).toHaveAttribute('aria-level', '513');
    });

    it('a press with another button of the mouse chooses nothing', () => {
      const model = modelOf();
      drawn(model);

      fireEvent.mouseDown(item(1), { button: 2 });

      expect(model.point).not.toHaveBeenCalled();
    });
  });

  describe('positive cases', () => {
    it.each(KITS)('tells an element, an attribute and a comment apart by their marks, by the %s kit', (_, Kit) => {
      render(<Kit model={modelOf({ rowAt: (at) => XML[at] ?? null, total: XML.length })} />, {
        wrapper: ({ children }) => (
          <I18nProvider core={dictionary} locale="en">
            {children}
          </I18nProvider>
        ),
      });

      expect(items().map(({ textContent }) => textContent)).toEqual([
        '<feed> (2)',
        'lang="en"',
        '"One"',
        '<!-- news -->',
      ]);
    });

    it('a comment beside the root has no name, and none is read for it', () => {
      drawn(modelOf({ rowAt: (at) => XML[at] ?? null, total: XML.length }));

      expect(items().map((each) => each.getAttribute('aria-label'))).toEqual([
        '<feed> (2)',
        'lang="en"',
        '"One"',
        '<!-- news -->',
      ]);
    });

    it('says the level, the place and whether a branch is open', () => {
      const rows = [
        rowOf(0, { at: 1, children: 2, depth: 0, name: null, of: 1, open: true, toggle: vi.fn(), value: '' }),
        rowOf(1, { children: 3, kind: 'object', of: 2, toggle: vi.fn(), value: '{3}' }),
        rowOf(2, { of: 2 }),
      ];
      drawn(modelOf({ cursor: 1, rowAt: (at) => rows[at] ?? null }));

      const said = ['aria-level', 'aria-posinset', 'aria-setsize', 'aria-expanded', 'aria-selected'];
      expect(items().map((each) => said.map((name) => each.getAttribute(name)))).toEqual([
        ['1', '1', '1', 'true', 'false'],
        ['2', '1', '2', 'false', 'true'],
        ['2', '2', '2', null, 'false'],
      ]);
      expect(items().map((each) => each.getAttribute('aria-label'))).toEqual([
        'Tree of a.json',
        'name 1: {3}',
        'name 2: "value 2"',
      ]);
      expect(item(1)).toHaveTextContent('name 1: {3}');
      expect(tree()).toHaveAttribute('aria-activedescendant', item(1).id);
      expect(tree()).toHaveAttribute('tabindex', '0');
    });

    it('a press on a row chooses it, one on its sign turns it', () => {
      const toggle = vi.fn();
      const model = modelOf({ rowAt: (at) => rowOf(at, { children: 1, open: at === 2, toggle }) });
      drawn(model);

      fireEvent.mouseDown(item(1));
      expect(model.point).toHaveBeenCalledWith(1);
      expect(toggle).not.toHaveBeenCalled();
      fireEvent.mouseDown(within(item(1)).getByTitle('Expand'));
      fireEvent.mouseDown(within(item(2)).getByTitle('Collapse'));

      expect(toggle).toHaveBeenCalledTimes(2);
      expect(model.point).toHaveBeenCalledTimes(1);
    });

    it('begins at the row at the top, and brings the cursor into sight as it moves', () => {
      const { draw } = drawn(modelOf({ cursor: 105, top: 100, total: 1_000 }));
      expect(tree().scrollTop).toBe(2_400);

      draw(modelOf({ cursor: 300, moves: 2, top: 100, total: 1_000 }));

      expect(tree().scrollTop).toBe(301 * 24 - 240);
    });

    it('marks what was found, and says what came of a copy', () => {
      drawn(modelOf({ all: true, rowAt: (at) => rowOf(at, { marked: at === 1 }), said: 'Copied' }));

      expect(items().map((each) => each.hasAttribute('data-marked'))).toEqual([false, true, false]);
      expect(items().every((each) => each.getAttribute('aria-selected') === 'true')).toBe(true);
      expect(screen.getByText('Copied')).toHaveAttribute('aria-live', 'polite');
    });
  });
});
