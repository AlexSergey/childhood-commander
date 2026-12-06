/**
 * A name as the part that may be cut with an ellipsis and the tail kept whole: the tail is `.${extension}` when the
 * name ends with it and is longer than it; else the whole name is the stem.
 */
export const splitName = (name: string, extension: string): { readonly stem: string; readonly tail: string } => {
  const tail = `.${extension}`;

  return extension !== '' && name.length > tail.length && name.endsWith(tail)
    ? { stem: name.slice(0, -tail.length), tail }
    : { stem: name, tail: '' };
};
