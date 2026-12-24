import type { TextBody, TextRow } from '../ipc/bindings.generated';
import type { EndedHexRow, HexWindow } from './hex-window';
import type { FoundPlace } from './sliding-rows';

/** What slides: the rows of a text or those of bytes. */
export type ShownBody = HexWindow | TextBody;

export type ShownRows = readonly EndedHexRow[] | readonly TextRow[];

export const isHex = (body: ShownBody): body is HexWindow => !('encoding' in body);

export const isHexRows = (rows: ShownRows): rows is readonly EndedHexRow[] => rows.every((row) => 'bytes' in row);

export const isTextRows = (rows: ShownRows): rows is readonly TextRow[] => rows.every((row) => 'line' in row);

/** The least room for the numbers: most texts have fewer lines, so none moves as its numbers come. */
const LINE_DIGITS = 4;

/** An offset has eight digits at least, as many as up to 4 GiB have. */
const OFFSET_DIGITS = 8;

const isSameMarks = (one: TextRow['marks'], other: TextRow['marks']): boolean =>
  one.length === other.length && one.every(([from, to], index) => from === other[index]?.[0] && to === other[index][1]);

/**
 * Whether two texts draw the same: the rows of one reading of the file, their lines, marks and places in its whole
 * text, and what is said of it.
 */
const isSameText = (one: TextBody, other: TextBody): boolean =>
  one.anchor === other.anchor &&
  one.read === other.read &&
  one.size === other.size &&
  one.encoding === other.encoding &&
  one.guessed === other.guessed &&
  one.endings === other.endings &&
  one.language === other.language &&
  one.whole === other.whole &&
  one.rows.length === other.rows.length &&
  one.rows.every((row, index) => {
    const against = other.rows[index];

    return (
      row.offset === against?.offset &&
      row.end === against.end &&
      row.text === against.text &&
      row.line === against.line &&
      row.start === against.start &&
      isSameMarks(row.marks, against.marks)
    );
  });

const isSameHex = (one: HexWindow, other: HexWindow): boolean =>
  one.anchor === other.anchor &&
  one.read === other.read &&
  one.size === other.size &&
  one.rows.length === other.rows.length &&
  one.rows.every(({ bytes, marks, offset }, index) => {
    const against = other.rows[index];

    return (
      offset === against?.offset &&
      bytes.length === against.bytes.length &&
      bytes.every((byte, at) => byte === against.bytes[at]) &&
      isSameMarks(marks, against.marks)
    );
  });

/** Whether both draw the same; a text and bytes never do. */
export const isSame = (one: ShownBody, other: ShownBody): boolean => {
  if (isHex(one)) {
    return isHex(other) && isSameHex(one, other);
  }

  return !isHex(other) && isSameText(one, other);
};

export const hasRow = ({ rows }: ShownBody, point: FoundPlace): boolean =>
  rows.some(({ offset }) => offset === point.offset);

/** How many digits the numbers of its lines have room for, or the offsets of its rows, up to the end of the file. */
export const digitsOf = (body: ShownBody): number =>
  isHex(body)
    ? Math.max(OFFSET_DIGITS, body.size.toString(16).length)
    : Math.max(LINE_DIGITS, String(body.rows.findLast(({ line }) => line !== null)?.line ?? '').length);
