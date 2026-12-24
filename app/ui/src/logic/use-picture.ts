import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';

import type { PictureModel } from './models';

import {
  actualSize,
  fits,
  FITTED,
  panBy,
  type PictureView,
  scaleOf,
  settled,
  type Size,
  turnBy,
  zoomAt,
} from './picture-view';
import { endSlideshow } from './use-slideshow';

/** An act of the viewer that changes how the picture is drawn. */
export type PictureAct = 'actual-size' | 'fit' | 'rotate-left' | 'rotate-right' | 'zoom-in' | 'zoom-out';

// The keys, the palette and the menus reach the picture drawn by this event of the window.
const ACT = 'viewer-picture-act';

/** Does `deed` to the picture drawn, if there is one. */
export const actOnPicture = (deed: PictureAct): void => {
  window.dispatchEvent(new CustomEvent(ACT, { detail: deed }));
};

// The viewer's keys ask by this event whether an arrow moves the picture drawn; who moves it prevents it.
const MOVES = 'viewer-picture-moves';

/** Whether an arrow moves the picture drawn, as it is not seen whole; else the arrow goes through the folder. */
export const movesPicture = (): boolean => !window.dispatchEvent(new CustomEvent(MOVES, { cancelable: true }));

const STEP = 1.25;
// How far an arrow moves the picture, and a page key in parts of the area.
const ARROW = 64;
const PAGE = 0.9;
// The scale is multiplied by `exp(-deltaY / WHEEL)`: by e for a wheel's turn of this much.
const WHEEL = 200;
// How long a picture is waited for before it is said to be read, as `--delay-reveal` of the other such line.
const DELAY = 200;

const CENTRE = { x: 0, y: 0 };

type Kept = {
  readonly area: { current: HTMLElement | null };
  readonly image: { current: HTMLImageElement | null };
  /** The sides laid out, once the picture is loaded. */
  readonly size: { current: null | Size };
  readonly view: { current: PictureView };
};

type Parts = Pick<PictureModel, 'failed' | 'onArea' | 'onFailed' | 'onImage' | 'onLoaded' | 'reading'>;

const areaSize = (area: HTMLElement): Size => ({ height: area.clientHeight, width: area.clientWidth });

/** Draws the view on the elements: their `style` is written from script, which the app's policy allows. */
const draw = ({ area, image, size, view }: Kept): void => {
  const element = image.current;

  if (element === null) {
    return;
  }
  const picture = size.current;
  element.style.visibility = picture === null ? 'hidden' : '';
  if (picture === null || area.current === null) {
    return;
  }
  const room = areaSize(area.current);
  view.current = settled(view.current, picture, room);
  const { turn, x, y } = view.current;
  const scale = scaleOf(view.current, picture, room);

  element.style.width = `${String(picture.width)}px`;
  element.style.height = `${String(picture.height)}px`;
  element.style.transform =
    `translate(${String(x)}px, ${String(y)}px) translate(-50%, -50%) ` +
    `rotate(${String(turn)}deg) scale(${String(scale)})`;
  // The ground under a transparent picture keeps its squares at one size on the screen.
  element.style.setProperty('--picture-scale', String(scale));
  if (fits(view.current, picture, room)) {
    delete area.current.dataset.movable;
  } else {
    area.current.dataset.movable = '';
  }
};

/** Changes the view of a loaded picture as the user asked, and draws it. */
const change = (kept: Kept, how: (view: PictureView, picture: Size, area: Size) => PictureView): void => {
  if (kept.size.current === null || kept.area.current === null) {
    return;
  }
  const before = kept.view.current;

  kept.view.current = how(before, kept.size.current, areaSize(kept.area.current));
  if (kept.view.current !== before) {
    endSlideshow();
  }
  draw(kept);
};

/** Where the pointer of `event` is from the middle of `area`. */
const pointOf = (area: HTMLElement, event: { clientX: number; clientY: number }): { x: number; y: number } => {
  const box = area.getBoundingClientRect();

  return { x: event.clientX - box.left - box.width / 2, y: event.clientY - box.top - box.height / 2 };
};

