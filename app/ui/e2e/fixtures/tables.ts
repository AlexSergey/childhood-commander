import type { ViewerView } from '../../src/ipc/bindings.generated';

import { tableBody, textBody } from '../../src/test/fixtures';
import { text } from './browse';
import { viewOf } from './viewer';

const MARKUP = '<b onclick="alert(1)">bold</b>';
const WARES = ['Oak chair', 'Pine table', 'Lamp', 'Glass vase'];

/** 3 000 wares: one with markup and a line end in its name, one with no price. */
export const PRICES: readonly (readonly string[])[] = Array.from({ length: 3_000 }, (_, row) => [
  row === 2 ? MARKUP : row === 4 ? 'two\nlines' : `${WARES[row % 4] ?? ''} ${String(row + 1)}`,
  row === 3 ? '' : (((row * 7_919) % 10_007) / 100).toFixed(2),
  String((row * 31) % 400),
  row === 2_500 ? 'the Needle is here' : `Shelf ${String(row % 12)}, a long note that is cut where its column ends`,
  ...Array.from({ length: 26 }, (_cell, column) => `r${String(row)} c${String(column)}`),
]);

/** `notes.txt` as the table of `PRICES`; `tabling` of the mock makes its rows. */
export const pricesTable: ViewerView = viewOf({
  body: tableBody({
    columns: [
      { name: 'Name', numeric: false, width: 32 },
      { name: 'Price', numeric: true, width: 6 },
      { name: 'In stock', numeric: true, width: 8 },
      { name: 'Note', numeric: false, width: 40 },
      ...Array.from({ length: 26 }, (_, column) => ({ name: `Column ${String(column)}`, numeric: false, width: 9 })),
    ],
  }),
  mode: 'table',
  modes: ['table', 'text', 'hex', 'info'],
  name: 'prices.csv',
});

/** A file with a table's name that is none: its text, and why. */
export const noTable: ViewerView = viewOf({
  body: textBody({
    rows: [{ end: 5, line: 1, marks: [], offset: 0, start: null, text: 'alone' }],
    size: 5,
  }),
  mode: 'text',
  modes: ['text', 'hex', 'info'],
  name: 'prices.csv',
  notes: [text('core.viewer.note.not-csv')],
});
