export type RowRange = { readonly count: number; readonly first: number };

export type VisibleRangeInput = {
  readonly overscan: number;
  readonly rowHeight: number;
  readonly scrollTop: number;
  readonly total: number;
  readonly viewportHeight: number;
};

/** The rows to draw: those the viewport shows at this scroll, plus the overscan on both sides. */
export const visibleRange = (input: VisibleRangeInput): RowRange => {
  const { overscan, rowHeight, scrollTop, total, viewportHeight } = input;
  if (total <= 0 || viewportHeight <= 0 || rowHeight <= 0) {
    return { count: 0, first: 0 };
  }
  const top = Math.min(Math.max(scrollTop, 0), Math.max(total * rowHeight - viewportHeight, 0));
  const firstVisible = Math.floor(top / rowHeight);
  const endVisible = Math.min(Math.ceil((top + viewportHeight) / rowHeight), total);
  const first = Math.max(firstVisible - overscan, 0);

  return { count: Math.min(endVisible + overscan, total) - first, first };
};

/** The scroll top that brings `index` into view, or null when it is in view already. */
export const scrollToShow = (input: {
  readonly index: number;
  readonly rowHeight: number;
  readonly scrollTop: number;
  readonly viewportHeight: number;
}): null | number => {
  const { index, rowHeight, scrollTop, viewportHeight } = input;
  if (index * rowHeight < scrollTop) {
    return index * rowHeight;
  }
  if ((index + 1) * rowHeight > scrollTop + viewportHeight) {
    return (index + 1) * rowHeight - viewportHeight;
  }

  return null;
};
