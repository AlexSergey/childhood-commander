import { act, fireEvent, renderHook, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { TextBody, ViewerView } from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';
import type { RowsArea } from './rows-sheet';

import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { hexBody, hexRows, settingsView, snapshot, text, textBody, viewerSettings, viewerView } from '../test/fixtures';
import { playWorkers } from '../test/played-worker';
import { createHighlighter } from './highlighter';
import { useTextRows } from './use-text-rows';

const bodyOf = (first: number, over: Partial<TextBody> = {}): ReturnType<typeof textBody> =>
  textBody({
    anchor: first * 8,
    rows: Array.from({ length: 256 }, (_, index) => ({
      end: (first + index + 1) * 8,
      line: null,
      marks: [],
      offset: (first + index) * 8,
      start: null,
      text: `row ${String(first + index)}`,
    })),
    size: 80_000,
    ...over,
  });

/** The same rows once their lines are counted. */
const counted = (body: ReturnType<typeof textBody>): ReturnType<typeof textBody> => ({
  ...body,
  endings: 'lf',
  rows: body.rows.map((row) => ({ ...row, line: row.offset / 8 + 1 })),
});

const textView = (body: ViewerView['body'], viewer = 1): ViewerView => ({
  ...viewerView,
  body,
  mode: 'text',
  modes: ['text', 'info'],
  viewer,
});

type Mounted = {
  readonly across: ReturnType<typeof vi.fn>;
  readonly at: { scrollTop: number };
  readonly result: { readonly current: ReturnType<typeof useTextRows> };
  readonly show: (view: null | ViewerView, paused?: boolean) => void;
  readonly store: CoreStore;
  readonly unmount: () => void;
};

/** The rows of the hook, 20 high each, in a view of three. */
const mounted = (view: null | ViewerView): Mounted => {
  const store = storeWith({ ...snapshot, viewer: view });
  const { rerender, result, unmount } = renderHook(
    (props: { readonly paused: boolean; readonly view: null | ViewerView }) => useTextRows(props.view, props.paused),
    { initialProps: { paused: false, view }, wrapper: coreWrapper(store) },
  );
  const at = { scrollTop: 0 };
  const across = vi.fn();
  const area: RowsArea = {
    draw: vi.fn(),
    laid: () => {
      const rows = (result.current.rows ?? result.current.hex)?.rows ?? [];

      return {
        height: rows.length * 20,
        rows: rows.map(({ offset }, index) => ({ height: 20, offset, top: index * 20 })),
      };
    },
    line: () => 20,
    mark: () => null,
    scrollAcross: across,
    scrollTo: (y) => {
      at.scrollTop = y;
    },
    scrollTop: () => at.scrollTop,
    view: () => 60,
  };

  act(() => {
    const rows = result.current.rows ?? result.current.hex;

    rows?.onArea(area);
    rows?.onDrawn();
  });

  return {
    across,
    at,
    result,
    show: (next, paused = false): void => {
      rerender({ paused, view: next });
    },
    store,
    unmount,
  };
};

const shows = (): readonly unknown[] => calls().map(({ args }) => args);
const show = (asked: number, at: object, viewer = 1): object => ({
  request: { asked, at, before: 96, fills: false, kind: 'show', viewer },
});

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.replaceChildren();
});

