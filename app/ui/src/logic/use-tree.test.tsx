import { act, fireEvent, renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import type { FindState, TreeBody, TreeRow, ViewerRequest, ViewerView } from '../ipc/bindings.generated';

import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { snapshot, text, treeRow, treeView, viewerView } from '../test/fixtures';
import { createAskNumbers } from './ask-numbers';
import { useTree } from './use-tree';

type Model = NonNullable<Treed['model']>;
type Mounted = {
  readonly model: () => Model;
  readonly result: { readonly current: Treed };
  readonly show: (view: null | ViewerView, paused?: boolean) => void;
};
type Treed = ReturnType<typeof useTree>;

const ROOT = treeRow(0, { at: 1, children: 4, kind: 'object', of: 1, open: true, value: '' });
const LIST = treeRow(2, { children: 2, kind: 'array', value: '' });
const LAST = treeRow(6, { at: 4, children: 1, kind: 'object', value: '' });

/** The root, a text, a folded list of two, a text and a folded object of one. */
const FOLDED: readonly TreeRow[] = [ROOT, treeRow(1), LIST, treeRow(5, { at: 3 }), LAST];
/** The same with the list open. */
const OPEN: readonly TreeRow[] = [
  ROOT,
  treeRow(1),
  { ...LIST, open: true },
  treeRow(3, { at: 1, depth: 2, name: '0', of: 2, parent: 2 }),
  treeRow(4, { at: 2, depth: 2, name: '1', of: 2, parent: 2 }),
  treeRow(5, { at: 3 }),
  LAST,
];

const folded = (over: Partial<TreeBody> = {}): ViewerView => treeView({ rows: [...FOLDED], ...over });
const opened = (over: Partial<TreeBody> = {}): ViewerView => treeView({ folds: 1, rows: [...OPEN], ...over });

/** 256 texts of 10 000 nodes, from the one at `first`. */
const windowOf = (first: number, over: Partial<TreeBody> = {}): ViewerView =>
  treeView({ first, rows: Array.from({ length: 256 }, (_, index) => treeRow(first + index)), total: 10_000, ...over });

const mounted = (view: null | ViewerView = folded()): Mounted => {
  const store = storeWith({ ...snapshot, viewer: view });
  const numbers = createAskNumbers();
  const { rerender, result } = renderHook(
    (props: { readonly paused: boolean; readonly view: null | ViewerView }) =>
      useTree(props.view, props.paused, numbers),
    { initialProps: { paused: false, view }, wrapper: coreWrapper(store) },
  );

  return {
    model: (): Model => {
      if (result.current.model === null) {
        throw new Error('no tree');
      }

      return result.current.model;
    },
    result,
    show: (next, paused = false): void => {
      rerender({ paused, view: next });
    },
  };
};

const requests = (): readonly ViewerRequest[] =>
  calls().map(({ args }) => (args as { readonly request: ViewerRequest }).request);
const foldOf = (asked: number, node: number, open: boolean): object => ({
  asked,
  kind: 'fold',
  node,
  open,
  viewer: 1,
});
const press = (key: string, init: KeyboardEventInit = {}): boolean =>
  !fireEvent.keyDown(document.body, { key, ...init });
const flush = (): Promise<void> => act(() => Promise.resolve());
const accepts = (): void => {
  mockCore({ viewer: () => null });
};
const point = (model: Model, at: number): void => {
  act(() => {
    model.point(at);
  });
};
const foundAt = (offset: number): Pick<ViewerView, 'find'> => {
  const state: FindState = { column: 0, kind: 'found', offset, to: { column: 0, offset } };

  return { find: { query: { how: 'text', matchCase: false, text: 'x', wholeWords: false }, state } };
};

afterEach(() => {
  document.body.replaceChildren();
});

describe('useTree', () => {
  describe('negative cases', () => {
    it('is null without a tree', () => {
      expect(mounted(null).result.current.model).toBeNull();
      expect(mounted(viewerView).result.current.model).toBeNull();
      expect(mounted(viewerView).result.current.chosen()).toBeNull();
    });

    it('← on the root does nothing', async () => {
      accepts();
      const { model } = mounted(treeView({ rows: [{ ...ROOT, open: false }] }));

      expect(press('ArrowLeft')).toBe(true);
      await flush();

      expect([model().cursor, requests()]).toEqual([0, []]);
    });

    it('→ on a leaf does nothing', async () => {
      accepts();
      const { model } = mounted();
      point(model(), 1);

      expect(press('ArrowRight')).toBe(true);
      expect(press('Enter')).toBe(true);
      await flush();

      expect([model().cursor, requests(), model().rowAt(1)?.toggle]).toEqual([1, [], null]);
    });

    it('no key moves it while a sheet is over it, with a modifier, or in another mode', () => {
      const { model, show } = mounted();

      expect(press('ArrowDown', { metaKey: true })).toBe(false);
      expect(press('ArrowDown', { altKey: true })).toBe(false);
      expect(press('a')).toBe(false);
      show(folded(), true);
      expect(press('ArrowDown')).toBe(false);
      expect(model().cursor).toBe(0);
      show(viewerView);

      expect(press('ArrowDown')).toBe(false);
    });

    it('a cursor at an edge stays in the tree', () => {
      const { model } = mounted();

      press('ArrowUp');
      expect(model().cursor).toBe(0);
      press('End');
      press('ArrowDown');

      expect(model().cursor).toBe(4);
    });

    it('no row held from before a fold stays beside those after it', async () => {
      accepts();
      const { model, show } = mounted(windowOf(0));
      act(() => {
        model().showRows(90, 20);
      });

      show(treeView({ first: 100, folds: 1, rows: [treeRow(5_000), treeRow(5_001)], total: 10_002 }));
      await flush();

      expect([90, 99, 100, 101, 102].map((at) => model().rowAt(at)?.node ?? null)).toEqual([
        null,
        null,
        5_000,
        5_001,
        null,
      ]);
    });

    it('nothing is copied after a fold until the row under the cursor is there', async () => {
      accepts();
      const { model, result, show } = mounted(windowOf(0));
      point(model(), 95);
      expect(result.current.chosen()).toEqual({ kind: 'node', node: 95 });

      show(treeView({ first: 100, folds: 1, rows: [treeRow(5_000), treeRow(5_001)], total: 10_002 }));
      expect([model().cursor, result.current.chosen()]).toEqual([95, null]);
      show(treeView({ first: 95, folds: 1, rows: [treeRow(4_000)], total: 10_002 }));
      await flush();

      expect(result.current.chosen()).toEqual({ kind: 'node', node: 4_000 });
    });

    it('a node beyond the rows that came is not taken for the last of them', async () => {
      accepts();
      const { model, result, show } = mounted(windowOf(0));
      point(model(), 95);

      show(treeView({ folds: 1, rows: Array.from({ length: 50 }, (_, node) => treeRow(node)), total: 10_002 }));
      await flush();

      expect([model().cursor, result.current.chosen()]).toEqual([95, null]);
    });

    it('a second → before the branch is open goes to no other row', async () => {
      accepts();
      const { model, show } = mounted();
      point(model(), 2);

      press('ArrowRight');
      press('ArrowRight');
      await flush();
      show(opened({ answers: 1 }));

      expect([model().cursor, requests()]).toEqual([2, [foldOf(1, 2, true)]]);
    });

    it('a fold that is refused leaves the branch as it is', async () => {
      mockCore({ viewer: () => refuse('unknown-zone', text('core.error.unknown-zone')) });
      const { model } = mounted();
      point(model(), 2);
      press('Enter');
      await flush();
      accepts();

      press('Enter');
      await flush();

      expect(requests().at(-1)).toEqual(foldOf(2, 2, true));
    });

    it('a place found that the user left since is not gone to', async () => {
      accepts();
      const { model, result, show } = mounted(windowOf(0));
      act(() => {
        model().showRows(0, 20);
      });
      const { asked } = result.current.beginFind(true);
      press('ArrowDown');

      show({ ...windowOf(4_904, { answers: asked, gone: asked }), ...foundAt(5_000) });
      await flush();

      expect(model().cursor).toBe(1);
    });
  });

  describe('positive cases', () => {
    it('draws an element, an attribute, a text and a comment of XML each by its own marks', () => {
      const element = treeRow(0, { children: 3, kind: 'element', name: 'feed', open: true, value: '' });
      const rows = [
        element,
        treeRow(1, { kind: 'attribute', name: 'lang', value: 'en' }),
        treeRow(2, { children: 2, kind: 'element', name: 'a:entry', value: '' }),
        treeRow(3, { kind: 'element', name: 'br', value: '' }),
        treeRow(4, { name: null, value: 'two\nlines' }),
        treeRow(5, { kind: 'comment', name: null, value: 'news' }),
      ];
      const { model } = mounted(treeView({ rows }));

      expect(
        rows.map((_, at) => {
          const row = model().rowAt(at);

          return [row?.name, row?.joint, row?.value];
        }),
      ).toEqual([
        ['<feed>', ' ', ''],
        ['lang', '=', '"en"'],
        ['<a:entry>', ' ', '(2)'],
        ['<br>', ' ', ''],
        [null, ': ', '"two␊lines"'],
        [null, ': ', '<!-- news -->'],
      ]);
    });

    it('draws a text in its quotes, a folded branch by its children and the rest as it is written', () => {
      const rows = [
        { ...ROOT, open: true },
        treeRow(1, { value: 'a\nb' }),
        LIST,
        LAST,
        treeRow(7, { kind: 'number', value: '1.0' }),
        treeRow(8, { children: 0, kind: 'object', value: '' }),
        treeRow(9, { children: 0, kind: 'array', value: '' }),
      ];
      const { model } = mounted(treeView({ rows }));

      expect(rows.map((_, at) => model().rowAt(at)?.value)).toEqual(['', '"a␊b"', '[2]', '{1}', '1.0', '{}', '[]']);
      expect(model().rowAt(2)).toMatchObject({ at: 2, children: 2, depth: 1, name: 'name 2', node: 2, of: 4 });
    });

    it('→ opens a folded branch, then goes to its first child', async () => {
      accepts();
      const { model, show } = mounted();
      point(model(), 2);

      press('ArrowRight');
      await flush();
      expect(requests()).toEqual([foldOf(1, 2, true)]);
      show(opened({ answers: 1 }));
      expect(model().cursor).toBe(2);
      press('ArrowRight');

      expect(model().cursor).toBe(3);
    });

    it('← goes to the parent, then folds it', async () => {
      accepts();
      const { model } = mounted(opened());
      point(model(), 4);

      press('ArrowLeft');
      expect(model().cursor).toBe(2);
      press('ArrowLeft');
      await flush();

      expect(requests()).toEqual([foldOf(1, 2, false)]);
    });

    it('Enter turns a branch, and back before the core has answered', async () => {
      accepts();
      const { model } = mounted();
      point(model(), 2);

      press('Enter');
      press('Enter');
      await flush();

      expect(requests()).toEqual([foldOf(1, 2, true), foldOf(2, 2, false)]);
    });

    it('↑ ↓, a page, Home and End move the cursor', () => {
      const { model } = mounted(windowOf(0));
      act(() => {
        model().showRows(0, 20);
      });
      const after = (key: string): number => {
        press(key);

        return model().cursor;
      };

      expect(['ArrowDown', 'PageDown', 'ArrowUp', 'PageUp', 'End', 'Home'].map(after)).toEqual([
        1, 20, 19, 0, 9_999, 0,
      ]);
    });

    it('a press on the sign of a branch chooses it and turns it', async () => {
      accepts();
      const { model, result } = mounted(opened());

      act(() => {
        model().rowAt(2)?.toggle?.();
      });
      await flush();

      expect([model().cursor, requests()]).toEqual([2, [foldOf(1, 2, false)]]);
      expect(result.current.chosen()).toEqual({ kind: 'node', node: 2 });
    });

    it('the cursor stays on its node when a branch above it opens', () => {
      const { model, result, show } = mounted();
      point(model(), 3);

      show(opened());

      expect([model().cursor, result.current.chosen()]).toEqual([5, { kind: 'node', node: 5 }]);
    });

    it('the cursor of a node that is folded away goes to the branch', () => {
      const { model, result, show } = mounted(opened());
      point(model(), 4);

      show(folded({ folds: 2 }));

      expect([model().cursor, result.current.chosen()]).toEqual([2, { kind: 'node', node: 2 }]);
    });

    it('what was found is gone to, in a branch that was folded too', () => {
      accepts();
      const { model, result, show } = mounted();
      act(() => {
        model().showRows(0, 5);
      });
      const { asked } = result.current.beginFind(true);

      show({ ...opened({ answers: asked, gone: asked }), ...foundAt(4) });

      expect([model().cursor, result.current.chosen()]).toEqual([4, { kind: 'node', node: 4 }]);
    });

    it('the place and the cursor are kept in another mode', () => {
      const { model, show } = mounted(windowOf(0));
      act(() => {
        model().showRows(40, 20);
      });
      point(model(), 45);
      show(viewerView);

      show(windowOf(0));

      expect([model().cursor, model().top]).toEqual([45, 40]);
    });
  });
});
