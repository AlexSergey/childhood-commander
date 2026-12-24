import { type KeyboardEvent, type ReactElement, useEffect, useId, useLayoutEffect, useRef, useState } from 'react';

import type { OutlineItemModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { scrollToShow, visibleRange } from '../../kit';
import { OVERSCAN, ROW_HEIGHT } from './list-metrics';
import { oneLine } from './one-line';

/** How far each level moves a heading in, in px. */
const INDENT = 12;

/** Where a key moves the cursor; `null` for one that moves nothing. */
const moved = (key: string, cursor: number, page: number): null | number => {
  switch (key) {
    case 'ArrowDown': {
      return cursor + 1;
    }
    case 'ArrowUp': {
      return cursor - 1;
    }
    case 'End': {
      return Number.POSITIVE_INFINITY;
    }
    case 'Home': {
      return 0;
    }
    case 'PageDown': {
      return cursor + page;
    }
    case 'PageUp': {
      return cursor - page;
    }
    default: {
      return null;
    }
  }
};

/**
 * The headings of a document in a list beside it, of which only those in view are drawn. It takes the focus as it is
 * drawn: the arrows go through it, Enter and a press go to a heading.
 */
export function DocumentOutline({ items }: { readonly items: readonly OutlineItemModel[] }): ReactElement {
  const { t } = useI18n();
  const id = useId();
  const listRef = useRef<HTMLDivElement>(null);
  const [cursor, setCursor] = useState(0);
  const [view, setView] = useState({ height: 0, top: 0 });
  const { count, first } = visibleRange({
    overscan: OVERSCAN,
    rowHeight: ROW_HEIGHT,
    scrollTop: view.top,
    total: items.length,
    viewportHeight: view.height,
  });

  useEffect(() => {
    listRef.current?.focus();
  }, []);

  useLayoutEffect(() => {
    const list = listRef.current;

    if (list === null) {
      return;
    }
    const measure = (): void => {
      setView({ height: list.clientHeight, top: list.scrollTop });
    };
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure);

    measure();
    observer?.observe(list);
    list.addEventListener('scroll', measure, { passive: true });

    return (): void => {
      observer?.disconnect();
      list.removeEventListener('scroll', measure);
    };
  }, []);

  const onKeyDown = (event: KeyboardEvent): void => {
    const list = listRef.current;

    if (list === null || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) {
      return;
    }
    if (event.key === 'Enter') {
      event.preventDefault();
      if (!event.repeat) {
        items[cursor]?.go();
      }

      return;
    }
    const to = moved(event.key, cursor, Math.max(Math.floor(list.clientHeight / ROW_HEIGHT) - 1, 1));

    if (to === null) {
      return;
    }
    const index = Math.min(Math.max(to, 0), items.length - 1);

    event.preventDefault();
    setCursor(index);
    list.scrollTop =
      scrollToShow({
        index,
        rowHeight: ROW_HEIGHT,
        scrollTop: list.scrollTop,
        viewportHeight: list.clientHeight,
      }) ?? list.scrollTop;
    setView({ height: list.clientHeight, top: list.scrollTop });
  };

  return (
    <div
      aria-activedescendant={cursor >= first && cursor < first + count ? `${id}-cursor` : undefined}
      aria-label={t('ui.viewer.outline')}
      className="mk-md-outline"
      onKeyDown={onKeyDown}
      ref={listRef}
      role="listbox"
      tabIndex={0}
    >
      <div className="mk-md-outline-sheet" role="presentation" style={{ height: items.length * ROW_HEIGHT }}>
        {items.slice(first, first + count).map(({ go, level, text }, index) => {
          const at = first + index;

          return (
            // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the list has the keys
            <div
              aria-posinset={at + 1}
              aria-selected={at === cursor}
              aria-setsize={items.length}
              className="mk-md-outline-item"
              id={at === cursor ? `${id}-cursor` : undefined}
              key={at}
              onClick={go}
              role="option"
              style={{ paddingInlineStart: level * INDENT, top: at * ROW_HEIGHT }}
              tabIndex={-1}
              title={text}
            >
              {oneLine(text)}
            </div>
          );
        })}
      </div>
    </div>
  );
}