describe('useTextRows', () => {
  describe('negative cases', () => {
    it('is null without a text', () => {
      expect(mounted(null).result.current.rows).toBeNull();
      expect(mounted(viewerView).result.current.rows).toBeNull();
    });

    it('the wrap ends the wait for a place gone to, and the core is told', async () => {
      mockCore({ viewer: () => null });
      const { result, store } = mounted(textView(bodyOf(0)));
      result.current.awaitGoTo();

      act(() => {
        store.dispatch({
          settings: { ...settingsView, settings: viewerSettings({ wrap: false }) },
          type: 'settings-loaded',
        });
      });

      await waitFor(() => {
        expect(shows()).toEqual([show(2, { kind: 'offset', offset: 0 })]);
      });
    });

    it('rows that say their place in the whole text, and their colours, move nothing and end no wait', async () => {
      const workers = playWorkers();
      const lines = bodyOf(0).rows.map((row) => ({ ...row, start: row.offset }));
      const whole = { language: 'Rust', whole: true };
      mockCore({ readViewerText: () => 'the text', viewer: () => null });
      const { at, result, show: draw } = mounted(textView(bodyOf(0, { language: 'Rust' })));
      const drawAgain = (): void => {
        act(() => result.current.rows?.onDrawn());
      };
      at.scrollTop += 205;
      act(() => result.current.rows?.onScrolled());
      const before = at.scrollTop;
      const { asked } = result.current.awaitGoTo();

      draw(textView(bodyOf(0, { ...whole, rows: lines })));
      drawAgain();
      await waitFor(() => {
        expect(workers[0]?.requests).toHaveLength(2);
      });
      act(() => workers[0]?.answer(lines.map(() => [{ classes: 'tok-keyword', from: 0, to: 3 }])));
      drawAgain();

      expect(result.current.rows?.rows[9]?.code).toEqual([{ classes: 'tok-keyword', from: 0, to: 3 }]);
      expect(at.scrollTop).toBe(before);
      expect(calls().filter(({ command }) => command === 'viewer')).toEqual([]);

      // The place gone to is still waited for.
      draw(textView(bodyOf(0, { ...whole, anchor: 800, answers: asked, gone: asked, rows: lines })));
      drawAgain();

      expect(at.scrollTop - before).toBe(2_000 - 205);
    });

    it('has one place asked for at a time and the last wish alone goes out after it', async () => {
      mockCore({ viewer: () => null });
      const { result, show: draw } = mounted(textView(bodyOf(0)));

      fireEvent.keyDown(document.body, { key: 'End' });
      act(() => {
        result.current.rows?.bar.onGrab();
        result.current.rows?.bar.onMove(0.3);
        result.current.rows?.bar.onMove(0.5);
      });
      await waitFor(() => {
        expect(shows()).toEqual([show(1, { kind: 'end' })]);
      });
      draw(textView(bodyOf(9_744, { anchor: 9_999 * 8, answers: 1 })));
      act(() => {
        result.current.rows?.onDrawn();
      });

      await waitFor(() => {
        expect(shows()).toHaveLength(2);
      });
      expect(shows()[1]).toMatchObject({ request: { at: { kind: 'fraction' } } });
    });

    it('asks nothing after the close', () => {
      mockCore({ viewer: () => null });
      const { show: draw } = mounted(textView(bodyOf(0)));

      draw(null);
      fireEvent.keyDown(document.body, { key: 'End' });

      expect(calls()).toEqual([]);
    });

    it('a place in a file that is shown no more says nothing', async () => {
      mockCore({ viewer: () => refuse('unknown-viewer', text('core.error.unknown-viewer')) });
      const { store } = mounted(textView(bodyOf(0)));

      fireEvent.keyDown(document.body, { key: 'End' });

      await waitFor(() => {
        expect(calls()).toHaveLength(1);
      });
      await act(() => Promise.resolve());
      expect(store.getState().notice).toBeNull();
    });

    it('leaves the keys of a dialog, of the notes, of the keymap and those with a modifier', () => {
      const { across, at, show: draw } = mounted(textView(bodyOf(0)));
      document.body.insertAdjacentHTML(
        'beforeend',
        '<dialog open><button>a</button></dialog><div role="status"></div>',
      );
      const press = (target: Element, init: KeyboardEventInit): boolean => fireEvent.keyDown(target, init);

      expect(press(screen.getByRole('button'), { key: 'ArrowDown' })).toBe(true);
      expect(press(screen.getByRole('status'), { key: 'ArrowDown' })).toBe(true);
      expect(press(document.body, { key: 'ArrowDown', metaKey: true })).toBe(true);
      expect(press(document.body, { key: 'ArrowLeft' })).toBe(true);
      expect(press(document.body, { altKey: true, key: 'ArrowDown' })).toBe(true);
      expect(press(document.body, { altKey: true, key: 'ArrowLeft', shiftKey: true })).toBe(true);
      expect(press(document.body, { altKey: true, key: 'ArrowRight', metaKey: true })).toBe(true);
      expect(press(document.body, { key: 'Escape' })).toBe(true);
      draw(textView(bodyOf(0)), true);
      expect(press(document.body, { key: 'ArrowDown' })).toBe(true);

      expect(at.scrollTop).toBe(0);
      expect(across).not.toHaveBeenCalled();
    });

    it('numbers that come move nothing', () => {
      const { at, result, show: draw } = mounted(textView(bodyOf(0)));
      at.scrollTop = 1_007;

      draw(textView(counted(bodyOf(0))));
      act(() => {
        result.current.rows?.onDrawn();
      });

      expect(result.current.rows?.rows[50]).toEqual({ code: [], line: 51, marks: [], offset: 400, text: 'row 50' });
      expect(at.scrollTop).toBe(1_007);
    });

    it('the column of the numbers is never narrower than it was in the file', () => {
      const { result, show: draw } = mounted(textView(bodyOf(0)));
      expect(result.current.rows?.digits).toBe(4);

      fireEvent.keyDown(document.body, { key: 'End' });
      draw(textView(counted(bodyOf(20_000, { answers: 1 }))));
      expect(result.current.rows?.digits).toBe(5);
      act(() => {
        result.current.rows?.onDrawn();
      });
      fireEvent.keyDown(document.body, { key: 'Home' });
      draw(textView(counted(bodyOf(0, { answers: 2 }))));
      expect(result.current.rows?.rows[0]?.line).toBe(1);
      expect(result.current.rows?.digits).toBe(5);

      draw(textView(bodyOf(0), 2));
      expect(result.current.rows?.digits).toBe(4);
    });

    it('another file starts with nothing of the one before', () => {
      const { result, show: draw } = mounted(textView(bodyOf(0)));

      draw(textView({ kind: 'opening' }, 2));
      expect(result.current.rows).toBeNull();
      draw(textView(bodyOf(100), 2));

      expect(result.current.rows?.rows[0]).toEqual({
        code: [],
        line: null,
        marks: [],
        offset: 800,
        text: 'row 100',
      });
    });
  });

  describe('positive cases', () => {
    it('marks what the search found, the current place apart', () => {
      const body = bodyOf(0, {
        rows: [
          { end: 8, line: 1, marks: [[1, 2]], offset: 0, start: null, text: 'aba' },
          {
            end: 16,
            line: 2,
            marks: [
              [0, 1],
              [1, 2],
            ],
            offset: 8,
            start: null,
            text: 'bba',
          },
        ],
      });
      const query = { how: 'text', matchCase: false, text: 'b', wholeWords: false } as const;
      const state = { column: 1, kind: 'found', offset: 8, to: { column: 2, offset: 8 } } as const;
      const view = { ...textView(body), find: { query, state } };

      const { result } = mounted(view);

      expect(result.current.rows?.rows.map(({ marks }) => marks)).toEqual([
        [{ current: false, from: 1, to: 2 }],
        [
          { current: false, from: 0, to: 1 },
          { current: true, from: 1, to: 2 },
        ],
      ]);
    });

    it('both parts of the current match that goes over a cut are the current place', () => {
      const body = bodyOf(0, {
        rows: [
          {
            end: 3,
            line: 1,
            marks: [
              [0, 1],
              [2, 3],
            ],
            offset: 0,
            start: null,
            text: 'bab',
          },
          {
            end: 6,
            line: null,
            marks: [
              [0, 1],
              [2, 3],
            ],
            offset: 3,
            start: null,
            text: 'bab',
          },
        ],
        size: 6,
      });
      const query = { how: 'text', matchCase: false, text: 'bb', wholeWords: false } as const;
      const state = { column: 2, kind: 'found', offset: 0, to: { column: 1, offset: 3 } } as const;

      const { result } = mounted({ ...textView(body), find: { query, state } });

      expect(result.current.rows?.rows.map(({ marks }) => marks.map(({ current }) => current))).toEqual([
        [false, true],
        [true, false],
      ]);
    });

    it('gives the rows as they are drawn', () => {
      const body = bodyOf(0, {
        rows: [{ end: 3, line: null, marks: [], offset: 0, start: null, text: '\u202Ea' }],
        size: 3,
      });

      expect(mounted(textView(body)).result.current.rows?.rows).toEqual([
        { code: [], line: null, marks: [], offset: 0, text: '\uFFFDa' },
      ]);
    });

    it('the same rows sent again are not drawn again', () => {
      const { result, show: draw } = mounted(textView(bodyOf(0)));
      const rows = result.current.rows?.rows;

      draw(textView(bodyOf(0)));

      expect(result.current.rows?.rows).toBe(rows);
    });

    it('the end of a text of one long line has its colours, though it was never sent anew', async () => {
      let told: () => void = () => undefined;
      const nextAnswer = (): Promise<void> =>
        new Promise((resolve) => {
          told = resolve;
        });
      playWorkers((answer) =>
        createHighlighter((runs) => {
          answer(runs);
          told();
        }),
      );
      const json = `[${'1234567,'.repeat(30_000)}1]`;
      const cut = 8_192;
      const rows = Array.from({ length: Math.ceil(json.length / cut) }, (_, index) => {
        const offset = index * cut;
        const part = json.slice(offset, offset + cut);

        return { end: offset + part.length, line: null, marks: [], offset, start: offset, text: part };
      });
      mockCore({ readViewerText: () => json, viewer: () => null });
      const body = textBody({ anchor: 0, language: 'JSON', rows, size: json.length, whole: true });
      // However long the parser and the rest of the scroll take, the answer itself is waited for.
      const first = nextAnswer();
      const { result } = mounted(textView(body));
      const colours = (row: number): number => result.current.rows?.rows.at(row)?.code.length ?? 0;
      await act(() => first);
      expect(colours(0)).toBeGreaterThan(0);
      expect(colours(-1)).toBe(0);

      const second = nextAnswer();
      fireEvent.keyDown(document.body, { key: 'End' });
      await act(() => second);

      expect(colours(-1)).toBeGreaterThan(0);
      expect(shows()).toEqual([{ viewer: 1 }]);
    });

    it('the keys move the rows, on a tab too', () => {
      const { at } = mounted(textView(bodyOf(0)));
      document.body.insertAdjacentHTML('beforeend', '<div role="tablist"><button role="tab">a</button></div>');
      const tab = screen.getByRole('tab');

      const went = ['ArrowDown', 'PageDown', 'ArrowUp', 'PageUp'].map((key) => {
        expect(fireEvent.keyDown(tab, { key })).toBe(false);

        return at.scrollTop;
      });

      expect(went).toEqual([20, 60, 40, 0]);
    });

    it('⌥→ and ⌥← go to the end and the start of the rows', () => {
      const { across } = mounted(textView(bodyOf(0)));

      expect(fireEvent.keyDown(document.body, { altKey: true, key: 'ArrowRight' })).toBe(false);
      expect(fireEvent.keyDown(document.body, { altKey: true, key: 'ArrowLeft' })).toBe(false);

      expect(across.mock.calls).toEqual([['end'], ['start']]);
    });

    it('bytes are rows that slide by the same keys, and the offsets have room for the largest', () => {
      const size = 2 ** 36;
      const body = hexBody({ rows: hexRows(0, 256), size });
      const { at, result } = mounted({ ...textView(body), mode: 'hex' });

      expect(result.current.rows).toBeNull();
      expect(result.current.hex?.rows).toHaveLength(256);
      expect(result.current.hex?.digits).toBe(10);
      expect(fireEvent.keyDown(document.body, { key: 'ArrowDown' })).toBe(false);
      expect(at.scrollTop).toBe(20);
    });

    it('bytes found are the current place, in the row of the first one', () => {
      const [first, second] = hexRows(0, 2);
      const rows = [
        { ...first, marks: [[14, 16]] },
        { ...second, marks: [[0, 1]] },
      ] as ReturnType<typeof hexRows>;
      const query = { how: 'bytes', matchCase: false, text: '4F 50 41', wholeWords: false } as const;
      const state = { column: 0, kind: 'found', offset: 14, to: { column: 0, offset: 17 } } as const;

      const { result } = mounted({ ...textView(hexBody({ rows, size: 32 })), find: { query, state }, mode: 'hex' });

      expect(result.current.hex?.rows.map(({ marks }) => marks)).toEqual([
        [{ current: true, from: 14, to: 16 }],
        [{ current: true, from: 0, to: 1 }],
      ]);
    });

    it('comes back from the info to the same place', () => {
      const { at, result, show: draw } = mounted(textView(bodyOf(0)));
      at.scrollTop = 1_007;
      result.current.rows?.onScrolled();

      draw({ ...textView(bodyOf(0)), body: viewerView.body, mode: 'info' });
      expect(result.current.rows).toBeNull();
      draw(textView(bodyOf(0)));
      act(() => {
        result.current.rows?.onDrawn();
      });

      expect(at.scrollTop).toBe(1_007);
    });
  });
});
