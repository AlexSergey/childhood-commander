import type { TextBody, TextRow } from '../ipc/bindings.generated';
import type { HexWindow } from '../logic/hex-window';
import type { LaidRows, RowsArea, SheetDrawing } from '../logic/rows-sheet';
import type { FilePlace, SeenRows } from '../logic/sliding-rows';
import type { SlidingText } from '../logic/sliding-text';
import type { ShownRows } from '../logic/text-body';

import { hexWindow } from '../logic/hex-window';
import { hexBody, textBody } from './fixtures';

/** The height of one line. */
export const LINE = 20;

/** The rows of a text laid out as a kit does. */
export type LaidOut = {
  /** Scrolls as the wheel does. */
  readonly scroll: (by: number) => void;
  readonly seen: () => null | SeenRows;
  readonly top: () => number;
  /** How often the rows scrolled the view themselves. */
  readonly writes: () => number;
};

/** A made text: the bytes of each of its rows and how many of them a window may hold. */
export type MadeText = { readonly bytes: readonly number[]; readonly windowBytes: number };

/** A made row of numbers, the same at each run: each below the one it is given. */
export const numbersFrom = (seed: number): ((below: number) => number) => {
  let state = seed;

  return (below) => {
    state = (state * 48_271) % 2_147_483_647;

    return state % below;
  };
};

export const rowsOf = ({ bytes }: Pick<MadeText, 'bytes'>): readonly TextRow[] => {
  let end = 0;

  return bytes.map((length, index) => {
    const offset = end;
    end += length;

    return { end, line: null, marks: [], offset, start: null, text: String(index) };
  });
};

const anchorAt = (rows: readonly TextRow[], at: FilePlace, size: number): number => {
  const byte = {
    end: size,
    fraction: at.kind === 'fraction' ? Math.floor((size * at.of) / 10_000) : 0,
    offset: at.kind === 'offset' ? at.offset : 0,
    start: 0,
  }[at.kind];

  return Math.max(
    rows.findLastIndex(({ offset }) => offset <= byte),
    0,
  );
};

/** The window the core answers with: at most 256 rows and `windowBytes`, those above in half of them. */
export const windowAbout = (text: MadeText, at: FilePlace, before: number): TextBody => {
  const all = rowsOf(text);
  const size = all.at(-1)?.end ?? 0;
  const anchor = anchorAt(all, at, size);
  let [first, last, held] = [anchor, anchor + 1, text.bytes[anchor] ?? 0];
  const fits = (index: number, most: number): boolean =>
    last - first < 256 && index >= 0 && index < all.length && held + (text.bytes[index] ?? 0) <= most;
  const addAbove = (count: number, most: number): void => {
    for (let left = count; left > 0 && fits(first - 1, most); left -= 1) {
      first -= 1;
      held += text.bytes[first] ?? 0;
    }
  };

  addAbove(Math.min(before, 255), text.windowBytes / 2);
  while (fits(last, text.windowBytes)) {
    held += text.bytes[last] ?? 0;
    last += 1;
  }
  if (last === all.length) {
    addAbove(all.length, text.windowBytes);
  }

  return textBody({ anchor: all[anchor]?.offset ?? 0, rows: all.slice(first, last), size });
};

const BYTES = Array.from({ length: 16 }, () => 0);

/** The same for the bytes of the text, sixteen a row. */
export const bytesAbout = ({ bytes }: MadeText, at: FilePlace, before: number): HexWindow => {
  const size = bytes.reduce((sum, length) => sum + length, 0);
  const count = Math.ceil(size / 16);
  const byte = {
    end: size,
    fraction: at.kind === 'fraction' ? Math.floor((size * at.of) / 10_000) : 0,
    offset: at.kind === 'offset' ? at.offset : 0,
    start: 0,
  }[at.kind];
  const anchor = Math.max(Math.min(Math.floor(byte / 16), count - 1), 0);
  const first = Math.max(Math.min(anchor - Math.min(before, 255), count - 256), 0);

  return hexWindow(
    hexBody({
      anchor: anchor * 16,
      rows: Array.from({ length: Math.min(count - first, 256) }, (_, index) => {
        const offset = (first + index) * 16;

        return { bytes: BYTES.slice(0, size - offset), marks: [], offset, text: '' };
      }),
      size,
    }),
  );
};

/** The room above the first row held and under the last one. */
export const EDGE = 12;

/** Lays out the rows of `text` in a view of `view` pixels, each as high as `heightOf` its offset, with an `edge` around them. */
export const layOut = (
  text: SlidingText,
  view: () => number,
  heightOf: (offset: number) => number = () => LINE,
  edge = 0,
  mark: RowsArea['mark'] = () => null,
): LaidOut => {
  let scrollTop = 0;
  let writes = 0;
  let sheet: SheetDrawing = { above: 0, height: 0, stops: true };
  let rows: ShownRows = [];

  // As a browser does with a sheet that came to be lower.
  const clamp = (to: number): number => Math.max(0, Math.min(to, sheet.height - view()));
  const laid = (): LaidRows => {
    let height = edge;
    const all = rows.map(({ offset }) => {
      const row = { height: heightOf(offset), offset, top: height };
      height += row.height;

      return row;
    });

    return { height: height + edge, rows: all };
  };
  const area: RowsArea = {
    draw: (drawing): void => {
      sheet = drawing;
      scrollTop = clamp(scrollTop);
    },
    laid,
    line: () => LINE,
    mark,
    scrollAcross: () => undefined,
    scrollTo: (y): void => {
      writes += 1;
      scrollTop = clamp(y);
    },
    scrollTop: () => scrollTop,
    view,
  };

  // The kit has an area while there are rows, a new one after another mode.
  let isThere = false;

  text.subscribe(() => {
    const next = text.rows();

    if (next === null) {
      if (isThere) {
        isThere = false;
        rows = [];
        scrollTop = 0;
        text.onArea(null);
      }
    } else if (next !== rows) {
      rows = next;
      if (!isThere) {
        isThere = true;
        text.onArea(area);
      }
      text.onDrawn();
    }
  });

  // Measured apart from the sheet: what a user sees.
  const seen = (): null | SeenRows => {
    const from = scrollTop - (sheet.stops ? Math.min(sheet.above, scrollTop) : sheet.above);
    const all = laid().rows;
    const top = all.findLast((row) => row.top <= from) ?? all[0];
    const bottom = all.findLast((row) => row.top < from + view()) ?? all[0];
    const partOf = (row: { readonly height: number; readonly top: number }, y: number): number =>
      Math.min(Math.max((y - row.top) / row.height, 0), 1);

    return top === undefined || bottom === undefined
      ? null
      : {
          bottom: bottom.offset,
          bottomPart: partOf(bottom, from + view()),
          past: from - top.top,
          top: top.offset,
          topPart: partOf(top, from),
        };
  };

  return {
    scroll: (by): void => {
      if (!isThere) {
        return;
      }
      scrollTop = clamp(scrollTop + by);
      text.onScrolled();
    },
    seen,
    top: () => seen()?.top ?? -1,
    writes: () => writes,
  };
};
