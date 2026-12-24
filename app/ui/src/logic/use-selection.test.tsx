import { act, fireEvent, renderHook, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { TextBody, ViewerRequest, ViewerView } from '../ipc/bindings.generated';
import type { HexPane, HexPoint } from './hex-selection';

import { calls, mockCore } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { hexBody, hexRows, markdownView, snapshot, text, textBody, viewerView } from '../test/fixtures';
import { useSelection } from './use-selection';
import { useViewerKeys } from './use-viewer-keys';

const rows = [
  { end: 8, line: 1, marks: [], offset: 0, start: null, text: 'one two' },
  { end: 14, line: 2, marks: [], offset: 8, start: null, text: 'three' },
];

const viewOf = (over: Partial<ViewerView> = {}, body: Partial<TextBody> = {}): ViewerView => ({
  ...viewerView,
  body: textBody({ rows, size: 14, ...body }),
  mode: 'text',
  modes: ['text', 'info'],
  ...over,
});

type Mounted = {
  readonly endWait: ReturnType<typeof vi.fn>;
  readonly result: { readonly current: ReturnType<typeof useSelection> };
  readonly show: (view: null | ViewerView, paused?: boolean) => void;
};

type Shown = { readonly paused: boolean; readonly view: null | ViewerView };

/** The hook with the viewer's keys over `view`, as in the window. */
const mounted = (view: ViewerView = viewOf()): Mounted => {
  mockCore({ viewer: () => null });
  const endWait = vi.fn();
  const viewerKeymap = (['a', 'c'] as const).map((key) => ({
    chord: { key, modifiers: ['command'] as const },
    command: { act: key === 'a' ? 'select-all' : 'copy', kind: 'viewer' } as const,
  }));
  const store = storeWith({
    ...snapshot,
    viewer: view,
    viewerKeymap: viewerKeymap.map(({ chord, command }) => ({
      chord: { key: chord.key, modifiers: [...chord.modifiers] },
      command,
    })),
  });
  const initialProps: Shown = { paused: false, view };
  const { rerender, result } = renderHook(
    (props: Shown) => {
      useViewerKeys({ paused: props.paused });

      return useSelection(props.view, props.paused, {
        chosen: () => null,
        endWait,
        moves: 0,
        rows: () => (props.view?.body.kind === 'text' ? props.view.body.rows : null),
      });
    },
    { initialProps, wrapper: coreWrapper(store) },
  );

  return {
    endWait,
    result,
    show: (next, paused = false): void => {
      rerender({ paused, view: next });
    },
  };
};

/** What was asked to be copied, once each. */
const copies = (): readonly unknown[] =>
  calls()
    .map(({ args }) => (args as { readonly request: ViewerRequest }).request)
    .flatMap((request) => (request.kind === 'copy' ? [request.what] : []));

const press = (key: string, target: Element = document.body): void => {
  fireEvent.keyDown(target, { code: `Key${key.toUpperCase()}`, key, metaKey: true });
};

/** An event of the Edit menu; whether the web view is kept from it. */
const fromMenu = (type: string, target: Element = document.body): boolean => {
  const event = new Event(type, { bubbles: true, cancelable: true });

  act(() => {
    target.dispatchEvent(event);
  });

  return event.defaultPrevented;
};

const select = ({ result }: Mounted, from: number, to: number): void => {
  act(() => {
    result.current.pointer.onPress({ column: from, offset: 0 }, 1, false);
    result.current.pointer.onDrag({ column: to, offset: 0 });
  });
};

const bytesOf = (read = 1): ViewerView =>
  viewOf({ body: hexBody({ read, rows: hexRows(0, 4), size: 64 }), mode: 'hex' });
const over = (byte: number, pane: HexPane): HexPoint => ({ byte, ends: { bytes: byte, text: byte }, pane });

const PART = { from: { column: 1, offset: 0 }, kind: 'text', to: { column: 3, offset: 0 } };

/** The web view has a part of the page selected. */
const selectPart = (): void => {
  const words = document.createElement('p');

  words.textContent = 'one two';
  document.body.append(words);
  window.getSelection()?.selectAllChildren(words);
};

describe('useSelection', () => {
  afterEach(() => {
    window.getSelection()?.removeAllRanges();
    document.body.replaceChildren();
  });

  describe('negative cases', () => {
    it('what is selected of a document is the web view’s to copy, by the key and by the menu', () => {
      mounted(markdownView([]));
      selectPart();

      expect(fireEvent.keyDown(document.body, { code: 'KeyC', key: 'c', metaKey: true })).toBe(true);
      expect(fromMenu('beforecopy')).toBe(false);
      expect(fromMenu('copy')).toBe(false);

      expect(copies()).toEqual([]);
    });

    it('copies nothing while nothing is selected, and leaves the menu to the web view', () => {
      const hook = mounted();

      press('c');
      fireEvent.keyUp(document.body, { code: 'KeyC', key: 'c' });
      expect(fromMenu('beforecopy')).toBe(false);
      expect(fromMenu('copy')).toBe(false);
      // A click selects nothing.
      select(hook, 2, 2);
      press('c');

      expect(copies()).toEqual([]);
    });

    it('the event that comes with the key copies nothing more, and the next key does', async () => {
      const hook = mounted();
      select(hook, 1, 3);

      press('c');
      expect(fromMenu('copy')).toBe(true);
      await waitFor(() => {
        expect(copies()).toEqual([PART]);
      });

      // WebKit tells of no letter let go while ⌘ is held: the next press ends the one before.
      press('c');
      expect(fromMenu('copy')).toBe(true);
      await waitFor(() => {
        expect(copies()).toEqual([PART, PART]);
      });
    });

    it.each([
      ['the key was let go', (): void => void fireEvent.keyUp(document.body, { code: 'KeyC', key: 'c' })],
      ['⌘ was let go', (): void => void fireEvent.keyUp(document.body, { code: 'MetaLeft', key: 'Meta' })],
      ['the window was left', (): void => void fireEvent.blur(window)],
    ])('the menu copies again once %s', async (_, letGo) => {
      const hook = mounted();
      select(hook, 1, 3);
      press('c');

      letGo();
      expect(fromMenu('copy')).toBe(true);

      await waitFor(() => {
        expect(copies()).toEqual([PART, PART]);
      });
    });

    it('a held key copies once', async () => {
      const hook = mounted();
      select(hook, 1, 3);

      press('c');
      fireEvent.keyDown(document.body, { code: 'KeyC', key: 'c', metaKey: true, repeat: true });
      expect(fromMenu('copy')).toBe(true);

      await waitFor(() => {
        expect(copies()).toEqual([PART]);
      });
    });

    it('in a field both are the field’s', () => {
      const hook = mounted();
      select(hook, 1, 3);
      const field = document.body.appendChild(document.createElement('input'));
      field.dataset.findField = '';

      press('c', field);
      press('a', field);

      expect(fromMenu('beforecopy', field)).toBe(false);
      expect(fromMenu('copy', field)).toBe(false);
      expect(copies()).toEqual([]);
      expect(hook.result.current.selection).toEqual({ from: PART.from, to: PART.to });
    });

    it.each([
      ['another mode', (): ViewerView => viewOf()],
      ['another reading of the file', (): ViewerView => bytesOf(2)],
    ])('the bytes selected go with %s', (_, next) => {
      const hook = mounted(bytesOf());
      act(() => {
        hook.result.current.hexPointer.onPress(over(3, 'bytes'), 2, false);
      });
      expect(hook.result.current.hexSelection).toEqual({ from: 3, pane: 'bytes', to: 4 });

      hook.show(next());
      press('c');

      expect(hook.result.current).toMatchObject({ hexSelection: null, selection: null });
      expect(copies()).toEqual([]);
    });

    it('a text selected goes with the change to bytes', () => {
      const hook = mounted();
      select(hook, 1, 3);

      hook.show(bytesOf());
      press('c');

      expect(hook.result.current).toMatchObject({ hexSelection: null, selection: null });
      expect(copies()).toEqual([]);
    });

    it('under a sheet nothing is copied', () => {
      const hook = mounted();
      select(hook, 1, 3);
      hook.show(viewOf(), true);

      press('c');

      expect(fromMenu('copy')).toBe(false);
      expect(copies()).toEqual([]);
    });

    it.each([
      ['another mode', viewOf({ body: viewerView.body, mode: 'info' })],
      ['a file that is read again', viewOf({ body: { kind: 'opening' } })],
      ['a file read again that is as long as before', viewOf({}, { read: 2 })],
      ['another encoding', viewOf({}, { encoding: 'KOI8-R' })],
      ['another file', viewOf({ viewer: 2 })],
    ])('the selection goes with %s, and does not come back', (_, next) => {
      const hook = mounted();
      select(hook, 1, 3);

      hook.show(next);
      expect(hook.result.current.selection).toBeNull();
      hook.show(viewOf());

      expect(hook.result.current.selection).toBeNull();
    });

    it('a drag that goes on after the selection went selects nothing', () => {
      const hook = mounted();
      select(hook, 1, 3);
      hook.show(viewOf({}, { encoding: 'KOI8-R' }));

      act(() => {
        hook.result.current.pointer.onDrag({ column: 5, offset: 0 });
      });

      expect(hook.result.current.selection).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('⌘C copies all of a document of which nothing is selected, and so does the menu', async () => {
      mounted(markdownView([]));

      press('c');
      fireEvent.keyUp(document.body, { code: 'KeyC', key: 'c' });
      expect(fromMenu('beforecopy')).toBe(true);
      expect(fromMenu('copy')).toBe(true);

      await waitFor(() => {
        expect(copies()).toEqual([{ kind: 'all' }, { kind: 'all' }]);
      });
    });

    it('⌘A selects all of a document in place of a part, until it is pressed', () => {
      const { result } = mounted(markdownView([]));
      selectPart();

      press('a');
      expect([result.current.all, window.getSelection()?.isCollapsed]).toEqual([true, true]);
      act(() => {
        result.current.press();
      });

      expect(result.current.all).toBe(false);
    });

    it('outlives the rows it is in, their numbers and what a file grew by', () => {
      const hook = mounted();
      select(hook, 1, 3);

      hook.show(
        viewOf(
          { notes: [text('core.viewer.note.changed')] },
          { anchor: 8, endings: 'lf', rows: rows.slice(1), size: 20 },
        ),
      );

      expect(hook.result.current.selection).toEqual({ from: PART.from, to: PART.to });
    });

    it('tells which read of the file the text is of', async () => {
      const hook = mounted(viewOf({}, { read: 7 }));
      select(hook, 1, 3);

      press('c');

      await waitFor(() => {
        expect(calls().map(({ args }) => args)).toEqual([
          { request: { kind: 'copy', read: 7, viewer: 1, what: PART } },
        ]);
      });
    });

    it.each([
      ['bytes', false],
      ['text', true],
    ] as const)(
      'a drag in the pane %s copies its bytes that way, and says which read they are of',
      async (pane, asText) => {
        const { result } = mounted(bytesOf(7));

        act(() => {
          result.current.hexPointer.onPress(over(20, pane), 1, false);
          result.current.hexPointer.onDrag(over(5, pane));
        });
        press('c');

        expect(result.current.hexSelection).toEqual({ from: 20, pane, to: 5 });
        await waitFor(() => {
          expect(calls().map(({ args }) => args)).toEqual([
            { request: { kind: 'copy', read: 7, viewer: 1, what: { asText, from: 20, kind: 'bytes', to: 5 } } },
          ]);
        });
      },
    );

    it('⌘A selects all and ⌘C copies it', async () => {
      const hook = mounted();

      act(() => {
        press('a');
      });
      expect(hook.result.current.selection).toEqual({ all: true });
      press('c');

      await waitFor(() => {
        expect(copies()).toEqual([{ kind: 'all' }]);
      });
    });

    it('⌘C right after ⌘A, before the selection is drawn, copies all', async () => {
      mounted();

      act(() => {
        press('a');
        press('c');
      });

      await waitFor(() => {
        expect(copies()).toEqual([{ kind: 'all' }]);
      });
    });

    it('Select All of the Edit menu, which the web view tells the page of, selects all', () => {
      const hook = mounted();

      expect(fromMenu('selectstart')).toBe(true);

      expect(hook.result.current.selection).toEqual({ all: true });
    });

    it('Copy of the Edit menu is offered and copies', async () => {
      const hook = mounted();
      select(hook, 1, 3);

      expect(fromMenu('beforecopy')).toBe(true);
      expect(fromMenu('copy')).toBe(true);

      await waitFor(() => {
        expect(copies()).toEqual([PART]);
      });
    });

    it('⇧ with a press moves the end, from the start of the file after all', () => {
      const hook = mounted();
      select(hook, 1, 3);
      const end = { column: 2, offset: 8 };

      act(() => {
        hook.result.current.pointer.onPress(end, 1, true);
      });
      expect(hook.result.current.selection).toEqual({ from: PART.from, to: end });

      act(() => {
        press('a');
      });
      act(() => {
        hook.result.current.pointer.onPress(end, 1, true);
      });
      expect(hook.result.current.selection).toEqual({ from: { column: 0, offset: 0 }, to: end });
    });

    it('a double press selects the word and a triple one the row with its end', () => {
      const { result } = mounted();

      act(() => {
        result.current.pointer.onPress({ column: 5, offset: 0 }, 2, false);
      });
      expect(result.current.selection).toEqual({ from: { column: 4, offset: 0 }, to: { column: 7, offset: 0 } });

      act(() => {
        result.current.pointer.onPress({ column: 5, offset: 0 }, 3, false);
      });
      expect(result.current.selection).toEqual({ from: { column: 0, offset: 0 }, to: { column: 0, offset: 8 } });
    });

    it('a press, all and a copy end the wait for a place; the core ends its own with the copy', () => {
      const hook = mounted();

      select(hook, 1, 3);
      expect(hook.endWait.mock.calls).toEqual([[false]]);
      act(() => {
        press('a');
      });
      expect(hook.endWait.mock.calls).toEqual([[false], [false]]);
      press('c');

      expect(hook.endWait.mock.calls).toEqual([[false], [false], [true]]);
    });
  });
});
