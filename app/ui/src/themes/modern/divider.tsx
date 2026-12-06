import { type KeyboardEvent, type PointerEvent, type ReactElement, type RefObject, useRef, useState } from 'react';

import type { DividerModel } from '../../logic/models';

const KEY_STEP = 0.02;

const clamp = (value: number, { max, min }: DividerModel): number => Math.min(max, Math.max(min, value));

type DividerProps = {
  /** The panels' area: a drag is measured against it. */
  readonly areaRef: RefObject<HTMLElement | null>;
  readonly divider: DividerModel;
  /** Tells the frame where the divider is while it moves; `null` once it is released. */
  readonly onPreview: (fraction: null | number) => void;
};

/** The separator between the panels: dragged with the pointer, moved by the arrows, written once on release. */
export function Divider({ areaRef, divider, onPreview }: DividerProps): ReactElement {
  const [live, setLive] = useState<null | number>(null);
  const latestRef = useRef<null | number>(null);
  const draggingRef = useRef(false);
  const fraction = live ?? divider.fraction;

  const move = (next: number): void => {
    const clamped = clamp(next, divider);

    latestRef.current = clamped;
    setLive(clamped);
    onPreview(clamped);
  };

  const release = (): void => {
    const final = latestRef.current;

    latestRef.current = null;
    draggingRef.current = false;
    setLive(null);
    onPreview(null);

    if (final !== null) {
      divider.commit(final);
    }
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>): void => {
    const box = areaRef.current?.getBoundingClientRect();

    if (!draggingRef.current || box === undefined || box.width <= 0) {
      return;
    }

    move((event.clientX - box.left) / box.width);
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') {
      return;
    }

    event.preventDefault();
    event.stopPropagation();
    move(fraction + (event.key === 'ArrowLeft' ? -KEY_STEP : KEY_STEP));
  };

  const onKeyUp = (event: KeyboardEvent<HTMLDivElement>): void => {
    if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
      event.stopPropagation();
      release();
    }
  };

  return (
    // A focusable separator is a window splitter (WAI-ARIA): an interactive widget the lint rules do not know.
    /* eslint-disable jsx-a11y-x/no-noninteractive-element-interactions, jsx-a11y-x/no-noninteractive-tabindex -- the window splitter pattern */
    <div
      aria-label={divider.label}
      aria-orientation="vertical"
      aria-valuemax={Math.round(divider.max * 100)}
      aria-valuemin={Math.round(divider.min * 100)}
      aria-valuenow={Math.round(fraction * 100)}
      className="mk-divider"
      onKeyDown={onKeyDown}
      onKeyUp={onKeyUp}
      onPointerCancel={release}
      onPointerDown={(event): void => {
        draggingRef.current = true;
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={onPointerMove}
      onPointerUp={release}
      role="separator"
      tabIndex={0}
    />
    /* eslint-enable jsx-a11y-x/no-noninteractive-element-interactions, jsx-a11y-x/no-noninteractive-tabindex */
  );
}
