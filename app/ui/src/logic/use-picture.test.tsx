import { act, fireEvent, render, renderHook, screen } from '@testing-library/react';
import { type ReactElement } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { actOnPicture, movesPicture, usePicture } from './use-picture';

type Shown = { readonly address: null | string; readonly keepZoom?: boolean; readonly viewer: number };

const FIRST: Shown = { address: 'view://localhost/a/f/a.png', viewer: 1 };
const SECOND: Shown = { address: 'view://localhost/b/f/b.png', viewer: 2 };

function Drawn({ shown }: { readonly shown: Shown }): ReactElement {
  const picture = usePicture(shown, shown.keepZoom ?? false, true);

  return (
    <div data-testid="body" tabIndex={-1}>
      {picture.failed ? <p role="alert">failed</p> : null}
      <p role="status">{picture.reading ? 'reading' : ''}</p>
      {shown.address === null ? null : (
        <div data-testid="area" ref={picture.onArea}>
          <img
            alt="shown"
            key={shown.address}
            onError={picture.onFailed}
            onLoad={(event) => {
              picture.onLoaded(event.currentTarget);
            }}
            ref={picture.onImage}
          />
        </div>
      )}
    </div>
  );
}

const sized = (element: HTMLElement, sizes: Readonly<Record<string, number>>): void => {
  for (const [name, value] of Object.entries(sizes)) {
    Object.defineProperty(element, name, { configurable: true, value });
  }
};

/** An area of 800 × 600 with a picture of 2400 × 1200 loaded into it. */
const loaded = (): { image: HTMLElement; rerender: (shown: Shown) => void } => {
  const { rerender } = render(<Drawn shown={FIRST} />);

  return { image: load(), rerender: (shown: Shown): void => rerender(<Drawn shown={shown} />) };
};

const load = (): HTMLElement => {
  const image = screen.getByAltText('shown');

  sized(screen.getByTestId('area'), { clientHeight: 600, clientWidth: 800 });
  sized(image, { naturalHeight: 1200, naturalWidth: 2400 });
  fireEvent.load(image);

  return image;
};

const press = (key: string, target = screen.getByTestId('body')): boolean => !fireEvent.keyDown(target, { key });

const run = (deed: Parameters<typeof actOnPicture>[0]): void => {
  act(() => {
    actOnPicture(deed);
  });
};

/** Lets `time` milliseconds of the fake clock pass. */
const pass = (time: number): void => {
  act(() => {
    vi.advanceTimersByTime(time);
  });
};

const status = (): null | string => screen.getByRole('status').textContent;

