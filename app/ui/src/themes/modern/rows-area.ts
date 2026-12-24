import type { LaidMark, LaidRows, RowsArea } from '../../logic/rows-sheet';

/** A line's height where the style tells none. */
const LINE = 18;

const childOf = (element: Element): HTMLElement => {
  const child = element.firstElementChild;

  return child instanceof HTMLElement ? child : document.createElement('div');
};

const laidOf = (held: HTMLElement): LaidRows => ({
  height: held.offsetHeight,
  rows: [...held.children]
    .filter((row) => row instanceof HTMLElement)
    .map((row) => ({ height: row.offsetHeight, offset: Number(row.dataset.offset ?? 0), top: row.offsetTop })),
});

/** The first line of the found place, where it is drawn, and the row it is in. */
const markOf = (held: HTMLElement): null | { readonly rect: DOMRect; readonly row: Element } => {
  const mark = held.querySelector('mark[data-current]');
  const rect = mark?.getClientRects()[0];
  const row = mark?.closest('[data-offset]') ?? null;

  return rect === undefined || row === null ? null : { rect, row };
};

/** Scrolls to the side until the found place is seen, its start a third from the edge; nothing when it is. */
const toMark = (element: HTMLElement, held: HTMLElement): void => {
  const mark = markOf(held);

  if (mark === null) {
    return;
  }
  const { left, right } = element.getBoundingClientRect();
  // The numbers cover the lines that go under them.
  const from = left + (mark.row.firstElementChild?.getBoundingClientRect().width ?? 0);

  if (mark.rect.left < from || mark.rect.right > right) {
    element.scrollLeft += mark.rect.left - from - (right - from) / 3;
  }
};

/** Scrolls to the side as far as the widest row in sight ends. */
const toRowEnd = (element: HTMLElement, held: HTMLElement): void => {
  const { bottom, top } = element.getBoundingClientRect();
  const ends = [...held.children]
    .filter((row) => row.getBoundingClientRect().bottom > top && row.getBoundingClientRect().top < bottom)
    .map(({ lastElementChild: line }) => (line instanceof HTMLElement ? line.offsetLeft + line.offsetWidth : 0));

  element.scrollLeft = Math.max(0, ...ends) - element.clientWidth;
};

/** The rows in `element`, which holds the sheet and that the rows held. */
export const createRowsArea = (element: HTMLElement): RowsArea => {
  const sheet = childOf(element);
  const held = childOf(sheet);

  return {
    draw: ({ above, height, stops }): void => {
      sheet.style.setProperty('--above', `${String(above)}px`);
      sheet.style.height = `${String(height)}px`;
      // Rows that stick by their lower end go no lower than where they fill the view from its top.
      held.style.bottom = stops ? `${String(element.clientHeight - held.offsetHeight)}px` : 'auto';
    },
    laid: () => laidOf(held),
    line: () => Number.parseFloat(getComputedStyle(element).lineHeight) || LINE,
    mark: (): LaidMark | null => {
      const mark = markOf(held);

      return mark === null
        ? null
        : { height: mark.rect.height, inRow: mark.rect.top - mark.row.getBoundingClientRect().top };
    },
    scrollAcross: (to): void => {
      if (to === 'end') {
        toRowEnd(element, held);
      } else if (to === 'mark') {
        toMark(element, held);
      } else {
        element.scrollLeft = 0;
      }
    },
    scrollTo: (y): void => {
      element.scrollTop = y;
    },
    scrollTop: () => element.scrollTop,
    view: () => element.clientHeight,
  };
};
