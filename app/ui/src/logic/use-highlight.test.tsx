import { act, renderHook, type RenderHookResult, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { TextBody, TextRow, ViewerId } from '../ipc/bindings.generated';

import { calls, mockCore, refuse } from '../ipc/mock';
import { textBody } from '../test/fixtures';
import { type PlayedWorker, playWorkers } from '../test/played-worker';
import { createHighlighter } from './highlighter';
import { type CodeOf, type SubscribeRest, useHighlight } from './use-highlight';

const TEXT = 'let a = 1;\nlet b = 2;\n';

const row = (start: number, text: string, offset = start): TextRow => ({
  end: offset + text.length + 1,
  line: null,
  marks: [],
  offset,
  start,
  text,
});

const first = row(0, 'let a = 1;');
const second = row(11, 'let b = 2;');

const source = (over: Partial<TextBody> = {}): TextBody =>
  textBody({ language: 'Rust', rows: [first], whole: true, ...over });

type Props = { readonly body: null | TextBody; readonly viewer: null | ViewerId };

const resters = new Set<Parameters<SubscribeRest>[0]>();

const subscribeRest: SubscribeRest = (rested) => {
  resters.add(rested);

  return () => {
    resters.delete(rested);
  };
};

/** The scroll comes to rest with the rows from `top` to `bottom` in view. */
const rest = (top: TextRow, bottom: TextRow): void => {
  act(() => {
    resters.forEach((rested) => {
      rested({ bottom: bottom.offset, top: top.offset });
    });
  });
};

const mounted = (body: null | TextBody = source(), viewer: ViewerId = 1): RenderHookResult<CodeOf, Props> =>
  renderHook<CodeOf, Props>(
    (props) => useHighlight(props.viewer, props.body, props.body?.rows ?? null, subscribeRest),
    {
      initialProps: { body, viewer },
    },
  );

/** Two rows, whose worker answers when it is told to and has the question about both of them. */
const askedForBoth = async (): Promise<PlayedWorker> => {
  const workers = playWorkers();
  mockCore({ readViewerText: () => TEXT });
  mounted(source({ rows: [first, second] }));
  await waitFor(() => {
    expect(workers[0]?.requests).toHaveLength(2);
  });
  const [worker] = workers;

  if (worker === undefined) {
    throw new Error('no worker was started');
  }

  return worker;
};

const LET = [{ classes: 'tok-keyword', from: 0, to: 3 }];

const asked = (): number => calls().filter(({ command }) => command === 'read_viewer_text').length;

/** Lets whatever is under way run: the answers of the core are at hand already. */
const settle = async (): Promise<void> => {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
};

/** An answer that is given when it is told to. */
const held = (): { readonly answer: (text: string) => void; readonly promise: Promise<string> } => {
  let answer: (text: string) => void = () => undefined;
  const promise = new Promise<string>((resolve) => {
    answer = resolve;
  });

  return { answer, promise };
};

describe('useHighlight', () => {
  let workers: readonly PlayedWorker[] = [];

  beforeEach(() => {
    workers = playWorkers(createHighlighter);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  describe('negative cases', () => {
    it('asks for nothing above the limit, without a language or without a text', async () => {
      mockCore({});
      for (const body of [source({ whole: false }), source({ language: null }), null]) {
        const { result, unmount } = mounted(body);

        await settle();

        expect(result.current(first)).toEqual([]);
        unmount();
      }
      expect(asked()).toBe(0);
    });

    it('drops the answer of another file that comes late', async () => {
      const [late, next] = [held(), held()];
      mockCore({ readViewerText: ({ viewer }) => (viewer === 1 ? late.promise : next.promise) });
      const { rerender, result } = mounted();

      rerender({ body: source({ rows: [second] }), viewer: 2 });
      next.answer(TEXT);
      await waitFor(() => {
        expect(result.current(second)).not.toEqual([]);
      });
      late.answer('something else altogether');
      await settle();

      expect(result.current(second)).not.toEqual([]);
    });

    it('leaves a row plain that is not in the text, and asks again once for it', async () => {
      mockCore({ readViewerText: () => TEXT });
      const stale = row(11, 'let c = 3;');
      const { rerender, result } = mounted(source({ rows: [first, stale] }));

      await waitFor(() => {
        expect(asked()).toBe(2);
      });
      await settle();
      await waitFor(() => {
        expect(result.current(first)).not.toEqual([]);
      });
      expect(result.current(stale)).toEqual([]);

      // Another window with the same row, which is not in the text for good, asks no more.
      rerender({ body: source({ rows: [stale] }), viewer: 1 });
      await settle();

      expect(asked()).toBe(2);
    });

    it('a row without a start is plain', async () => {
      mockCore({ readViewerText: () => TEXT });
      const { result } = mounted();

      await waitFor(() => {
        expect(result.current(first)).not.toEqual([]);
      });

      expect(result.current({ ...first, start: null })).toEqual([]);
    });

    it('says nothing of a refusal', async () => {
      mockCore({ readViewerText: () => refuse('unknown-viewer') });
      const { result } = mounted();

      await settle();

      expect([asked(), result.current(first)]).toEqual([1, []]);
    });

    it('a language nobody knows leaves the text plain, and its worker is ended', async () => {
      mockCore({ readViewerText: () => TEXT });
      const { result } = mounted(source({ language: 'Nothing' }));

      await waitFor(() => {
        expect(workers[0]?.isEnded()).toBe(true);
      });

      expect(result.current(first)).toEqual([]);
    });

    it('ends the worker at the close and with another text', async () => {
      workers = playWorkers();
      mockCore({ readViewerText: () => TEXT });
      const changes: readonly Props[] = [
        { body: null, viewer: 1 },
        { body: null, viewer: null },
        { body: source({ read: 2 }), viewer: 1 },
        { body: source({ encoding: 'KOI8-R' }), viewer: 1 },
        { body: source(), viewer: 2 },
      ];

      for (const change of changes) {
        const { rerender, unmount } = mounted();
        await waitFor(() => {
          expect(workers.at(-1)?.requests).toHaveLength(2);
        });
        const worker = workers.at(-1);

        rerender(change);

        expect(worker?.isEnded()).toBe(true);
        unmount();
      }
    });

    it('takes no colours of rows of the reading before', async () => {
      workers = playWorkers();
      mockCore({ readViewerText: () => TEXT });
      const { rerender, result } = mounted();
      await waitFor(() => {
        expect(workers).toHaveLength(1);
      });

      rerender({ body: source({ read: 2 }), viewer: 1 });
      act(() => {
        workers[0]?.answer([[{ classes: 'tok-keyword', from: 0, to: 3 }]]);
      });

      expect(result.current(first)).toEqual([]);
    });

    it('asks at rest for nothing when the rows in view were answered, with nothing too', async () => {
      const worker = await askedForBoth();
      act(() => {
        worker.answer([LET, []]);
      });

      rest(first, second);
      rest(second, second);

      expect(worker.requests).toHaveLength(2);
    });

    it('does not ask the same at rest again, whatever was left out of the answer', async () => {
      const worker = await askedForBoth();

      rest(first, second);
      act(() => {
        worker.answer([LET]);
      });
      rest(first, second);
      rest(first, second);
      expect(worker.requests).toHaveLength(2);

      rest(second, second);
      act(() => {
        worker.answer([]);
      });
      rest(second, second);
      expect(worker.requests).toHaveLength(3);
    });

    it('has one question on its way however often the scroll comes to rest', async () => {
      const worker = await askedForBoth();

      rest(second, second);
      rest(first, second);
      rest(second, second);
      expect(worker.requests).toHaveLength(2);
      act(() => {
        worker.answer([LET]);
      });

      expect(worker.requests).toHaveLength(3);
    });

    it('lets the colours go at the close and with another reading or encoding', async () => {
      const never = held();
      let isHeld = false;
      mockCore({ readViewerText: () => (isHeld ? never.promise : TEXT) });
      const { rerender, result } = mounted();
      const changes: readonly Props[] = [
        { body: null, viewer: null },
        { body: source({ read: 2 }), viewer: 1 },
        { body: source({ encoding: 'KOI8-R' }), viewer: 1 },
      ];

      for (const change of changes) {
        isHeld = false;
        rerender({ body: source(), viewer: 1 });
        await waitFor(() => {
          expect(result.current(first)).not.toEqual([]);
        });
        isHeld = true;
        rerender(change);

        expect(result.current(first)).toEqual([]);
      }
    });
  });

  describe('positive cases', () => {
    it('colours the rows by their place in the text', async () => {
      mockCore({ readViewerText: () => TEXT });
      const { result } = mounted(source({ rows: [first, second] }));

      await waitFor(() => {
        expect(result.current(second)).toContainEqual({ classes: 'tok-keyword', from: 0, to: 3 });
      });
      expect(calls().at(-1)?.args).toEqual({ viewer: 1 });
      expect(asked()).toBe(1);
    });

    it('asks once for the windows of one reading', async () => {
      mockCore({ readViewerText: () => TEXT });
      const { rerender, result } = mounted();

      await waitFor(() => {
        expect(result.current(first)).not.toEqual([]);
      });
      rerender({ body: source({ rows: [second] }), viewer: 1 });
      await waitFor(() => {
        expect(result.current(second)).not.toEqual([]);
      });

      expect([asked(), workers.length]).toEqual([1, 1]);
    });

    it('asks at rest from the row at the top on when a row in view was left out', async () => {
      const worker = await askedForBoth();
      act(() => {
        worker.answer([LET]);
      });

      rest(second, second);

      expect(worker.requests[2]).toEqual({
        kind: 'rows',
        rows: [
          { start: 11, text: second.text },
          { start: 0, text: first.text },
        ],
      });
    });

    it('asks for the rows from the one at the top on first', async () => {
      mockCore({ readViewerText: () => TEXT });
      mounted(source({ anchor: second.offset, rows: [first, second] }));

      await waitFor(() => {
        expect(workers[0]?.requests[1]).toEqual({
          kind: 'rows',
          rows: [
            { start: 11, text: second.text },
            { start: 0, text: first.text },
          ],
        });
      });
    });
  });
});
