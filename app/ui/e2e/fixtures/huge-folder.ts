import type { EntryView, PanelId } from '../../src/ipc/bindings.generated';

/** A folder of `total` rows in one panel, listed by `windowed` in core-mock.ts as the rows are asked for. */
export type HugeFolder = { panel: PanelId; total: number };

/** The huge folder of the tests: 100 000 rows in the left panel. */
export const HUGE: HugeFolder = { panel: 'left', total: 100_000 };

/** The row of a huge folder at `index`: `file-000000.txt`, `index × 1 024` bytes, a fixed date. */
export const hugeRow = (index: number): EntryView => ({
  extension: 'txt',
  hidden: false,
  id: 1000 + index,
  kind: 'file',
  modified: 1_700_000_000,
  name: `file-${String(index).padStart(6, '0')}.txt`,
  selected: false,
  size: { bytes: index * 1024, kind: 'bytes' },
});
