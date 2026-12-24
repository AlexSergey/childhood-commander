import {
  type CSSProperties,
  type ReactElement,
  type ReactNode,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';

import type { PointerModel, TextRowsModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { PlaceBar } from './place-bar';
import { createRowsArea } from './rows-area';
import { fitSelection } from './selection-height';
import { createSideScroll } from './side-scroll';
import { createTextDrag, type TextDrag } from './text-drag';

type RowsDocumentProps<Point> = {
  /** What is under a point of the screen. */
  readonly at: (element: HTMLElement, x: number, y: number) => null | Point;
  /** The rows drawn: `mk-text-row` with its `data-offset`, whose first child stays as the others scroll to the side. */
  readonly children: ReactNode;
  /** The line under the rows; `onLeave` gives the focus back to them. */
  readonly foot: (onLeave: () => void) => ReactElement;
  readonly model: Pick<
    TextRowsModel,
    'bar' | 'digits' | 'label' | 'onArea' | 'onDrawn' | 'onResized' | 'onScrolled'
  > & { readonly pointer: PointerModel<Point>; readonly rows: readonly unknown[] };
  /** The pane that a selection was made in, where there are two. */
  readonly pane?: string;
  readonly wrapped: boolean;
};

type Size = { readonly height: number; readonly width: number };

/**
 * Whether both are one size. WebKit adds and takes a sixteenth of a pixel as a high view is drawn anew: taken for
 * another layout, it would have the rows brought back at the next rest, by a write that takes a step of the wheel away.
 */
const isSameSize = (one: Size, other: Size): boolean =>
  Math.abs(one.height - other.height) < 0.25 && Math.abs(one.width - other.width) < 0.25;

/** Rows in a document, scrolled by the web view but for its bars: one is of the whole file, and none covers a row. */
export function RowsDocument<Point>({
  at,
  children,
  foot,
  model,
  pane,
  wrapped,
}: RowsDocumentProps<Point>): ReactElement {
  const { t } = useI18n();
  const documentRef = useRef<HTMLDivElement>(null);
  const [side] = useState(createSideScroll);
  const id = useId();
  const { bar, digits, label, onArea, onDrawn, onResized, onScrolled, pointer, rows } = model;
  const laidOutRef = useRef({ digits, wrapped });
  const dragRef = useRef<null | TextDrag>(null);

  useLayoutEffect(() => {
    const element = documentRef.current;

    if (element === null) {
      return;
    }
    onArea(createRowsArea(element));
    side.onRows(element);
    fitSelection(element);
    let size = { height: 0, width: 0 };
    const onSize = (entries: readonly ResizeObserverEntry[]): void => {
      const now = entries.at(-1)?.contentRect;

      if (now === undefined || isSameSize(size, now)) {
        return;
      }
      size = now;
      fitSelection(element);
      onResized();
      side.onLaidOut();
    };
    const resized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(onSize);
    resized?.observe(element);

    return (): void => {
      resized?.disconnect();
      onArea(null);
      side.onRows(null);
    };
  }, [onArea, onResized, side]);

  useEffect(() => {
    const element = documentRef.current;

    if (element === null) {
      return;
    }
    const drag = createTextDrag(element, pointer, at);

    dragRef.current = drag;

    return (): void => {
      dragRef.current = null;
      drag.dispose();
    };
  }, [at, pointer]);

  // Before the paint: the rows are never seen where they are not.
  useLayoutEffect(() => {
    onDrawn();
    side.onLaidOut();
  }, [onDrawn, rows, side]);

  // The lines break elsewhere: the row at the top stays there.
  useLayoutEffect(() => {
    const before = laidOutRef.current;

    laidOutRef.current = { digits, wrapped };
    if (before.digits !== digits || before.wrapped !== wrapped) {
      onResized();
      side.onLaidOut();
    }
  }, [digits, onResized, side, wrapped]);

  return (
    <div className="mk-text">
      <div className="mk-text-area">
        <div
          aria-label={label}
          className="mk-text-rows"
          data-pane={pane}
          data-wrapped={wrapped}
          id={id}
          onScroll={() => {
            onScrolled();
            side.onScrolled();
            dragRef.current?.onScrolled();
          }}
          ref={documentRef}
          role="document"
          style={{ '--digits': digits } as CSSProperties}
          // eslint-disable-next-line jsx-a11y-x/no-noninteractive-tabindex -- the rows scroll by the keys, so they take the focus
          tabIndex={0}
        >
          <div className="mk-text-sheet">
            <div className="mk-text-held">{children}</div>
          </div>
        </div>
        <PlaceBar controls={id} isAcross={false} label={t('ui.viewer.scroll')} model={bar} />
        <PlaceBar controls={id} isAcross label={t('ui.viewer.scroll-side')} model={side.bar} />
      </div>
      {foot(() => {
        documentRef.current?.focus();
      })}
    </div>
  );
}
