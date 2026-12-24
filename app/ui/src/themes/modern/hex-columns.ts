/** The bytes of a row from `from` to before `to`. */
type Run = { readonly from: number; readonly to: number };

/** How many bytes a row and each of its two groups have. */
const ROW = 16;
const GROUP = 8;

/** Two digits and the space after them. */
const PAIR = 3;

/** How many characters wide the bytes of a full row are: a space more is between the groups, none after the last. */
export const BYTES_WIDTH = ROW * PAIR;

const columnOf = (byte: number): number => byte * PAIR + (byte >= GROUP ? 1 : 0);

/** The bytes of a row as they are drawn: `4D 5A`, in two groups. */
export const bytesText = (bytes: readonly number[]): string =>
  bytes
    .map((byte, index) => `${index === GROUP ? ' ' : ''}${byte.toString(16).toUpperCase().padStart(2, '0')}`)
    .join(' ');

/** Where a run of bytes is in `bytesText`: with what is between its bytes, and nothing beside them. */
export const byteColumns = <Part extends Run>(run: Part): Part => ({
  ...run,
  from: columnOf(run.from),
  to: columnOf(run.to - 1) + 2,
});

/** The byte drawn at `column`, which may lie between two characters; the space after a byte is its own. */
export const byteAt = (column: number): number =>
  Math.min(Math.max(Math.floor((column < columnOf(GROUP) ? column : column - 1) / PAIR), 0), ROW - 1);

/** The end between two bytes nearest to `column`: before the first half of a byte and after the other. */
export const endAt = (column: number): number => {
  const byte = byteAt(column);

  return column < columnOf(byte) + 1 ? byte : byte + 1;
};
