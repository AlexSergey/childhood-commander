// What would start a new line inside a row, or turn the direction of the text around it.
const SEPARATORS = new Set([0x20_28, 0x20_29]);
const TURNS = [0x20_2a, 0x20_2b, 0x20_2c, 0x20_2d, 0x20_2e, 0x20_66, 0x20_67, 0x20_68, 0x20_69];
const REPLACED: ReadonlySet<number> = new Set([...SEPARATORS, ...TURNS]);

const TAB = 0x09;
const DELETE = 0x7f;
const PICTURES = 0x24_00;
const PICTURE_OF_DELETE = '\u2421';
const UNKNOWN = '\uFFFD';

const isHidden = (code: number): boolean =>
  (code < 0x20 && code !== TAB) || (code >= DELETE && code < 0xa0) || REPLACED.has(code);

const signOf = (code: number): string =>
  code < 0x20 ? String.fromCodePoint(PICTURES + code) : code === DELETE ? PICTURE_OF_DELETE : UNKNOWN;

/**
 * A row of a file as it is drawn: what a text hides, or draws in another order than it is written, is seen. Each
 * character stays one, so a place in the row is the same place in what is drawn.
 */
export const shownText = (text: string): string => {
  let shown = '';
  let from = 0;

  for (let index = 0; index < text.length; index += 1) {
    const code = text.charCodeAt(index);

    if (isHidden(code)) {
      shown += text.slice(from, index) + signOf(code);
      from = index + 1;
    }
  }

  return from === 0 ? text : shown + text.slice(from);
};
