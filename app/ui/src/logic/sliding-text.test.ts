import { describe, expect, it, vi } from 'vitest';

import type { HexBody, TextBody, TextRow } from '../ipc/bindings.generated';
import type { FilePlace } from './sliding-rows';

import { hexBody, hexRows, textBody } from '../test/fixtures';
import { type LaidOut, layOut, LINE, bytesAbout as madeBytes, windowAbout } from '../test/laid-out-text';
import { play } from '../test/played-text';
import { hexWindow } from './hex-window';
import { createSlidingText, type SlidingText } from './sliding-text';

const VIEW = 400;

const rowOf = (index: number): TextRow => ({
  end: (index + 1) * 8,
  line: null,
  marks: [],
  offset: index * 8,
  start: null,
  text: String(index).padStart(7, '0'),
});

/** The window the core answers with, for a file of `total` rows of eight bytes. */
const answerTo = (at: FilePlace, before: number, total: number): TextBody => {
  const wished =
    at.kind === 'start'
      ? 0
      : at.kind === 'end'
        ? total
        : at.kind === 'offset'
          ? at.offset / 8
          : (total * at.of) / 10_000;
  const anchor = Math.max(0, Math.min(total - 1, Math.floor(wished)));
  const first = Math.max(0, Math.min(anchor - before, total - 256));
  const last = Math.min(total, first + 256);

  return {
    anchor: anchor * 8,
    answers: 0,
    encoding: 'UTF-8',
    encodings: ['UTF-8'],
    endings: 'none',
    gone: 0,
    guessed: false,
    language: null,
    read: 1,
    rows: Array.from({ length: last - first }, (_, index) => rowOf(first + index)),
    size: total * 8,
    whole: false,
  };
};

/** The rows about `offset` that say that the request `gone` moved the text there. */
const movedTo = (offset: number, gone: number, before = 96): TextBody => ({
  ...answerTo({ kind: 'offset', offset }, before, 10_000),
  answers: gone,
  gone,
});

/** The same rows with the numbers of their lines, a row being one. */
const numbered = (body: TextBody): TextBody => ({
  ...body,
  endings: 'lf',
  rows: body.rows.map((row) => ({ ...row, line: row.offset / 8 + 1 })),
});

type Asked = { readonly at: FilePlace; readonly before: number; readonly fills?: true };

const opened = (
  total = 10_000,
  accepts = true,
  view: () => number = () => VIEW,
): LaidOut & { readonly answer: () => void; readonly asked: Asked[]; readonly text: SlidingText } => {
  const asked: Asked[] = [];
  const numbers: number[] = [];
  let answered = 0;
  const text = createSlidingText(({ asked: number, at, before, fills }) => {
    asked.push(fills ? { at, before, fills } : { at, before });
    numbers.push(number);

    return Promise.resolve(accepts);
  });
  const area = layOut(text, view);
  text.receive(answerTo({ kind: 'start' }, 0, total));

  return {
    ...area,
    answer: (): void => {
      const next = asked[answered];

      if (next !== undefined) {
        answered += 1;
        text.receive({ ...answerTo(next.at, next.before, total), answers: numbers[answered - 1] ?? 0 });
      }
    },
    asked,
    text,
  };
};

/** The bytes of the same file about the row that holds `offset`. */
const bytesAbout = (offset: number, before: number, over: Partial<HexBody> = {}): ReturnType<typeof hexWindow> => {
  const anchor = Math.floor(offset / 16) * 16;

  return hexWindow(hexBody({ anchor, rows: hexRows(Math.max(0, anchor - before * 16), 256), size: 80_000, ...over }));
};

const END = { kind: 'end' } as const;
const START = { kind: 'start' } as const;

/** Made files that each lost a jump, froze or asked on by itself before one of the rules. Some thousands were played once. */
const PLAYED: readonly number[] = [
  // The rows were not numbered.
  68, 831, 1_206, 2_195,
  // A jump took the rows of a later request for its own.
  1_172, 2_728, 4_273, 6_532,
  // A request that came late was dropped without a word.
  605, 3_566, 6_326, 12_426,
  // A request that filled the view made a go to late.
  380, 1_322, 2_157, 3_310,
];

/** Made files whose bytes are shown in turn with the text: near half of them lost the place once. */
const MIXED: readonly number[] = Array.from({ length: 40 }, (_, seed) => seed);

/** A text whose rest comes when it is told to, and the rows at the top that were told of at each. */
const resting = (): LaidOut & { readonly rest: () => void; readonly rested: number[]; readonly text: SlidingText } => {
  const rested: number[] = [];
  let rest: () => void = () => undefined;
  const text = createSlidingText(
    () => Promise.resolve(true),
    (act) => {
      rest = act;

      return (): void => {
        rest = (): void => undefined;
      };
    },
  );
  const area = layOut(text, () => VIEW);

  text.subscribeRest(({ top }) => rested.push(top));
  text.receive(answerTo(START, 0, 200));

  return {
    ...area,
    rest: (): void => {
      rest();
    },
    rested,
    text,
  };
};

