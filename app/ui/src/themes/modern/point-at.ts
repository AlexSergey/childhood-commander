import type { TextPoint } from '../../ipc/bindings.generated';

/** A place between two characters of the page. */
type Caret = { readonly node: Node; readonly offset: number };

const caretAt = (x: number, y: number): Caret | null => {
  /* eslint-disable @typescript-eslint/no-deprecated -- the WebKit of older systems has this one alone; the other is the
     standard's */
  if (typeof document.caretRangeFromPoint === 'function') {
    const range = document.caretRangeFromPoint(x, y);

    return range === null ? null : { node: range.startContainer, offset: range.startOffset };
  }
  /* eslint-enable @typescript-eslint/no-deprecated */
  const position = document.caretPositionFromPoint(x, y);

  return position === null ? null : { node: position.offsetNode, offset: position.offset };
};

/** `at`, or the nearer of the two ends. */
export const within = (at: number, first: number, last: number): number => Math.max(first, Math.min(at, last));

/** The row at the height `y`, or the one nearest to it. */
export const rowAt = (rows: readonly HTMLElement[], y: number): HTMLElement | undefined =>
  rows.find((row) => row.getBoundingClientRect().bottom > y) ?? rows.at(-1);

/**
 * The place in the text at a point of the screen; above, below and beside the rows that are seen in `element` the one
 * nearest to it. `null` when there are no rows.
 */
export const pointAt = (element: HTMLElement, x: number, y: number): null | TextPoint => {
  const view = element.getBoundingClientRect();
  const inView = within(y, view.top + 1, view.bottom - 1);
  const row = rowAt([...element.querySelectorAll<HTMLElement>('.mk-text-row')], inView);
  const [number, line] = row?.children ?? [];

  if (row === undefined || number === undefined || line === undefined) {
    return null;
  }
  const offset = Number(row.dataset.offset ?? 0);
  const { bottom, top } = row.getBoundingClientRect();
  const { left, right } = line.getBoundingClientRect();
  // The numbers cover the lines that go under them.
  const first = Math.max(left, number.getBoundingClientRect().right) + 1;
  const caret = caretAt(within(x, first, Math.min(right, view.right) - 1), within(inView, top + 1, bottom - 1));

  if (caret === null || !line.contains(caret.node)) {
    return { column: 0, offset };
  }
  const before = document.createRange();

  before.setStart(line, 0);
  before.setEnd(caret.node, caret.offset);

  return { column: before.toString().length, offset };
};
