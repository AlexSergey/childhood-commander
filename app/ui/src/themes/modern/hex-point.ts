import type { HexPoint } from '../../logic/hex-selection';

import { byteAt, BYTES_WIDTH, endAt } from './hex-columns';
import { rowAt, within } from './point-at';

/** How many characters a full row has. */
const CHARACTERS = 16;

/**
 * The byte at a point of the screen; above, below and beside the rows that are seen in `element` the one nearest to it.
 * `null` when there are no rows. Both panes are as wide in every row, so it is counted by their width.
 */
export const hexPointAt = (element: HTMLElement, x: number, y: number): HexPoint | null => {
  const view = element.getBoundingClientRect();
  const row = rowAt(
    [...element.querySelectorAll<HTMLElement>('.mk-text-row')],
    within(y, view.top + 1, view.bottom - 1),
  );
  const [, bytes, characters] = row?.children ?? [];

  if (row === undefined || bytes === undefined || characters === undefined) {
    return null;
  }
  const offset = Number(row.dataset.offset ?? 0);
  const pairs = bytes.getBoundingClientRect();
  const text = characters.getBoundingClientRect();
  const column = ((x - pairs.left) / pairs.width) * BYTES_WIDTH;
  const character = within(((x - text.left) / text.width) * CHARACTERS, 0, CHARACTERS);
  const isInText = x > (pairs.right + text.left) / 2;

  return {
    byte: offset + (isInText ? Math.min(Math.floor(character), CHARACTERS - 1) : byteAt(column)),
    ends: { bytes: offset + endAt(column), text: offset + Math.round(character) },
    pane: isInText ? 'text' : 'bytes',
  };
};