/** A press of the button in the area, not yet released. */
const hold = (): HTMLElement => {
  const at = screen.getByTestId('area');

  fireEvent.pointerDown(at, { button: 0, buttons: 1, clientX: 10, clientY: 10, pointerId: 1 });

  return at;
};

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe('usePicture', () => {
  describe('negative cases', () => {
    it('an error of the picture is said', () => {
      render(<Drawn shown={FIRST} />);

      fireEvent.error(screen.getByAltText('shown'));

      expect(screen.getByRole('alert')).toBeInTheDocument();
    });

    it("an error of the last file's picture is not said of the next one", () => {
      const { rerender } = render(<Drawn shown={FIRST} />);
      fireEvent.error(screen.getByAltText('shown'));

      rerender(<Drawn shown={SECOND} />);

      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    });

    it('a wheel with ⌘ does not reach the window', () => {
      loaded();
      const seen = vi.fn();
      window.addEventListener('wheel', seen);

      const zoomed = fireEvent.wheel(screen.getByTestId('area'), { ctrlKey: false, deltaY: -100, metaKey: true });
      const moved = fireEvent.wheel(screen.getByTestId('area'), { deltaY: 10 });

      window.removeEventListener('wheel', seen);
      expect([zoomed, moved]).toEqual([false, false]);
      expect(seen).not.toHaveBeenCalled();
    });

    it('the arrows are left alone while the whole picture is seen', () => {
      const { image } = loaded();
      const before = image.style.transform;

      expect(press('ArrowLeft')).toBe(false);
      expect(image.style.transform).toBe(before);
    });

    it('a picture seen whole, and one not loaded yet, does not move', () => {
      const { rerender } = loaded();
      expect(movesPicture()).toBe(false);
      run('actual-size');
      expect(movesPicture()).toBe(true);

      rerender({ ...SECOND, keepZoom: true });

      expect(movesPicture()).toBe(false);
    });

    it('the turn is dropped', () => {
      const { rerender } = loaded();
      run('actual-size');
      run('rotate-right');

      rerender({ ...SECOND, keepZoom: true });
      const image = load();

      expect(image.style.transform).toContain('rotate(0deg) scale(1)');
    });

    it('a kept place stays inside a smaller picture', () => {
      const { rerender } = loaded();
      run('actual-size');
      press('ArrowLeft');

      rerender({ ...SECOND, keepZoom: true });
      const image = screen.getByAltText('shown');
      sized(screen.getByTestId('area'), { clientHeight: 600, clientWidth: 800 });
      sized(image, { naturalHeight: 300, naturalWidth: 820 });
      fireEvent.load(image);

      expect(image.style.transform).toContain('translate(10px, 0px)');
    });

    it('a key from elsewhere does not move the picture', () => {
      const { image } = loaded();
      run('actual-size');
      const outside = document.body.appendChild(document.createElement('dialog'));

      const taken = press('ArrowLeft', outside);
      outside.remove();

      expect(taken).toBe(false);
      expect(image.style.transform).toContain('translate(0px, 0px)');
    });

    it('a picture is not seen before it is loaded', () => {
      render(<Drawn shown={FIRST} />);

      expect(screen.getByAltText('shown').style.visibility).toBe('hidden');
    });

    it('a drag whose release never came ends at the next move with no button held', () => {
      const { image } = loaded();
      run('actual-size');
      const at = hold();

      fireEvent.pointerMove(at, { buttons: 0, clientX: 40, clientY: 40, pointerId: 1 });
      fireEvent.pointerMove(at, { buttons: 1, clientX: 90, clientY: 90, pointerId: 1 });

      expect(image.style.transform).toContain('translate(0px, 0px)');
    });

    it.each(['lostpointercapture', 'pointercancel'])('a drag ends at %s', (type) => {
      const { image } = loaded();
      run('actual-size');
      const at = hold();

      fireEvent(at, new PointerEvent(type, { bubbles: true, pointerId: 1 }));
      fireEvent.pointerMove(at, { buttons: 1, clientX: 40, clientY: 40, pointerId: 1 });

      expect(image.style.transform).toContain('translate(0px, 0px)');
    });

    it('a late load of the element before does not lay out the new one', () => {
      const { result } = renderHook(() => usePicture(SECOND, false, true));
      const [before, now] = [document.createElement('img'), document.createElement('img')];
      sized(before, { naturalHeight: 1200, naturalWidth: 2400 });

      act(() => {
        result.current.onArea(document.createElement('div'));
        result.current.onImage(now);
        result.current.onLoaded(before);
      });

      expect([now.style.width, now.style.visibility]).toEqual(['', 'hidden']);
    });

    it('a picture loaded at once is never said to be read', () => {
      vi.useFakeTimers();
      render(<Drawn shown={FIRST} />);
      pass(199);
      expect(status()).toBe('');

      load();
      pass(1000);

      expect(status()).toBe('');
    });

    it('a picture that could not be drawn is not being read', () => {
      vi.useFakeTimers();
      render(<Drawn shown={FIRST} />);
      pass(1000);

      fireEvent.error(screen.getByAltText('shown'));

      expect(status()).toBe('');
    });
  });

  describe('positive cases', () => {
    it('a slow picture is being read until it is drawn', () => {
      vi.useFakeTimers();
      render(<Drawn shown={FIRST} />);

      pass(200);
      expect(status()).toBe('reading');
      load();

      expect(status()).toBe('');
    });

    it('another address, and the same one shown again, are read anew', () => {
      vi.useFakeTimers();
      const { rerender } = render(<Drawn shown={FIRST} />);
      load();

      for (const next of [SECOND, { address: null, viewer: 2 }, SECOND]) {
        rerender(<Drawn shown={next} />);
        expect(status()).toBe('');
        pass(200);
        expect(status()).toBe(next.address === null ? '' : 'reading');
      }
    });

    it('the style is set from script, the picture fitted', () => {
      const { image } = loaded();

      expect(image.style.visibility).toBe('');
      expect([image.style.width, image.style.height]).toEqual(['2400px', '1200px']);
      expect(image.style.transform).toBe(
        `translate(0px, 0px) translate(-50%, -50%) rotate(0deg) scale(${String(800 / 2400)})`,
      );
    });

    it('its acts zoom, turn and fit it', () => {
      const { image } = loaded();

      run('actual-size');
      run('zoom-in');
      expect(image.style.transform).toContain('rotate(0deg) scale(1.25)');
      run('zoom-out');
      expect(image.style.transform).toContain('scale(1)');
      run('rotate-left');
      expect(image.style.transform).toContain('rotate(270deg)');
      run('rotate-right');
      run('rotate-right');
      expect(image.style.transform).toContain('rotate(90deg)');
      run('fit');
      expect(image.style.transform).toContain('rotate(0deg) scale(0.33');
    });

    it('the arrows and the page keys move a zoomed picture', () => {
      const { image } = loaded();
      run('actual-size');

      expect(press('ArrowLeft')).toBe(true);
      expect(press('ArrowDown')).toBe(true);
      expect(image.style.transform).toContain('translate(64px, -64px)');
      press('PageDown');
      expect(image.style.transform).toContain('translate(64px, -300px)');
      press('PageUp');
      expect(image.style.transform).toContain('translate(64px, 240px)');
    });

    it('a pinch scales by what it was when it began', () => {
      const { image } = loaded();
      run('actual-size');
      const gesture = (type: string, scale: number): boolean => {
        const event = Object.assign(new Event(type, { bubbles: true, cancelable: true }), {
          clientX: 0,
          clientY: 0,
          scale,
        });
        screen.getByTestId('area').dispatchEvent(event);

        return event.defaultPrevented;
      };

      expect(gesture('gesturestart', 1)).toBe(true);
      gesture('gesturechange', 3);
      expect(gesture('gesturechange', 2)).toBe(true);

      expect(image.style.transform).toContain('scale(2)');
    });

    it('a drag moves a zoomed picture', () => {
      const { image } = loaded();
      run('actual-size');
      const at = screen.getByTestId('area');

      fireEvent.pointerDown(at, { button: 0, buttons: 1, clientX: 10, clientY: 10, pointerId: 1 });
      fireEvent.pointerMove(at, { buttons: 1, clientX: 40, clientY: -10, pointerId: 1 });
      fireEvent.pointerUp(at, { pointerId: 1 });
      fireEvent.pointerMove(at, { buttons: 1, clientX: 400, clientY: 400, pointerId: 1 });

      expect(image.style.transform).toContain('translate(30px, -20px)');
    });

    it('keep-zoom keeps the place', () => {
      const { rerender } = loaded();
      run('actual-size');
      press('ArrowLeft');
      press('ArrowDown');

      rerender({ ...SECOND, keepZoom: true });
      const image = load();

      expect(image.style.transform).toContain('translate(64px, -64px)');
      expect(image.style.transform).toContain('scale(1)');
    });

    it('another file starts fitted', () => {
      const { rerender } = loaded();
      run('actual-size');

      rerender(SECOND);
      const image = load();

      expect(image.style.transform).toContain(`scale(${String(800 / 2400)})`);
    });

    it('a picture without a size of its own is drawn as wide as the area', () => {
      render(<Drawn shown={FIRST} />);
      const image = screen.getByAltText('shown');
      sized(screen.getByTestId('area'), { clientHeight: 600, clientWidth: 800 });
      sized(image, { naturalHeight: 0, naturalWidth: 0, offsetHeight: 400 });

      fireEvent.load(image);

      expect([image.style.width, image.style.height]).toEqual(['800px', '400px']);
    });
  });
});
