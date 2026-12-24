import { type CSSProperties, type PointerEvent, type ReactElement, useRef, useSyncExternalStore } from 'react';

import type { Thumb } from '../../logic/sliding-rows';
import type { PlaceBarModel } from '../../logic/sliding-text';

/** The thumb is never shorter, however large the file is; `--space-6` of `text-rows.css`. */
const LEAST = 24;

type PlaceBarProps = {
  /** The id of what it scrolls. */
  readonly controls: string;
  /** Whether it lies under what it scrolls to the side, else it stands beside it. */
  readonly isAcross: boolean;
  readonly label: string;
  readonly model: PlaceBarModel;
};

/** How far the thumb has gone, 0 to 1 of the way it can go. */
const travelOf = ({ from, length }: Thumb): number => (length < 1 ? Math.min(from / (1 - length), 1) : 0);

/** Where the pointer is on the bar, and how long the bar is. */
const alongOf = (
  event: PointerEvent<HTMLDivElement>,
  isAcross: boolean,
): { readonly at: number; readonly of: number } => {
  const bar = event.currentTarget;
  const { left, top } = bar.getBoundingClientRect();

  return isAcross
    ? { at: event.clientX - left, of: bar.clientWidth }
    : { at: event.clientY - top, of: bar.clientHeight };
};

/** The bar of a place: in the whole file, of which the rows drawn are a part, or in its lines; nothing when all is seen. */
export function PlaceBar({ controls, isAcross, label, model }: PlaceBarProps): null | ReactElement {
  const thumb = useSyncExternalStore(model.subscribe, model.thumb);
  // Where the thumb is held, from its start; `null` while it is not.
  const heldRef = useRef<null | number>(null);

  if (thumb === null) {
    return null;
  }
  const travel = travelOf(thumb);
  const style = { '--thumb-length': `${String(thumb.length * 100)}%`, '--thumb-travel': travel } as CSSProperties;

  const drop = (): void => {
    if (heldRef.current !== null) {
      heldRef.current = null;
      model.onDrop();
    }
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>): void => {
    if (event.button !== 0) {
      return;
    }
    const { at, of } = alongOf(event, isAcross);
    const covered = Math.max(LEAST, thumb.length * of);
    const way = of - covered;
    const inThumb = at - travel * way;

    event.currentTarget.setPointerCapture(event.pointerId);
    model.onGrab();
    if (inThumb >= 0 && inThumb <= covered) {
      heldRef.current = inThumb;
    } else {
      heldRef.current = covered / 2;
      model.onMove(way > 0 ? Math.min(Math.max((at - covered / 2) / way, 0), 1) : 0);
    }
  };
  const onPointerMove = (event: PointerEvent<HTMLDivElement>): void => {
    if (heldRef.current === null) {
      return;
    }
    // A release is not always delivered: a ⌃-click opens a menu that takes it.
    if ((event.buttons & 1) === 0) {
      drop();

      return;
    }
    const { at, of } = alongOf(event, isAcross);
    const way = of - Math.max(LEAST, thumb.length * of);

    model.onMove(way > 0 ? Math.min(Math.max((at - heldRef.current) / way, 0), 1) : 0);
  };

  return (
    <div
      aria-controls={controls}
      aria-label={label}
      aria-orientation={isAcross ? 'horizontal' : 'vertical'}
      aria-valuemax={100}
      aria-valuemin={0}
      aria-valuenow={Math.round(travel * 100)}
      className="mk-place-bar"
      onLostPointerCapture={drop}
      onPointerCancel={drop}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={drop}
      role="scrollbar"
      // The keys scroll the rows wherever the focus is: the bar is no stop of Tab.
      tabIndex={-1}
    >
      <div className="mk-place-bar-thumb" style={style} />
    </div>
  );
}
