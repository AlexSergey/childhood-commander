export type PathPart = { readonly index: number; readonly kind: 'segment' } | { readonly kind: 'more' };

const segment = (index: number): PathPart => ({ index, kind: 'segment' });

/**
 * The parts of a path that fit `available` pixels: all of them when they fit; else the first, a `more` mark and
 * as many last segments as fit, the last one always kept (it takes the ellipsis when even that does not fit).
 * A width includes its segment's separator; a path of two segments never collapses.
 */
export const collapsePath = (widths: readonly number[], available: number, moreWidth: number): readonly PathPart[] => {
  const all = widths.map((_, index) => segment(index));
  const total = widths.reduce((sum, width) => sum + width, 0);
  if (widths.length <= 2 || total <= available) {
    return all;
  }
  const last = widths.length - 1;
  const tail = [last];
  let room = available - (widths[0] ?? 0) - moreWidth - (widths[last] ?? 0);
  for (let index = last - 1; index >= 1; index -= 1) {
    const width = widths[index] ?? 0;
    if (width > room) {
      break;
    }
    room -= width;
    tail.unshift(index);
  }

  return [segment(0), { kind: 'more' }, ...tail.map(segment)];
};
