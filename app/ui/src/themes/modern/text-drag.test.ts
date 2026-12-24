import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { TextPoint } from '../../ipc/bindings.generated';

import { createTextDrag, type TextDrag } from './text-drag';

type Fire = (type: string, over?: MouseEventInit) => boolean;

type Laid = {
  readonly drag: TextDrag;
  readonly element: HTMLElement;
  readonly fire: Fire;
  /** Runs the frame asked for, `ms` after the one before; whether there was one. */
  readonly frame: (ms?: number) => boolean;
  readonly onDrag: ReturnType<typeof vi.fn>;
  readonly onPress: ReturnType<typeof vi.fn>;
};

/** Rows seen from 0 to 100, both ways; the point is where the pointer is. */
const laid = (wrapped = true): Laid => {
  const element = document.body.appendChild(document.createElement('div'));
  element.dataset.wrapped = String(wrapped);
  element.getBoundingClientRect = (): DOMRect => new DOMRect(0, 0, 100, 100);
  const frames = new Map<number, FrameRequestCallback>();
  let [now, last] = [1_000, 0];

  vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => {
    last += 1;
    frames.set(last, run);

    return last;
  });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => {
    frames.delete(id);
  });
  const onDrag = vi.fn();
  const onPress = vi.fn();
  const at = (_: HTMLElement, x: number, y: number): TextPoint => ({ column: x, offset: y });

  return {
    drag: createTextDrag(element, { onDrag, onPress }, at),
    element,
    fire: (type, over = {}): boolean =>
      element.dispatchEvent(new MouseEvent(type, { bubbles: true, buttons: 1, cancelable: true, detail: 1, ...over })),
    frame: (ms = 10): boolean => {
      const [first] = frames;

      if (first === undefined) {
        return false;
      }
      frames.delete(first[0]);
      now += ms;
      first[1](now);

      return true;
    },
    onDrag,
    onPress,
  };
};

describe('createTextDrag', () => {
  let kept: Laid | null = null;
  const shown = (wrapped = true): Laid => (kept = laid(wrapped));

  beforeEach(() => {
    HTMLElement.prototype.setPointerCapture = vi.fn();
  });

  afterEach(() => {
    kept?.drag.dispose();
    document.body.replaceChildren();
    vi.unstubAllGlobals();
  });

  describe('negative cases', () => {
    it('another button and ⌃ with the first one select nothing', () => {
      const { fire, onDrag, onPress } = shown();

      fire('mousedown', { button: 2 });
      fire('mousedown', { ctrlKey: true });
      fire('pointermove', { clientX: 5 });

      expect(onPress).not.toHaveBeenCalled();
      expect(onDrag).not.toHaveBeenCalled();
    });

    it('a move without a press selects nothing', () => {
      const { fire, onDrag } = shown();

      fire('pointermove', { clientX: 5 });

      expect(onDrag).not.toHaveBeenCalled();
    });

    it.each(['pointerup', 'pointercancel', 'lostpointercapture'])('%s ends the drag and its scroll', (type) => {
      const { fire, frame, onDrag } = shown();
      fire('mousedown');
      fire('pointermove', { clientY: 150 });
      onDrag.mockClear();

      fire(type, { buttons: 0 });

      expect(frame()).toBe(false);
      fire('pointermove', { clientY: 20 });
      expect(onDrag).not.toHaveBeenCalled();
    });

    it('a release that was not told of ends the drag with the next move', () => {
      const { fire, frame, onDrag } = shown();
      fire('mousedown');
      fire('pointermove', { clientY: 150 });
      onDrag.mockClear();

      fire('pointermove', { buttons: 0, clientY: 160 });

      expect(onDrag).not.toHaveBeenCalled();
      expect(frame()).toBe(false);
    });

    it('a window that is left and rows that are gone end the scroll', () => {
      const { drag, element, fire, frame } = shown();
      fire('mousedown');
      fire('pointermove', { clientY: 150 });
      window.dispatchEvent(new Event('blur'));
      expect(frame()).toBe(false);

      fire('mousedown');
      fire('pointermove', { clientY: 150 });
      drag.dispose();

      expect(frame()).toBe(false);
      expect(element.scrollTop).toBe(0);
    });

    it('the pointer that trembles after a double press leaves the word selected', () => {
      const { fire, onDrag, onPress } = shown();

      fire('mousedown', { detail: 2 });
      fire('pointermove', { clientX: 1 });

      expect(onPress).toHaveBeenCalledWith({ column: 0, offset: 0 }, 2, false);
      expect(onDrag).not.toHaveBeenCalled();
    });

    it('wrapped rows never go to the side', () => {
      const { element, fire, frame } = shown();
      fire('mousedown');

      fire('pointermove', { clientX: 150 });

      expect(frame()).toBe(false);
      expect(element.scrollLeft).toBe(0);
    });

    it('the web view selects nothing itself', () => {
      const { fire } = shown();

      expect(fire('selectstart')).toBe(false);
    });
  });

  describe('positive cases', () => {
    it('a press and a drag tell where they are', () => {
      const { fire, onDrag, onPress } = shown();

      fire('mousedown', { clientX: 3, clientY: 4, shiftKey: true });
      fire('pointermove', { clientX: 5, clientY: 6 });

      expect(onPress).toHaveBeenCalledExactlyOnceWith({ column: 3, offset: 4 }, 1, true);
      expect(onDrag).toHaveBeenCalledExactlyOnceWith({ column: 5, offset: 6 });
    });

    it('past an edge it scrolls by the time that went by, faster further away, until the pointer is back', () => {
      const { element, fire, frame } = shown();
      fire('mousedown');

      fire('pointermove', { clientY: 200 });
      frame();
      const before = element.scrollTop;
      frame(20);
      const near = element.scrollTop - before;
      fire('pointermove', { clientY: 300 });
      frame(20);
      const far = element.scrollTop - before - near;
      expect([near > 0, far > near]).toEqual([true, true]);

      fire('pointermove', { clientY: -400 });
      frame(20);
      expect(element.scrollTop).toBeLessThan(before + near + far);

      fire('pointermove', { clientY: 50 });
      frame();
      expect(frame()).toBe(false);
    });

    it('rows that are not wrapped go to the side too', () => {
      const { element, fire, frame } = shown(false);
      fire('mousedown');

      fire('pointermove', { clientX: 200 });
      frame();
      frame();

      expect(element.scrollLeft).toBeGreaterThan(0);
    });

    it('a scroll under a pointer that is held still moves the end', () => {
      const { drag, fire, onDrag } = shown();
      drag.onScrolled();
      expect(onDrag).not.toHaveBeenCalled();
      fire('mousedown', { clientX: 3, clientY: 4 });

      drag.onScrolled();

      expect(onDrag).toHaveBeenCalledExactlyOnceWith({ column: 3, offset: 4 });
    });
  });
});
