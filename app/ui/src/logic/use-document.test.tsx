import { act, renderHook } from '@testing-library/react';
import { StrictMode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Block, OutlineItem, ViewerView } from '../ipc/bindings.generated';

import { markdownView, viewerView } from '../test/fixtures';
import { playWorkers } from '../test/played-worker';
import { askOutline } from './outline-acts';
import { useDocument } from './use-document';

const BLOCKS: readonly Block[] = [
  { anchor: 'one', inlines: [{ kind: 'text', text: 'One' }], kind: 'heading', level: 1 },
  { kind: 'code', language: 'rust', text: 'let a' },
];
const OUTLINE: OutlineItem[] = [
  { block: 0, level: 1, text: 'One' },
  { block: 1, level: 2, text: 'Two' },
];

type Model = NonNullable<ReturnType<typeof useDocument>>;

const viewOf = (read = 1): ViewerView => markdownView(BLOCKS, { outline: OUTLINE }, read);

const mounted = (
  view: null | ViewerView = viewOf(),
): {
  readonly model: () => Model;
  readonly now: () => Model | null;
  readonly show: (view: null | ViewerView) => void;
} => {
  const { rerender, result } = renderHook((shown: null | ViewerView) => useDocument(shown, true), {
    initialProps: view,
    wrapper: StrictMode,
  });

  return {
    model: (): Model => {
      if (result.current === null) {
        throw new Error('no document');
      }

      return result.current;
    },
    now: () => result.current,
    show: rerender,
  };
};

const turn = (): void => {
  act(() => {
    askOutline('turn');
  });
};

afterEach(() => {
  vi.unstubAllGlobals();
});

/** Goes to `anchor`; the block that is then gone to, once. */
const goneTo = (model: () => Model, anchor: string): null | number => {
  act(() => {
    model().goTo?.(anchor);
  });
  const { target } = model();

  return target?.take() === true ? target.block : null;
};