describe('a sliding text', () => {
  describe('negative cases', () => {
    it('tells of no rest while it is scrolled, nor once it is left or listened to no more', () => {
      const { rest, rested, scroll, text } = resting();
      const others: number[] = [];
      const leave = text.subscribeRest(({ top }) => others.push(top));

      scroll(5 * LINE);
      scroll(5 * LINE);
      expect(rested).toEqual([]);
      leave();
      rest();
      expect([rested, others]).toEqual([[80], []]);

      text.leave();
      rest();
      expect(rested).toEqual([80]);
    });

    it('has one place asked for at a time and only the last wish goes out after it', () => {
      const { answer, asked, text, top } = opened();

      text.jump(END);
      text.jump({ kind: 'fraction', of: 2_000 });
      text.jump({ kind: 'fraction', of: 5_000 });
      expect(asked).toEqual([{ at: END, before: 96 }]);

      answer();
      expect(asked.slice(1)).toEqual([{ at: { kind: 'fraction', of: 5_000 }, before: 96 }]);
      answer();

      expect(top()).toBe(40_000);
      expect(asked).toHaveLength(2);
    });

    it('does not ask for what its rows hold', () => {
      const { asked, seen, text, top } = opened(200);

      text.jump(END);
      expect(seen()).toMatchObject({ bottom: 199 * 8, bottomPart: 1 });
      text.jump(START);

      expect(top()).toBe(0);
      expect(asked).toEqual([]);
    });

    it('the same rows sent again change nothing and end no wait', () => {
      const { asked, scroll, text } = opened();
      const rows = text.rows();
      text.jump(END);

      text.receive(answerTo(START, 0, 10_000));
      scroll(4_000);

      expect(asked).toHaveLength(1);
      expect(text.rows()).toBe(rows);
    });

    it('the rows of a slide that no longer hold the top row are not drawn', () => {
      const { answer, asked, scroll, text, top } = opened();
      text.jump({ kind: 'fraction', of: 5_000 });
      answer();
      expect(top()).toBe(40_000);
      scroll(90 * LINE);
      expect(asked).toHaveLength(2);

      scroll(-180 * LINE);
      const rows = text.rows();
      answer();

      expect(top()).toBe(39_280);
      expect(text.rows()).toBe(rows);
      expect(asked[2]).toEqual({ at: { kind: 'offset', offset: 39_280 }, before: 96 });
      answer();
      expect(top()).toBe(39_280);
      expect(asked).toHaveLength(3);
    });

    it('the late answer to a slide does not end a jump', () => {
      const { answer, asked, scroll, seen, text, top } = opened();
      scroll(200 * LINE);
      expect(asked).toEqual([{ at: { kind: 'offset', offset: 1_600 }, before: 96 }]);

      text.jump(END);
      answer();
      expect(top()).toBe(1_600);
      expect(asked[1]?.at).toEqual(END);
      answer();

      expect(seen()).toMatchObject({ bottom: 9_999 * 8, bottomPart: 1 });
      expect(asked).toHaveLength(2);
    });

    it('an older jump does not move the text after a newer one inside its rows', () => {
      const { answer, text, top } = opened();
      text.jump(END);

      text.jump({ kind: 'fraction', of: 100 });
      expect(top()).toBe(800);
      answer();

      expect(top()).toBe(800);
    });

    it('numbers that come are no answer to the place asked for', () => {
      const { answer, asked, text, top } = opened();
      const before = answerTo({ kind: 'start' }, 0, 10_000);
      text.jump(END);

      text.receive(numbered(before));
      text.jump({ kind: 'fraction', of: 5_000 });
      expect(asked).toHaveLength(1);
      expect(text.rows()?.[1]).toMatchObject({ line: 2 });
      answer();
      answer();

      expect(top()).toBe(40_000);
    });

    it('numbers of rows that were scrolled out of are not drawn over those on the screen', () => {
      const { answer, asked, scroll, text, top } = opened();
      scroll(4_000);
      scroll(-4_000);
      answer();
      expect(asked).toHaveLength(2);

      text.receive(numbered(answerTo({ kind: 'offset', offset: 1_600 }, 96, 10_000)));

      expect(top()).toBe(0);
      expect(text.rows()?.[0]).toEqual(rowOf(0));
      expect(asked).toHaveLength(2);
    });

    it('asks nothing for ever where rows are higher than the window', () => {
      const show = vi.fn(() => Promise.resolve(true));
      const text = createSlidingText(show);
      const rows = [0, 1, 2].map((index): TextRow => ({
        end: 1600 + index * 16,
        line: null,
        marks: [],
        offset: 1584 + index * 16,
        start: null,
        text: '',
      }));
      const body = textBody({ anchor: 1600, rows, size: 90_000 });
      // Three screens each.
      layOut(
        text,
        () => VIEW,
        () => 3 * VIEW,
      );
      text.receive(body);
      text.onDrawn();

      for (let turn = 0; turn < 5; turn += 1) {
        text.onScrolled();
        text.receive({ ...body, rows: [...rows] });
      }

      expect(show).not.toHaveBeenCalled();
    });

    it('a refused place is waited for no more', async () => {
      const { asked, text } = opened(10_000, false);
      text.jump(END);
      await Promise.resolve();
      await Promise.resolve();

      text.jump(END);

      expect(asked).toHaveLength(2);
    });

    it('nothing is waited for once another mode is shown, and the place is kept', () => {
      const { answer, asked, scroll, text, top } = opened();
      scroll(1_000);
      text.jump(END);

      text.leave();
      expect(text.rows()).toBeNull();
      text.receive(answerTo(START, 0, 10_000));

      expect(top()).toBe(400);
      scroll(3_000);
      expect(asked).toHaveLength(2);
      answer();
    });

    it('bytes that do not hold the row at the top are asked for about it, and answered once', () => {
      const { asked, scroll, text, top } = opened();
      text.receive(bytesAbout(0, 0));
      scroll(3_000);
      expect(top()).toBe(2_400);
      asked.length = 0;

      // The text about the place that the core knows ends before it.
      text.receive(answerTo(START, 0, 10_000));

      expect(asked).toEqual([{ at: { kind: 'offset', offset: 2_400 }, before: 96 }]);
      text.receive({ ...answerTo({ kind: 'offset', offset: 2_400 }, 96, 10_000), answers: 1_000 });
      expect(top()).toBe(2_400);
      expect(asked).toHaveLength(1);
    });

    it('rows that lack the place are not drawn, however often they come before the answer', () => {
      const { asked, scroll, text } = opened();
      text.receive(bytesAbout(0, 0));
      scroll(3_000);
      asked.length = 0;

      text.receive(answerTo(START, 0, 10_000));
      expect(text.rows()).toBeNull();
      text.receive(numbered(answerTo(START, 0, 10_000)));

      expect(text.rows()).toBeNull();
      expect(asked).toHaveLength(1);
    });

    it('rows that answer without the place are drawn: it is asked for once', () => {
      const { asked, scroll, text } = opened();
      text.receive(bytesAbout(0, 0));
      scroll(3_000);
      asked.length = 0;
      text.receive(answerTo(START, 0, 10_000));

      text.receive({ ...answerTo(START, 0, 10_000), answers: 1_000 });

      expect(text.rows()?.[0]?.offset).toBe(0);
      expect(asked).toHaveLength(1);
    });

    it('a jump after the rows about the place came waits for no answer more', () => {
      const { asked, scroll, text } = opened();
      text.receive(bytesAbout(0, 0));
      scroll(3_000);
      text.receive(answerTo(START, 0, 10_000));
      text.receive({ ...answerTo({ kind: 'offset', offset: 2_400 }, 96, 10_000), answers: 1_000 });
      asked.length = 0;

      text.jump(END);

      expect(asked).toEqual([{ at: END, before: expect.any(Number) as number }]);
    });

    it('a refusal of the place draws the rows held', async () => {
      const { scroll, text, top } = opened(10_000, false);
      text.receive(bytesAbout(0, 0));
      scroll(2_000);
      await Promise.resolve();
      expect(top()).toBe(1_600);
      text.receive(answerTo(END, 0, 10_000));
      expect(text.rows()).toBeNull();

      await Promise.resolve();
      await Promise.resolve();

      expect(text.rows()?.at(-1)?.end).toBe(80_000);
    });

    it('a refusal that comes once the mode was left draws nothing', async () => {
      const { scroll, text } = opened(10_000, false);
      text.receive(bytesAbout(0, 0));
      scroll(2_000);
      text.receive(answerTo(END, 0, 10_000));

      text.leave();
      await Promise.resolve();
      await Promise.resolve();

      expect(text.rows()).toBeNull();
    });

    it('a place gone to while the rows were waited for is shown', () => {
      const { scroll, text, top } = opened();
      text.receive(bytesAbout(0, 0));
      scroll(3_000);
      text.receive(answerTo(START, 0, 10_000));

      text.receive(movedTo(40_000, 900));

      expect(top()).toBe(40_000);
    });

    it('a match found while the rows were waited for is in sight, though its view came with them', () => {
      const { scroll, seen, text } = opened();
      text.receive(bytesAbout(0, 0));
      scroll(3_000);
      text.receive(answerTo(START, 0, 10_000));
      expect(text.rows()).toBeNull();
      const { asked } = text.beginFind(false);
      const offset = 2_400 + 100 * 8;

      text.receive({ ...movedTo(2_400, asked), anchor: 2_400 }, { column: 0, offset });

      expect(seen()?.top).toBeLessThanOrEqual(offset);
      expect(seen()?.bottom).toBeGreaterThan(offset);
    });

    it('a place gone to after the match is the one shown, though the match is among its rows', () => {
      const { scroll, text, top } = opened();
      text.receive(bytesAbout(0, 0));
      scroll(3_000);
      text.receive(answerTo(START, 0, 10_000));
      text.beginFind(false);
      const { asked } = text.awaitGoTo();

      text.receive(movedTo(40_000, asked), { column: 0, offset: 40_000 + 100 * 8 });

      expect(top()).toBe(40_000);
    });

    it.each([false, true])('a mode left before the rows about the place came does not lose it (%s)', (isSeen) => {
      const { asked, scroll, text, top } = opened();
      text.receive(bytesAbout(0, 0));
      scroll(3_000);
      text.receive(answerTo(START, 0, 10_000));
      expect(text.rows()).toBeNull();
      asked.length = 0;
      if (isSeen) {
        text.leave();
      }

      // The core did not hear of the place before the mode.
      text.receive(bytesAbout(8_000, 0));

      expect(text.rows()).toBeNull();
      expect(asked).toEqual([{ at: { kind: 'offset', offset: 2_400 }, before: 96 }]);
      text.receive(bytesAbout(2_400, 96, { answers: 1_000 }));
      expect(top()).toBe(2_400);
    });

    it('bytes scrolled down come back though their text is seen whole', () => {
      const text = createSlidingText(() => Promise.resolve(true));
      const made = { bytes: Array.from({ length: 15 }, () => 60), windowBytes: 1 << 20 };
      const { scroll, top } = layOut(text, () => VIEW);
      text.receive(madeBytes(made, START, 0));
      scroll(30 * LINE);
      expect(top()).toBe(480);

      text.receive(windowAbout(made, { kind: 'offset', offset: 480 }, 96));
      expect(top()).toBe(0);
      text.receive(madeBytes(made, { kind: 'offset', offset: 480 }, 96));

      expect(top()).toBe(480);
    });

    it('the end of a text of short lines comes back though its bytes cannot begin there', () => {
      const text = createSlidingText(() => Promise.resolve(true));
      const made = { bytes: Array.from({ length: 200 }, () => 3), windowBytes: 1 << 20 };
      const { top } = layOut(text, () => VIEW);
      text.receive(windowAbout(made, START, 0));
      text.onKey('End');
      expect(top()).toBe(540);

      text.receive(madeBytes(made, { kind: 'offset', offset: 540 }, 96));
      expect(top()).toBe(288);
      text.receive(windowAbout(made, { kind: 'offset', offset: 540 }, 96));

      expect(top()).toBe(540);
    });

    it('the row that holds the place is the one its rows came with', () => {
      const { scroll, text, top } = opened();
      scroll(301 * LINE);
      text.receive(numbered(answerTo({ kind: 'offset', offset: 2_408 }, 96, 10_000)));
      expect(top()).toBe(2_408);
      text.receive(bytesAbout(8_000, 0));
      text.receive(bytesAbout(2_408, 96, { answers: 1_000 }));
      expect(top()).toBe(2_400);

      text.receive(answerTo({ kind: 'offset', offset: 2_408 }, 96, 10_000));

      expect(top()).toBe(2_408);
    });

    it('a place gone to that was left is not gone to with another mode', () => {
      const { scroll, text, top } = opened();
      const { asked } = text.awaitGoTo();
      scroll(200);
      text.receive({ ...answerTo(START, 0, 10_000), answers: asked, gone: asked });
      expect(top()).toBe(80);

      text.receive(bytesAbout(0, 0, { answers: asked, gone: asked }));

      expect(top()).toBe(80);
    });

    it('a place gone to as another mode was shown counts, not the row that was at the top', () => {
      const { asked, scroll, text, top } = opened();
      scroll(3_000);
      asked.length = 0;

      text.leave();
      text.receive(bytesAbout(40_000, 96, { answers: 900, gone: 900 }));

      expect(top()).toBe(40_000);
      expect(asked).toEqual([]);
    });

    it('a file that shrank is shown at its end', () => {
      const { answer, seen, text } = opened();
      text.jump(END);
      answer();

      text.receive(answerTo(END, 96, 300));

      expect(seen()).toMatchObject({ bottom: 299 * 8 });
    });

    it('a place found that is in sight scrolls nothing', () => {
      const { scroll, text, top, writes } = opened();
      scroll(40);
      const before = writes();

      text.receive(movedTo(0, 1), { column: 0, offset: 80 });

      expect(top()).toBe(16);
      expect(writes()).toBe(before);
    });

    it('a place found is gone to once: numbers that come later scroll nothing', () => {
      const { scroll, text, top } = opened();
      const found = { column: 0, offset: 800 };
      const body = movedTo(0, 1);
      text.receive(body, found);
      scroll(-1_000);
      const before = top();

      text.receive(numbered(body), found);

      expect(top()).toBe(before);
    });

    it('a place found whose rows are not there yet waits for them', () => {
      const { text, top } = opened();
      const found = { column: 0, offset: 40_000 };

      text.receive(answerTo(START, 0, 10_000), found);
      expect(top()).toBe(0);
      text.receive(movedTo(40_000, 1), found);

      expect(top()).toBe(40_000 - 7 * 8);
    });

    it('marks that come alone move nothing', () => {
      const { scroll, text, top, writes } = opened();
      scroll(1_010);
      const [before, written] = [top(), writes()];
      const body = answerTo(START, 0, 10_000);

      text.receive({ ...body, rows: body.rows.map((row) => ({ ...row, marks: [[0, 1]] })) });

      expect(text.rows()?.[0]?.marks).toEqual([[0, 1]]);
      expect(top()).toBe(before);
      expect(writes()).toBe(written);
    });

    it.each<readonly [string, (laid: ReturnType<typeof opened>) => void]>([
      [
        'a scroll',
        ({ scroll }): void => {
          scroll(1_010);
        },
      ],
      [
        'a key',
        ({ text }): void => {
          text.onKey('ArrowDown');
        },
      ],
      [
        'a scroll that a resize comes after',
        ({ scroll, text }): void => {
          scroll(1_010);
          text.onResized();
        },
      ],
      [
        'a scroll before a place that was refused',
        ({ scroll, text }): void => {
          scroll(1_010);
          text.awaitGoTo().forget();
        },
      ],
    ])('a place gone to does not pull the text back after %s', (_, move) => {
      const laid = opened();
      const { answer, asked, text, top } = laid;
      const { asked: number } = text.awaitGoTo();

      move(laid);
      const at = top();

      // The core is told at once where the text is, so that it waits no more.
      expect(asked).toEqual([{ at: { kind: 'offset', offset: at }, before: expect.any(Number) as number }]);
      // Its word may be on the way already.
      text.receive(movedTo(40_000, number));

      expect(top()).toBe(at);
      answer();
      expect(top()).toBe(at);
    });

    it('a search ends the wait for a place too', () => {
      const { text, top } = opened();
      const { asked: number } = text.awaitGoTo();

      text.beginFind(false);
      text.receive(movedTo(40_000, number));

      expect(top()).toBe(0);
    });

    it('a selection ends the wait for a place too, and the core is told once', () => {
      const { asked, text, top } = opened();
      const { asked: number } = text.awaitGoTo();

      text.endWait(false);
      text.endWait(false);

      expect(asked).toEqual([{ at: { kind: 'offset', offset: 0 }, before: expect.any(Number) as number }]);
      text.receive(movedTo(40_000, number));
      expect(top()).toBe(0);
    });

    it('what the core ends by itself it is not told of', () => {
      const { asked, text, top } = opened();
      const { asked: number } = text.awaitGoTo();

      text.endWait(true);

      expect(asked).toEqual([]);
      text.receive(movedTo(40_000, number));
      expect(top()).toBe(0);
    });

    it('without a place waited for the core is told nothing', () => {
      const { asked, text } = opened();

      text.endWait(false);

      expect(asked).toEqual([]);
    });

    const HELD: readonly (readonly [string, (laid: ReturnType<typeof opened>) => void])[] = [
      [
        'a scroll of a few pixels',
        ({ scroll }): void => {
          scroll(5);
        },
      ],
      [
        '⌥→',
        ({ text }): void => {
          text.onKey('ArrowRight', true);
        },
      ],
      [
        '↑ at the start of the file',
        ({ text }): void => {
          text.onKey('ArrowUp');
        },
      ],
      [
        'a press or ⌘A',
        ({ text }): void => {
          text.endWait(false);
        },
      ],
    ];

    it.each(HELD)('telling the core where the text is never freezes it: %s', (_, move) => {
      const laid = opened();
      const { answer, asked, seen, text } = laid;
      text.awaitGoTo();
      move(laid);
      // The core has nothing but the rows it holds.
      answer();

      text.jump(END);
      answer();

      expect(asked.at(-1)).toMatchObject({ at: END });
      expect(seen()).toMatchObject({ bottom: 9_999 * 8, bottomPart: 1 });
    });

    it('a place left that comes to the very row at the top is drawn, and asks nothing', () => {
      const { answer, asked, scroll, text, top } = opened();
      text.jump({ kind: 'fraction', of: 5_000 });
      answer();
      const { asked: number } = text.awaitGoTo();
      scroll(5);
      const count = asked.length;

      text.receive(movedTo(40_000, number, 10));

      expect(top()).toBe(40_000);
      expect(asked).toHaveLength(count);
      text.jump(END);
      expect(asked.at(-1)).toMatchObject({ at: END });
    });

    it('a search takes the place of what was asked for, and ends no wait of its own', () => {
      const { answer, asked, seen, text, top } = opened();
      text.jump(END);

      text.beginFind(false);
      expect(asked.map(({ at }) => at)).toEqual([END, { kind: 'offset', offset: 0 }]);
      answer();
      expect(top()).toBe(0);
      text.jump(END);
      expect(asked).toHaveLength(2);
      answer();
      answer();

      expect(asked).toHaveLength(3);
      expect(seen()).toMatchObject({ bottom: 9_999 * 8, bottomPart: 1 });
    });

    it('a search that finds nothing, begun before the end was there, keeps no key from working', () => {
      const { asked, seen, text } = opened();
      text.jump(END);

      const { asked: number } = text.beginFind(false);
      text.jump(END);
      // The rows about the one at the top are those held; with them comes that nothing was found.
      text.receive({ ...answerTo(START, 0, 10_000), answers: number });
      expect(asked.at(-1)?.at).toEqual(END);
      text.receive({ ...answerTo(END, 96, 10_000), answers: number + 1 });

      expect(seen()).toMatchObject({ bottom: 9_999 * 8, bottomPart: 1 });
      expect(asked).toHaveLength(3);
    });

    it.each<readonly ['End' | 'Home', (text: SlidingText) => void]>([
      [
        'End',
        (text): void => {
          text.endWait(true);
        },
      ],
      [
        'Home',
        (text): void => {
          text.endWait(false);
        },
      ],
    ])('%s takes no rows of a place gone to that was left since for its own', (key, leave) => {
      const { answer, asked, scroll, seen, text, top } = opened();
      text.jump({ kind: 'fraction', of: 1_000 });
      answer();
      scroll(5);
      const before = seen();
      text.onKey(key);
      const { asked: number } = text.awaitGoTo();
      leave(text);

      // The core read the place gone to in place of the jump, and does not say that it was gone to.
      text.receive({ ...answerTo({ kind: 'offset', offset: 40_000 }, 96, 10_000), answers: number });

      expect(seen()).toEqual(before);
      expect(asked.slice(2)).toEqual([{ at: { kind: 'offset', offset: top() }, before: 96 }]);
    });

    it('a jump that still waited as the place was gone to does not take the text from there', () => {
      const { answer, asked, text, top } = opened();
      text.jump(END);
      text.jump({ kind: 'fraction', of: 5_000 });
      const { asked: number } = text.awaitGoTo();

      // The rows of the end come, and the jump that waited goes out after the go to.
      answer();
      expect(asked.at(-1)).toEqual({ at: { kind: 'fraction', of: 5_000 }, before: 96, fills: true });
      text.receive(movedTo(8_000, number));
      expect(top()).toBe(8_000);
      answer();

      expect(top()).toBe(8_000);
    });

    it('the rows of a file read again do not answer what was asked for since', () => {
      const { answer, asked, seen, text } = opened();
      text.jump(END);

      text.receive({ ...answerTo({ kind: 'start' }, 0, 10_000), read: 2 });
      expect(asked).toHaveLength(1);
      answer();

      expect(seen()).toMatchObject({ bottom: 9_999 * 8, bottomPart: 1 });
    });

    it.each<readonly [string, (laid: ReturnType<typeof opened>, place: 'End' | 'Home') => void]>([
      [
        'keys',
        ({ text }, key): void => {
          text.onKey(key);
        },
      ],
      [
        'the bar',
        ({ text }, key): void => {
          text.bar.onGrab();
          text.bar.onMove(key === 'End' ? 1 : 0);
          text.bar.onDrop();
        },
      ],
    ])('the end, the start and the end again before an answer come to the end, by %s', (_, go) => {
      const laid = opened();
      const { answer, asked, seen } = laid;

      go(laid, 'End');
      go(laid, 'Home');
      go(laid, 'End');
      for (let turn = 0; turn < 4; turn += 1) {
        answer();
      }

      expect(seen()).toMatchObject({ bottom: 9_999 * 8, bottomPart: 1 });
      expect(asked.length).toBeLessThanOrEqual(2);
    });

    it.each<readonly [string, (laid: ReturnType<typeof opened>) => void, object]>([
      [
        'End',
        ({ text }): void => {
          text.onKey('End');
        },
        { bottom: 9_999 * 8, bottomPart: 1 },
      ],
      [
        'Home',
        ({ text }): void => {
          text.onKey('Home');
        },
        { top: 0, topPart: 0 },
      ],
      [
        'the bar',
        ({ text }): void => {
          text.bar.onGrab();
          text.bar.onMove(1);
          text.bar.onDrop();
        },
        { bottom: 9_999 * 8, bottomPart: 1 },
      ],
    ])('the rows that the core was told the text is at are no answer to %s', (_, go, wished) => {
      const laid = opened();
      const { answer, asked, scroll, seen, text } = laid;
      text.jump({ kind: 'fraction', of: 5_000 });
      answer();
      text.awaitGoTo();
      // The core is told where the text is: the rows about it are others than those shown.
      scroll(10 * LINE);
      expect(asked).toHaveLength(2);

      go(laid);
      answer();
      answer();

      expect(seen()).toMatchObject(wished);
      expect(asked).toHaveLength(3);
    });

    it.each(PLAYED)('whatever is done and answered, nothing is lost and every row is reached (%i)', async (seed) => {
      expect(await play(seed)).toEqual([]);
    });

    it.each(MIXED)('so it is with the bytes shown in turn, and there and back is the same row (%i)', async (seed) => {
      expect(await play(seed, true)).toEqual([]);
    });

    it('a place that was refused is waited for no more', () => {
      const { asked, scroll, text, top } = opened();
      const { asked: older } = text.awaitGoTo();
      const { forget } = text.awaitGoTo();
      forget();

      // The one before it goes on.
      text.receive(movedTo(40_000, older));
      expect(top()).toBe(40_000);
      scroll(200);

      expect(asked).toEqual([]);
    });

    it('rows that only fill a view that grew keep the wait, and those of a scroll end it', () => {
      let view = VIEW;
      const { answer, asked, scroll, text, top } = opened(10_000, true, () => view);
      text.jump({ kind: 'fraction', of: 5_000 });
      answer();
      const { asked: number } = text.awaitGoTo();

      view = 4_000;
      text.onResized();

      expect(asked.at(-1)).toMatchObject({ fills: true });
      answer();
      text.receive(movedTo(8_000, number));
      expect(top()).toBe(8_000);

      text.awaitGoTo();
      scroll(2_000);

      expect(asked.at(-1)).not.toHaveProperty('fills');
    });

    it('a thumb that is not moved asks nothing', () => {
      const { asked, text } = opened();

      text.bar.onGrab();
      text.bar.onDrop();

      expect(asked).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it.each([33, 380, 1_111])('from end to end by steps of %i px every row is met once and in order', (step) => {
      const { answer, asked, scroll, seen } = opened();
      const met: number[] = [0];
      let guard = 0;

      while (seen()?.bottom !== 9_999 * 8 || seen()?.bottomPart !== 1) {
        const before = seen();
        scroll(step);
        const after = seen();
        // The rows seen now go on from those seen before.
        expect(after?.top).toBeLessThanOrEqual((before?.bottom ?? 0) + 8 + Math.max(0, step - VIEW));
        while ((met.at(-1) ?? 0) * 8 < (after?.bottom ?? 0)) {
          met.push((met.at(-1) ?? 0) + 1);
        }
        const place = seen();
        answer();
        expect(seen()).toMatchObject({ past: place?.past, top: place?.top });
        expect((guard += 1)).toBeLessThan(10_000);
      }

      expect(met).toHaveLength(10_000);
      expect(asked.length).toBeLessThan(250);
    });

    it.each([
      [
        'with the opening between',
        (text: SlidingText): void => {
          text.leave();
        },
      ],
      ['at once', (): void => undefined],
    ])('a row that begins inside a row of bytes is the one at the top again when the text is back, %s', (_, leave) => {
      const { scroll, text, top } = opened();
      scroll(13 * LINE);
      expect(top()).toBe(104);

      leave(text);
      text.receive(bytesAbout(0, 0));
      expect(top()).toBe(96);
      leave(text);
      text.receive(answerTo(START, 0, 10_000));

      expect(top()).toBe(104);
    });

    it.each([
      ['Home', (text: SlidingText): unknown => text.onKey('Home'), 0],
      [
        'a place gone to',
        (text: SlidingText): void => {
          const { asked } = text.awaitGoTo();

          text.receive(bytesAbout(96, 6, { answers: asked, gone: asked }));
        },
        96,
      ],
    ])('after %s in the bytes the text begins there, not where it was', (_, go, place) => {
      const { scroll, text, top } = opened();
      scroll(place === 0 ? LINE : 13 * LINE);
      text.receive(bytesAbout(0, 0));

      go(text);
      const { gone } = place === 0 ? { gone: 0 } : { gone: 1 };
      text.receive({ ...answerTo(START, 0, 10_000), gone });

      expect(top()).toBe(place);
    });

    it('bytes that were scrolled away from say the place of the text', () => {
      const { scroll, text, top } = opened();
      scroll(13 * LINE);
      text.receive(bytesAbout(0, 0));
      scroll(LINE);

      text.receive(answerTo(START, 0, 10_000));

      expect(top()).toBe(112);
    });

    it('the numbers of the lines have no more room after the bytes than before', () => {
      const { text } = opened();

      text.receive(bytesAbout(0, 0));
      expect(text.digits()).toBe(8);
      text.receive(answerTo(START, 0, 10_000));

      expect(text.digits()).toBe(4);
    });

    it('goes back to the start as well', () => {
      const { answer, scroll, text, top } = opened();
      text.jump(END);
      answer();
      let guard = 0;

      while (top() !== 0 || text.rows()?.[0]?.offset !== 0) {
        const before = top();
        scroll(-380);
        expect(top()).toBe(Math.max(0, before - 19 * 8));
        answer();
        expect((guard += 1)).toBeLessThan(1_000);
      }
    });

    it('the keys go by a line and a page less a line, and to the ends of the file', () => {
      const { answer, asked, text, top } = opened();

      text.onKey('ArrowDown');
      expect(top()).toBe(8);
      text.onKey('PageDown');
      expect(top()).toBe(20 * 8);
      text.onKey('PageUp');
      text.onKey('ArrowUp');
      expect(top()).toBe(0);
      expect(text.onKey('End')).toBe(true);
      answer();
      expect(asked).toEqual([{ at: END, before: 96 }]);
      text.onKey('Home');
      expect(asked[1]).toEqual({ at: START, before: 96 });
      expect(text.onKey('ArrowLeft')).toBe(false);
    });

    it('the thumb follows the pointer until the place is there', () => {
      const { answer, asked, text } = opened();
      const { length } = text.bar.thumb() ?? { length: 0 };

      text.bar.onGrab();
      text.bar.onMove(0.5);
      expect(asked[0]?.at).toEqual({ kind: 'fraction', of: Math.round(0.5 * (1 - length) * 10_000) });
      expect(text.bar.thumb()?.from).toBeCloseTo(0.5 * (1 - length));
      text.bar.onMove(1);
      text.bar.onDrop();
      expect(text.bar.thumb()?.from).toBe(1 - length);
      answer();
      answer();

      expect(asked[1]?.at).toEqual(END);
      const thumb = text.bar.thumb();
      expect((thumb?.from ?? 0) + (thumb?.length ?? 0)).toBe(1);
      expect(asked).toHaveLength(2);
    });

    it('has no thumb when the whole file is seen', () => {
      expect(opened(5).text.bar.thumb()).toBeNull();
    });

    it('a place gone to comes to the top, though the rows held had it already', () => {
      const { asked, text, top } = opened();
      const { asked: number } = text.awaitGoTo();

      // Rows about line 101, which hold the one at the top.
      text.receive(movedTo(800, number));

      expect(top()).toBe(800);
      expect(asked).toEqual([]);
    });

    it('the place the core knows already is gone to again, and from afar', () => {
      const { scroll, text, top } = opened();
      scroll(1_010);

      text.receive(movedTo(0, text.awaitGoTo().asked));
      expect(top()).toBe(0);
      text.receive(movedTo(40_000, text.awaitGoTo().asked));

      expect(top()).toBe(40_000);
    });

    it('a resize is no move of the user’s', () => {
      const { asked, scroll, text, top } = opened();
      scroll(1_010);
      const { asked: number } = text.awaitGoTo();
      text.onResized();

      text.receive(movedTo(40_000, number));

      expect(top()).toBe(40_000);
      expect(asked).toEqual([]);
    });

    it('a place found comes a third from the top, wherever the text was scrolled to', () => {
      const { scroll, text, top } = opened();
      scroll(1_010);

      text.receive(movedTo(40_000, 1), { column: 0, offset: 40_000 });

      // 400 px of 20 px rows: a third is 133 px, and the row of the top is cut.
      expect(top()).toBe(40_000 - 7 * 8);
    });

    it('the same place found again is gone to again', () => {
      const { scroll, text, top } = opened();
      const found = { column: 0, offset: 800 };
      text.receive(movedTo(0, text.beginFind(false).asked), found);
      const at = top();
      scroll(-1_000);

      text.receive(movedTo(0, text.beginFind(true).asked), found);

      expect(at).toBe(800 - 7 * 8);
      expect(top()).toBe(at);
    });

    it('a search begins at the row at the top, unless that is the place already or it goes on', async () => {
      const { asked, scroll, text } = opened();
      await expect(text.beginFind(false).begun).resolves.toBe(true);
      expect(asked).toEqual([]);

      scroll(1_010);
      text.beginFind(true);
      expect(asked).toEqual([]);
      await expect(text.beginFind(false).begun).resolves.toBe(true);

      expect(asked).toEqual([{ at: { kind: 'offset', offset: 400 }, before: 96 }]);
    });

    it('a mark deep in a high row is what comes into sight', () => {
      const text = createSlidingText(() => Promise.resolve(true));
      const { seen } = layOut(
        text,
        () => VIEW,
        () => 3_000,
        0,
        () => ({ height: LINE, inRow: 2_000 }),
      );
      text.receive(answerTo(START, 0, 3));

      text.receive({ ...answerTo(START, 0, 3), gone: 1 }, { column: 900, offset: 8 });

      expect(seen()?.top).toBe(8);
      expect(seen()?.past).toBeCloseTo(2_000 - VIEW / 3);
    });

    it('tells at rest which row is at the top, after a jump inside the rows held too', () => {
      const { rest, rested, scroll, text, top } = resting();

      rest();
      scroll(3 * LINE);
      rest();
      text.onKey('End');
      rest();

      expect(rested).toEqual([0, 24, top()]);
      expect(top()).toBeGreaterThan(1_000);
    });

    it('a resize keeps the row at the top', () => {
      const { scroll, text, top } = opened();
      scroll(1_010);
      const before = top();

      text.onResized();

      expect(top()).toBe(before);
    });
  });
});