/** The wheel, the pinch and the drag over `area`; returns what stops them. */
const listen = (area: HTMLElement, kept: Kept): (() => void) => {
  let pinched = 1;
  let dragged: null | { x: number; y: number } = null;

  const onWheel = (event: WheelEvent): void => {
    // The web view never zooms or scrolls the window for what is done to the picture.
    event.preventDefault();
    event.stopPropagation();
    change(kept, (view, picture, room) =>
      event.metaKey || event.ctrlKey
        ? zoomAt(view, Math.exp(-event.deltaY / WHEEL), pointOf(area, event), picture, room)
        : panBy(view, -event.deltaX, -event.deltaY, picture, room),
    );
  };
  // WebKit's own events of a pinch: `scale` counts from the one at its start.
  const onGesture = (event: Event): void => {
    const gesture = event as Event & { readonly clientX: number; readonly clientY: number; readonly scale: number };

    event.preventDefault();
    change(kept, (view, picture, room) => {
      const current = scaleOf(view, picture, room);

      if (event.type === 'gesturestart') {
        pinched = current / gesture.scale;

        return view;
      }

      return zoomAt(view, (pinched * gesture.scale) / current, pointOf(area, gesture), picture, room);
    });
  };
  const onPointerDown = (event: PointerEvent): void => {
    if (event.button === 0) {
      dragged = { x: event.clientX, y: event.clientY };
      area.setPointerCapture(event.pointerId);
    }
  };
  const onPointerMove = (event: PointerEvent): void => {
    // A release is not always delivered: a ⌃-click opens a menu that takes it.
    if (dragged === null || (event.buttons & 1) === 0) {
      dragged = null;

      return;
    }
    const [dx, dy] = [event.clientX - dragged.x, event.clientY - dragged.y];

    dragged = { x: event.clientX, y: event.clientY };
    change(kept, (view, picture, room) => panBy(view, dx, dy, picture, room));
  };
  const onPointerEnd = (): void => {
    dragged = null;
  };

  area.addEventListener('wheel', onWheel, { passive: false });
  area.addEventListener('gesturestart', onGesture);
  area.addEventListener('gesturechange', onGesture);
  area.addEventListener('pointerdown', onPointerDown);
  area.addEventListener('pointermove', onPointerMove);
  area.addEventListener('pointerup', onPointerEnd);
  area.addEventListener('pointercancel', onPointerEnd);
  area.addEventListener('lostpointercapture', onPointerEnd);
  const resized = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(() => draw(kept));
  resized?.observe(area);

  return (): void => {
    resized?.disconnect();
    area.removeEventListener('wheel', onWheel);
    area.removeEventListener('gesturestart', onGesture);
    area.removeEventListener('gesturechange', onGesture);
    area.removeEventListener('pointerdown', onPointerDown);
    area.removeEventListener('pointermove', onPointerMove);
    area.removeEventListener('pointerup', onPointerEnd);
    area.removeEventListener('pointercancel', onPointerEnd);
    area.removeEventListener('lostpointercapture', onPointerEnd);
  };
};

const done = (deed: PictureAct, view: PictureView, picture: Size, area: Size): PictureView => {
  switch (deed) {
    case 'actual-size': {
      return actualSize(view, picture, area);
    }
    case 'fit': {
      return FITTED;
    }
    case 'rotate-left': {
      return turnBy(view, -90, picture, area);
    }
    case 'rotate-right': {
      return turnBy(view, 90, picture, area);
    }
    case 'zoom-in': {
      return zoomAt(view, STEP, CENTRE, picture, area);
    }
    case 'zoom-out': {
      return zoomAt(view, 1 / STEP, CENTRE, picture, area);
    }
  }
};

/** How far an arrow or a page key moves the picture in an area of `height`; `null` for another key. */
const moveOf = (key: string, height: number): null | readonly [number, number] => {
  const moves: Readonly<Record<string, readonly [number, number]>> = {
    ArrowDown: [0, -ARROW],
    ArrowLeft: [ARROW, 0],
    ArrowRight: [-ARROW, 0],
    ArrowUp: [0, ARROW],
    PageDown: [0, -PAGE * height],
    PageUp: [0, PAGE * height],
  };

  return moves[key] ?? null;
};

/**
 * The arrows and the page keys move a picture that is not seen whole, while the key is pressed in what holds it: the
 * viewer's body, not its tabs nor a dialog.
 */
const onMovingKey = (kept: Kept, event: KeyboardEvent): void => {
  const area = kept.area.current;
  const picture = kept.size.current;
  const target = event.target;
  const modified = event.altKey || event.ctrlKey || event.metaKey || event.shiftKey;

  if (modified || event.defaultPrevented || area === null || picture === null || !(target instanceof Node)) {
    return;
  }
  const move = moveOf(event.key, area.clientHeight);

  if (move === null || !(target.contains(area) || area.contains(target))) {
    return;
  }
  if (!fits(kept.view.current, picture, areaSize(area))) {
    event.preventDefault();
    change(kept, (view, sides, room) => panBy(view, move[0], move[1], sides, room));
  }
};

