import { type RefObject, useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

import type { RowRange } from '../../kit';
import type { PanelModel } from '../../logic/models';

import { scrollToShow, visibleRange } from '../../kit';
import { OVERSCAN, ROW_HEIGHT } from './list-metrics';

type Viewport = { readonly height: number; readonly top: number };

/**
 * The rows the list draws: reads the scroller's `scrollTop` and `clientHeight` (on scroll, and on resize where a
 * `ResizeObserver` exists), asks the core for the range when it changes or its rows are there no more, and scrolls the
 * cursor's row into view when the cursor, the total or the folder changes.
 */
export const useVirtualRows = (panel: PanelModel, scroller: RefObject<HTMLElement | null>): RowRange => {
  const [viewport, setViewport] = useState<Viewport>({ height: 0, top: 0 });
  const askedRef = useRef<null | string>(null);
  const wasMissingRef = useRef(false);
  const showRowsRef = useRef(panel.showRows);
  const folder = JSON.stringify(panel.path.map((segment) => segment.name));
  const { cursorIndex, total } = panel;

  const measure = useCallback((): void => {
    const element = scroller.current;
    if (element === null) {
      return;
    }
    const next = { height: element.clientHeight, top: element.scrollTop };
    setViewport((previous) => (previous.height === next.height && previous.top === next.top ? previous : next));
  }, [scroller]);

  useLayoutEffect(() => {
    showRowsRef.current = panel.showRows;
  });

  useLayoutEffect(() => {
    const element = scroller.current;
    if (element === null) {
      return;
    }
    measure();
    element.addEventListener('scroll', measure, { passive: true });
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure);
    observer?.observe(element);

    return (): void => {
      element.removeEventListener('scroll', measure);
      observer?.disconnect();
    };
  }, [measure, scroller]);

  useLayoutEffect(() => {
    const element = scroller.current;
    if (element === null || cursorIndex === null || element.clientHeight <= 0) {
      return;
    }
    const top = scrollToShow({
      index: cursorIndex,
      rowHeight: ROW_HEIGHT,
      scrollTop: element.scrollTop,
      viewportHeight: element.clientHeight,
    });
    if (top !== null) {
      element.scrollTop = top;
      measure();
    }
  }, [cursorIndex, folder, measure, scroller, total]);

  const range = visibleRange({
    overscan: OVERSCAN,
    rowHeight: ROW_HEIGHT,
    scrollTop: viewport.top,
    total,
    viewportHeight: viewport.height,
  });

  const isMissing = Array.from({ length: range.count }, (_, offset) => range.first + offset).some(
    (index) => index < total && panel.rowAt(index) === null,
  );

  useEffect(() => {
    // Scrolled in this very draw, to a cursor that went far: the range is still the old one, and the next draw decides.
    if (scroller.current?.scrollTop !== viewport.top) {
      return;
    }
    // The core may move its window off a range it was asked for, with the same folder and total: asked again, once for
    // each time its rows go.
    const isGone = isMissing && !wasMissingRef.current;
    wasMissingRef.current = isMissing;
    // A new folder or total may move the core's window off the range: the same range is asked again for it.
    const key = JSON.stringify([folder, total, range.first, range.count]);
    if (range.count > 0 && (isGone || askedRef.current !== key)) {
      askedRef.current = key;
      showRowsRef.current(range.first, range.count);
    }
  }, [folder, isMissing, range.count, range.first, scroller, total, viewport.top]);

  return range;
};
