import type { BreakdownLine, BreakdownView, Snapshot } from '../../src/ipc/bindings.generated';

import { browseSnapshot, text } from './browse';

// The breakdown of the folder `docs` on the mocked core: its views as the core sends them.

const line = (
  id: number,
  kind: BreakdownLine['kind'],
  name: string,
  size: BreakdownLine['size'],
  share: number,
): BreakdownLine => ({
  kind,
  line: id,
  name,
  share,
  size,
});

const title = (name: string): BreakdownView['title'] =>
  text('core.breakdown.title', { name: { kind: 'text', value: name } });

const counted = (bytes: number): BreakdownLine['size'] => ({ bytes, kind: 'counted', partial: false });

/** The line id of the folder `inner`. */
export const INNER_LINE = 1;

/** `docs`: the folder `inner` (600), `big.bin` (300) and `notes.txt` (100), all counted. */
export const DOCS_BREAKDOWN: BreakdownView = {
  lines: [
    line(INNER_LINE, 'folder', 'inner', counted(600), 600),
    line(0, 'file', 'big.bin', { bytes: 300, kind: 'bytes' }, 300),
    line(2, 'file', 'notes.txt', { bytes: 100, kind: 'bytes' }, 100),
  ],
  note: null,
  others: null,
  panel: 'left',
  segments: ['docs'],
  title: title('docs'),
  total: counted(1000),
};

/** `docs/inner`: one file, `c.txt` (600). */
export const INNER_BREAKDOWN: BreakdownView = {
  lines: [line(0, 'file', 'c.txt', { bytes: 600, kind: 'bytes' }, 1000)],
  note: null,
  others: null,
  panel: 'left',
  segments: ['docs', 'inner'],
  title: title('inner'),
  total: counted(600),
};

/** `docs` while `inner` is still counted: its line and the total say so. */
export const COUNTING_BREAKDOWN: BreakdownView = {
  ...DOCS_BREAKDOWN,
  lines: [
    line(INNER_LINE, 'folder', 'inner', { kind: 'counting' }, 0),
    line(0, 'file', 'big.bin', { bytes: 300, kind: 'bytes' }, 750),
    line(2, 'file', 'notes.txt', { bytes: 100, kind: 'bytes' }, 250),
  ],
  total: { kind: 'counting' },
};

/** The browse snapshot with `view` open over the left panel. */
export const breakdownSnapshot = (view: BreakdownView): Snapshot => ({ ...browseSnapshot(), breakdown: view });
