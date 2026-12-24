import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ViewerView } from '../ipc/bindings.generated';
import type { DocumentModel, ViewerModel } from './models';

import { calls, mockCore, refuse } from '../ipc/mock';
import { type CoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import {
  hexBody,
  hexRows,
  htmlView,
  markdownView,
  pictureView,
  snapshot,
  tableRows,
  tableView,
  text,
  textBody,
  treeRow,
  treeView,
  viewerView,
} from '../test/fixtures';
import { useViewer } from './use-viewer';
import { viewerDeed } from './viewer-command';

const MARKDOWN: ViewerView = {
  ...viewerView,
  mode: 'info',
  modes: ['markdown', 'text', 'info'],
  notes: [text('core.viewer.note.changed')],
};

type Mounted = {
  readonly model: () => ViewerModel;
  readonly result: { readonly current: null | ViewerModel };
  readonly store: CoreStore;
};

const mounted = (view: null | ViewerView): Mounted => {
  const store = storeWith({ ...snapshot, viewer: view });
  const { result } = renderHook(() => useViewer({ paused: false }), { wrapper: coreWrapper(store) });

  return {
    model: (): ViewerModel => {
      if (result.current === null) {
        throw new Error('no viewer');
      }

      return result.current;
    },
    result,
    store,
  };
};

const sent = (): readonly unknown[] => calls().map(({ args, command }) => ({ args, command }));

const LINKING = markdownView([{ inlines: [{ here: null, inlines: [], kind: 'link', link: 0 }], kind: 'paragraph' }]);

const documentOf = (model: ViewerModel): DocumentModel => {
  if (model.body.kind !== 'markdown') {
    throw new Error('no document');
  }

  return model.body.document;
};

describe('useViewer', () => {
  describe('negative cases', () => {
    it('without a way back there is nothing to go back by', () => {
      expect(mounted(MARKDOWN).model().back).toBeNull();
    });

    it('a link is not followed twice while the core has yet to answer', async () => {
      let answer: (value: null) => void = () => undefined;
      mockCore({
        viewer: () =>
          new Promise<null>((resolve) => {
            answer = resolve;
          }),
      });
      const { model } = mounted(LINKING);
      const follow = (): void => {
        act(() => {
          documentOf(model()).follow?.(0);
        });
      };

      follow();
      follow();
      expect(sent()).toHaveLength(1);
      await act(async () => {
        answer(null);
        await Promise.resolve();
      });
      follow();

      expect(sent()).toEqual(
        Array.from({ length: 2 }, () => ({
          args: { request: { kind: 'follow', link: 0, viewer: 1 } },
          command: 'viewer',
        })),
      );
    });

    it('a link that is refused is followed again', async () => {
      mockCore({ viewer: () => refuse('unknown-viewer', text('core.error.unknown-viewer')) });
      const { model, store } = mounted(LINKING);

      for (const times of [1, 2]) {
        act(() => {
          documentOf(model()).follow?.(0);
        });
        await waitFor(() => {
          expect(store.getState().notice).not.toBeNull();
        });
        expect(sent()).toHaveLength(times);
      }
    });

    it('is null while nothing is open', () => {
      expect(mounted(null).result.current).toBeNull();
    });

    it("a refused request shows the core's notice", async () => {
      mockCore({ viewer: () => refuse('unknown-viewer', text('core.error.unknown-viewer')) });
      const { model, store } = mounted(MARKDOWN);

      act(() => {
        model().close();
      });

      await waitFor(() => {
        expect(store.getState().notice).toEqual(text('core.error.unknown-viewer'));
      });
    });

    it('the next picture is not loaded before the one shown is drawn or failed', () => {
      const made: HTMLImageElement[] = [];
      vi.stubGlobal(
        'Image',
        vi.fn(function image() {
          const element = document.createElement('img');

          element.decode = (): Promise<void> => Promise.resolve();
          made.push(element);

          return element;
        }),
      );
      const address = 'view://localhost/t/f/2.png';
      const view = pictureView(1, 3);
      const body = { ...view.body, next: address } as ViewerView['body'];
      const { model } = mounted({ ...view, body });
      expect(made).toEqual([]);

      act(() => {
        const shown = model().body;

        if (shown.kind === 'image') {
          shown.picture.onFailed();
        }
      });
      vi.unstubAllGlobals();

      expect(made.map((image) => image.getAttribute('src'))).toEqual([address]);
    });

    it('the tab of the mode shown asks for nothing', () => {
      mockCore({ viewer: () => null });
      const { model } = mounted(MARKDOWN);

      act(() => {
        model()
          .tabs.find((tab) => tab.selected)
          ?.select();
      });

      expect(sent()).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('goes back by the way that links led', () => {
      mockCore({ viewer: () => null });
      const { model } = mounted({ ...MARKDOWN, canGoBack: true, viewer: 7 });

      act(() => {
        model().back?.();
      });

      expect(sent()).toEqual([{ args: { request: { kind: 'back', viewer: 7 } }, command: 'viewer' }]);
    });

    it('a text has its rows and the name of the file', () => {
      const body = textBody({ rows: [{ end: 3, line: 1, marks: [], offset: 0, start: null, text: 'hi' }], size: 3 });

      const shown = mounted({ ...viewerView, body, mode: 'text' }).model().body;

      expect(shown).toMatchObject({
        kind: 'text',
        rows: {
          foot: { encoding: { value: 'UTF-8' } },
          label: 'a.txt',
          rows: [{ code: [], line: 1, marks: [], offset: 0, text: 'hi' }],
          wrapped: true,
        },
      });
    });

    it('bytes have their rows, the name of the file and what came of a copy', () => {
      const body = hexBody({ rows: hexRows(0, 1), size: 16 });
      const said = text('core.viewer.copied');

      const shown = mounted({ ...viewerView, body, mode: 'hex', said }).model().body;

      expect(shown).toMatchObject({
        kind: 'hex',
        rows: {
          digits: 8,
          label: 'a.txt',
          pane: 'bytes',
          rows: [{ bytes: body.rows[0]?.bytes, marks: [], offset: 0, selected: null, text: 'ABCDEFGHIJKLMNOP' }],
          said: expect.any(String) as string,
        },
      });
    });

    it('a table has its columns, its rows, the name of the file and what came of a copy', () => {
      const view = tableView({ rows: tableRows(0, 2), sort: { column: 1, descending: true } });

      const shown = mounted({ ...view, said: text('core.viewer.copied') }).model().body;

      expect(shown).toMatchObject({
        kind: 'table',
        table: {
          all: false,
          columns: [
            { name: 'Name', numeric: false, sort: null, width: 12 },
            { name: 'Price', numeric: true, sort: 'descending', width: 6 },
          ],
          cursor: { at: 0, column: 0 },
          label: 'Table of prices.csv',
          said: expect.any(String) as string,
          total: 2,
        },
      });
      expect(shown.kind === 'table' ? shown.table.rowAt(1) : null).toEqual({
        cells: ['name 1', '1'],
        marked: false,
        number: 2,
      });
    });

    it('a tree has its rows, the name of the file and what came of a copy', () => {
      const view = treeView({ rows: [treeRow(0, { children: 1, kind: 'object', open: true, value: '' }), treeRow(1)] });

      const shown = mounted({ ...view, said: text('core.viewer.copied') }).model().body;

      expect(shown).toMatchObject({
        kind: 'tree',
        tree: { all: false, cursor: 0, label: 'Tree of thing.json', said: expect.any(String) as string, total: 2 },
      });
      expect(shown.kind === 'tree' ? shown.tree.rowAt(1) : null).toMatchObject({ name: 'name 1', value: '"value 1"' });
    });

    it('a document has its blocks, the name of the file and what came of a copy', () => {
      const view = markdownView([{ kind: 'rule' }]);

      const shown = mounted({ ...view, said: text('core.viewer.copied') }).model().body;

      expect(shown).toMatchObject({
        document: {
          all: false,
          document: { blocks: [{ kind: 'rule' }] },
          name: 'readme.md',
          outline: null,
          said: expect.any(String) as string,
        },
        kind: 'markdown',
      });
    });

    it('words the facts, the notes and the modes', () => {
      const { model } = mounted(MARKDOWN);

      expect(model().name).toBe('a.txt');
      expect(model().viewer).toBe(1);
      expect(model().facts).toEqual([
        { label: 'Name', value: 'a.txt' },
        { label: 'Kind', value: 'Text' },
      ]);
      expect(model().notes).toEqual(['The file changed and was read again.']);
      expect(model().tabs.map(({ label, mode, selected }) => ({ label, mode, selected }))).toEqual([
        { label: 'Document', mode: 'markdown', selected: false },
        { label: 'Text', mode: 'text', selected: false },
        { label: 'Info', mode: 'info', selected: true },
      ]);
    });

    it('words why a file failed', () => {
      const { model } = mounted({
        ...viewerView,
        body: { kind: 'failed', reason: text('core.viewer.failed.gone') },
      });

      expect(model().body).toEqual({ kind: 'failed', reason: 'The file is no longer there.' });
    });

    it('says the file is being read', () => {
      expect(mounted({ ...viewerView, body: { kind: 'opening' }, facts: [] }).model().body).toEqual({
        kind: 'opening',
      });
    });

    it('the info has the preview the core gave, and none until it did', () => {
      const address = 'view://localhost/t/p/0';
      const info = (preview: null | string): ViewerView => ({
        ...viewerView,
        body: { kind: 'info', preview, quickLook: false },
      });

      expect(mounted(info(null)).model().body).toEqual({ kind: 'info', preview: null, quickLook: null });
      expect(mounted(info(address)).model().body).toEqual({ kind: 'info', preview: address, quickLook: null });
    });

    it('the info opens the Quick Look panel where the core says it may', () => {
      mockCore({ viewer: () => null });
      const { body } = mounted(viewerView).model();

      act(() => {
        if (body.kind === 'info') {
          body.quickLook?.();
        }
      });

      expect(sent()).toEqual([{ args: { request: { kind: 'quick-look', viewer: 1 } }, command: 'viewer' }]);
    });

    it('what came of a press is said once: by the rows, or by the viewer where the body has no line for it', () => {
      const said = text('core.viewer.failed.gone');
      const words = 'The file is no longer there.';

      expect(mounted({ ...viewerView, said }).model().said).toBe(words);
      expect(mounted({ ...pictureView(1, 3), said }).model().said).toBe(words);
      expect(mounted({ ...htmlView, said }).model().said).toBe(words);
      for (const view of [
        tableView(),
        treeView(),
        markdownView([]),
        { ...viewerView, body: hexBody() },
        { ...viewerView, body: textBody() },
      ]) {
        expect(mounted({ ...view, said }).model().said).toBeNull();
      }
    });

    it('a page has the address the core gave and the name of the file', () => {
      expect(mounted(htmlView).model().body).toEqual({
        kind: 'html',
        page: { address: 'view://localhost/t/f/index.html', quick: false, title: 'index.html' },
      });
    });

    it('words a picture by its name, at the address the core gave', () => {
      const body = { address: 'view://localhost/t/f/a.png', height: 2, kind: 'image', next: null, width: 3 } as const;
      const { model } = mounted({ ...viewerView, body, mode: 'image', modes: ['image', 'info'] });

      expect(model().body).toMatchObject({
        kind: 'image',
        picture: { address: body.address, failed: false, label: 'Picture: a.txt', reading: false },
      });
    });

    it('says the place among the pictures, and that it is selected', () => {
      expect(mounted(MARKDOWN).model().place).toBeNull();
      expect(mounted(pictureView(2, 7)).model().place).toEqual({ at: '2 of 7', marked: null });

      const marked = mounted({ ...pictureView(2, 7), browse: { at: 2, marked: true, of: 7 } });

      expect(marked.model().place).toEqual({ at: '2 of 7', marked: 'Selected' });
    });

    it('a slideshow is there while it runs, and a tab stops it', () => {
      mockCore({ viewer: () => null });
      const { model } = mounted(pictureView(1, 3));
      const start = (): void => {
        act(() => {
          void viewerDeed('slideshow', pictureView(1, 3), true)?.();
        });
      };
      expect(model().slideshow).toBeNull();

      start();
      act(() => {
        model().slideshow?.stop();
      });
      expect(model().slideshow).toBeNull();
      start();
      expect(model().slideshow).not.toBeNull();
      act(() => {
        model().tabs[1]?.select();
      });

      expect(model().slideshow).toBeNull();
    });

    it('a tab asks for its mode', () => {
      mockCore({ viewer: () => null });
      const { model } = mounted(MARKDOWN);

      act(() => {
        model().tabs[1]?.select();
      });

      expect(sent()).toEqual([{ args: { request: { kind: 'set-mode', mode: 'text', viewer: 1 } }, command: 'viewer' }]);
    });

    it('close asks the core to close', () => {
      mockCore({ viewer: () => null });
      const { model } = mounted(MARKDOWN);

      act(() => {
        model().close();
      });

      expect(sent()).toEqual([{ args: { request: { kind: 'close' } }, command: 'viewer' }]);
    });
  });
});
