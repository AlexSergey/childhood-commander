import type { TextPoint, TextRow } from '../ipc/bindings.generated';

/** A part of a row that is selected, in UTF-16 units. `lineEnd`: the row's end is selected too. */
export type SelectedPart = { readonly from: number; readonly lineEnd: boolean; readonly to: number };

/** What is selected in a text: all of it, or from where the selection began to where it was taken, in either order. */
export type TextSelection = { readonly all: true } | { readonly from: TextPoint; readonly to: TextPoint };

const isBefore = (one: TextPoint, other: TextPoint): boolean =>
  one.offset < other.offset || (one.offset === other.offset && one.column < other.column);

/** The two places in the file's order. */
export const ordered = (a: TextPoint, b: TextPoint): readonly [TextPoint, TextPoint] =>
  isBefore(b, a) ? [b, a] : [a, b];

/** The part of a row that is selected; `null` for none. */
export const selectedIn = (
  { offset, text }: Pick<TextRow, 'offset' | 'text'>,
  selection: null | TextSelection,
): null | SelectedPart => {
  if (selection === null) {
    return null;
  }
  if ('all' in selection) {
    return { from: 0, lineEnd: true, to: text.length };
  }
  const [first, last] = ordered(selection.from, selection.to);

  if (offset < first.offset || offset > last.offset) {
    return null;
  }
  const from = offset === first.offset ? Math.min(first.column, text.length) : 0;
  const lineEnd = offset < last.offset;
  const to = lineEnd ? text.length : Math.min(last.column, text.length);

  return from === to && !lineEnd ? null : { from, lineEnd, to };
};

const words = new Intl.Segmenter(undefined, { granularity: 'word' });

/**
 * The word about a column, for a double click: the one it is in or right after, as a press on the right half of a letter
 * is after it; between two words, what is there.
 */
export const wordAt = (text: string, column: number): readonly [number, number] => {
  const segments = words.segment(text);
  const at = segments.containing(column);
  const before = segments.containing(Math.min(column, text.length) - 1);
  const word = at?.isWordLike !== true && (at === undefined || before?.isWordLike === true) ? before : at;

  return word === undefined ? [0, 0] : [word.index, word.index + word.segment.length];
};