describe('useDocument', () => {
  describe('negative cases', () => {
    it('an anchor that no heading has goes nowhere', () => {
      const { model } = mounted();

      expect(goneTo(model, 'three')).toBeNull();
      expect(goneTo(model, 'One')).toBeNull();
    });

    it('the place in a file that no way leads back to is forgotten', () => {
      const { model, show } = mounted();
      model().place.keep({ drawn: 4, top: 900 });
      show({ ...viewOf(), canGoBack: true, origin: 2, viewer: 2 });
      model().place.keep({ drawn: 2, top: 50 });

      // Back, and on again by the same link: another opening of that file.
      show({ ...viewOf(), origin: 1, viewer: 3 });
      show({ ...viewOf(), canGoBack: true, origin: 4, viewer: 4 });
      expect(model().place.now()).toEqual({ drawn: 0, top: 0 });
      // Another file, opened from the panel.
      show({ ...viewOf(), origin: 5, viewer: 5 });
      show({ ...viewOf(), origin: 1, viewer: 6 });

      expect(model().place.now()).toEqual({ drawn: 0, top: 0 });
    });

    it('is null for no file and for another mode', () => {
      expect(mounted(null).now()).toBeNull();
      expect(mounted(viewerView).now()).toBeNull();
    });

    it('the document of a closed viewer is let go', () => {
      const { model, now, show } = mounted();
      const before = model().document;

      show(null);
      expect(now()).toBeNull();
      // The same number again, which never comes: only what was kept could be the document of before.
      show(viewOf());

      expect(model().document).not.toBe(before);
    });

    it('a document without headings has no outline to show', () => {
      const { model } = mounted(markdownView(BLOCKS));

      turn();

      expect(model().outline).toBeNull();
    });

    it('nothing is parsed once another mode is shown', async () => {
      const workers = playWorkers();
      const { model, show } = mounted();
      const [, block] = model().document.blocks;
      if (block?.kind === 'code') {
        model().colours.ask(block);
      }
      await act(async () => {
        await Promise.resolve();
      });
      expect(workers.map((worker) => worker.isEnded())).toEqual([false]);

      show(viewerView);

      expect(workers.map((worker) => worker.isEnded())).toEqual([true]);
    });

    it('a heading gone to is of its document: the one read after it goes nowhere', () => {
      const { model, show } = mounted();
      turn();
      act(() => {
        model().outline?.[1]?.go();
      });
      expect(model().target?.block).toBe(1);

      show(viewOf(2));

      expect(model().target).toBeNull();
    });

    it('a heading is gone to once: not again after another mode', () => {
      const { model, show } = mounted();
      turn();
      act(() => {
        model().outline?.[1]?.go();
      });
      expect(model().target?.take()).toBe(true);

      show(viewerView);
      show(viewOf());

      expect(model().target?.take() ?? false).toBe(false);
    });

    it('only an outline that is seen is there to be hidden', () => {
      const { model, show } = mounted();
      const hide = (): boolean => {
        let isHidden = false;
        act(() => {
          isHidden = askOutline('hide');
        });

        return isHidden;
      };

      expect(hide()).toBe(false);
      turn();
      show(viewerView);
      expect(hide()).toBe(false);
      show(viewOf());

      expect(model().outline).not.toBeNull();
      expect(hide()).toBe(true);
      expect(model().outline).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('each view brings a copy of the document, of which the first is kept until it is read again', () => {
      const { model, show } = mounted();
      const { document } = model();

      show(viewOf());
      expect(model().document).toBe(document);
      show(viewerView);
      show(viewOf());
      expect(model().document).toBe(document);
      show(viewOf(2));

      expect(model().document).not.toBe(document);
    });

    it('the place is kept over the modes and a reload, and is new for another file', () => {
      const { model, show } = mounted();
      model().place.keep({ drawn: 4, top: 900 });

      show(viewerView);
      show(viewOf(2));
      expect(model().place.now()).toEqual({ drawn: 4, top: 900 });
      show({ ...viewOf(3), origin: 2, viewer: 2 });

      expect(model().place.now()).toEqual({ drawn: 0, top: 0 });
    });

    it('back in a file its place is the one it was left at', () => {
      const { model, show } = mounted();
      model().place.keep({ drawn: 4, top: 900 });
      show({ ...viewOf(), body: { kind: 'opening' }, canGoBack: true, origin: 2, viewer: 2 });
      show({ ...viewOf(), canGoBack: true, origin: 2, viewer: 2 });
      expect(model().place.now()).toEqual({ drawn: 0, top: 0 });

      show({ ...viewOf(), body: { kind: 'opening' }, viewer: 3 });
      show({ ...viewOf(), viewer: 3 });

      expect(model().place.now()).toEqual({ drawn: 4, top: 900 });
    });

    it('goes to the heading of an anchor, each time it is asked for', () => {
      const { model } = mounted();

      expect([goneTo(model, 'one'), goneTo(model, 'one')]).toEqual([0, 0]);
    });

    it('goes to the block that holds a heading, however deep, and to the start by no name', () => {
      const deep: Block = { anchor: 'deep', inlines: [], kind: 'heading', level: 3 };
      const quote: Block = { blocks: [deep], kind: 'quote' };
      const list: Block = { items: [{ blocks: [quote], task: null }], kind: 'list', start: null };
      const details: Block = { blocks: [list], kind: 'details', summary: [] };
      const { model } = mounted(markdownView([...BLOCKS, { blocks: [details], kind: 'footnote', label: '1' }]));

      expect([goneTo(model, 'deep'), goneTo(model, '')]).toEqual([2, 0]);
    });

    it('the outline is turned, and closes once a heading was gone to', () => {
      const { model } = mounted();
      turn();
      expect(model().outline).toMatchObject([
        { level: 1, text: 'One' },
        { level: 2, text: 'Two' },
      ]);
      turn();
      expect(model().outline).toBeNull();

      turn();
      act(() => {
        model().outline?.[1]?.go();
      });
      const first = model().target;
      expect([model().outline, first?.block, first?.take()]).toEqual([null, 1, true]);
      turn();
      act(() => {
        model().outline?.[1]?.go();
      });

      expect(model().target).not.toBe(first);
      expect([model().target?.block, model().target?.take()]).toEqual([1, true]);
    });
  });
});