/**
 * Whether `awaited` has been waited for a moment, so that a picture that is there at once is never said to be read;
 * `null` waits for nothing.
 */
const useSlow = (awaited: null | string): boolean => {
  const [slow, setSlow] = useState<null | string>(null);

  useEffect(() => {
    if (awaited === null) {
      return;
    }
    const timer = setTimeout(() => {
      setSlow(awaited);
    }, DELAY);

    return (): void => {
      clearTimeout(timer);
      setSlow(null);
    };
  }, [awaited]);

  return awaited !== null && slow === awaited;
};

/**
 * How the picture of the file `viewer`, at `address`, is moved: its view is kept while the file is the same one. Another
 * one starts fitted, or with `keepZoom` at the scale and the place of the one before, but never turned. `drawn` once it
 * is laid out. `null` while no picture is shown. Without `takesKeys` the pointer and the wheel alone move it.
 */
export const usePicture = (
  shown: null | { readonly address: null | string; readonly viewer: number },
  keepZoom: boolean,
  takesKeys: boolean,
): Parts & { readonly drawn: boolean } => {
  const address = shown?.address ?? null;
  const viewer = shown?.viewer ?? null;
  const [failedAt, setFailedAt] = useState<null | string>(null);
  // Whether the picture of the element there is now is laid out.
  const [drawn, setDrawn] = useState(false);
  const slow = useSlow(address);
  const areaRef = useRef<HTMLElement | null>(null);
  const imageRef = useRef<HTMLImageElement | null>(null);
  const sizeRef = useRef<null | Size>(null);
  const viewRef = useRef<PictureView>(FITTED);
  const [kept] = useState<Kept>(() => ({ area: areaRef, image: imageRef, size: sizeRef, view: viewRef }));

  const keepZoomRef = useRef(keepZoom);

  useLayoutEffect(() => {
    keepZoomRef.current = keepZoom;
  }, [keepZoom]);

  // Only another file changes the view, never the setting.
  useLayoutEffect(() => {
    kept.view.current = keepZoomRef.current && viewer !== null ? { ...kept.view.current, turn: 0 } : FITTED;
    draw(kept);
  }, [kept, viewer]);

  useEffect(() => {
    if (address === null || !takesKeys) {
      return;
    }
    const onAct = (event: Event): void => {
      const { detail } = event as CustomEvent<PictureAct>;

      change(kept, (view, picture, area) => done(detail, view, picture, area));
    };
    const onKeyDown = (event: KeyboardEvent): void => {
      onMovingKey(kept, event);
    };

    const onMoves = (event: Event): void => {
      const [area, picture] = [kept.area.current, kept.size.current];

      if (area !== null && picture !== null && !fits(kept.view.current, picture, areaSize(area))) {
        event.preventDefault();
      }
    };

    window.addEventListener(ACT, onAct);
    window.addEventListener(MOVES, onMoves);
    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener(ACT, onAct);
      window.removeEventListener(MOVES, onMoves);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [kept, address, takesKeys]);

  const onArea = useCallback(
    (element: HTMLElement | null): (() => void) | undefined => {
      kept.area.current = element;
      if (element === null) {
        return undefined;
      }
      const stop = listen(element, kept);

      return (): void => {
        stop();
        kept.area.current = null;
      };
    },
    [kept],
  );
  const onImage = useCallback(
    (element: HTMLImageElement | null): void => {
      kept.image.current = element;
      // Another element has another picture: nothing is known of it until it is loaded.
      kept.size.current = null;
      setDrawn(false);
      draw(kept);
    },
    [kept],
  );
  const onLoaded = useCallback(
    (image: HTMLImageElement): void => {
      const area = kept.area.current;

      // An element that is gone may still tell of its load: it says nothing of the one there is now.
      if (image !== kept.image.current || area === null) {
        return;
      }
      if (image.naturalWidth > 0 && image.naturalHeight > 0) {
        kept.size.current = { height: image.naturalHeight, width: image.naturalWidth };
      } else {
        // A picture without a size of its own is drawn as wide as the area, as high as that makes it.
        const width = area.clientWidth;

        image.style.width = `${String(width)}px`;
        image.style.height = 'auto';
        kept.size.current = { height: image.offsetHeight || width, width };
      }
      draw(kept);
      setDrawn(true);
    },
    [kept],
  );
  const onFailed = useCallback((): void => {
    setFailedAt(address);
  }, [address]);

  const failed = address !== null && failedAt === address;

  return { drawn, failed, onArea, onFailed, onImage, onLoaded, reading: slow && !drawn && !failed };
};
