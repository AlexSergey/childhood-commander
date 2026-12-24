import type { FindState, HexBody, HexRow } from '../ipc/bindings.generated';
import type { HexRowModel, TextMarkModel } from './models';

import { hexRowOf } from './hex-selection';

/** A row of bytes with its end, as the rows of a text have it. */
export type EndedHexRow = HexRow & { readonly end: number };

/** The bytes shown as rows that slide as those of a text do. */
export type HexWindow = Omit<HexBody, 'rows'> & { readonly rows: readonly EndedHexRow[] };

type FoundMatch = Extract<FindState, { kind: 'found' }>;

export const hexWindow = (body: HexBody): HexWindow => ({
  ...body,
  rows: body.rows.map((row) => ({ ...row, end: row.offset + row.bytes.length })),
});

/** The row that a match found begins in. */
export const foundRow = ({ offset }: FoundMatch): number => hexRowOf(offset);

/** A mark cut where the match found begins and ends: matches that overlap or lie in one mark are one. */
const cut = (from: number, to: number, current: readonly [number, number]): readonly TextMarkModel[] => {
  const first = Math.max(from, current[0]);
  const last = Math.min(to, current[1]);

  return first >= last
    ? [{ current: false, from, to }]
    : [
        { current: false, from, to: first },
        { current: true, from: first, to: last },
        { current: false, from: last, to },
      ].filter((mark) => mark.from < mark.to);
};

/** A row as it is drawn, but for what is selected in it. */
export const drawnHexRow = (
  { bytes, marks, offset, text }: HexRow,
  found: FoundMatch | null,
): Omit<HexRowModel, 'selected'> => ({
  bytes,
  marks: marks.flatMap(([from, to]) =>
    cut(from, to, found === null ? [0, 0] : [found.offset - offset, found.to.offset - offset]),
  ),
  offset,
  text,
});
