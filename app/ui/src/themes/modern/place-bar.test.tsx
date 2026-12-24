/* eslint-disable testing-library/no-node-access -- the thumb is hidden from assistive technology: the tests read the DOM */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Thumb } from '../../logic/sliding-rows';
import type { PlaceBarModel } from '../../logic/sliding-text';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { withLayout } from '../../test/layout';
import { PlaceBar } from './place-bar';

const HEIGHT = 400;

type Bar = PlaceBarModel & { readonly set: (thumb: null | Thumb) => void };

const barOf = (thumb: null | Thumb): Bar => {
  let shown = thumb;
  let changed = (): void => undefined;

  return {
    onDrop: vi.fn(),
    onGrab: vi.fn(),
    onMove: vi.fn(),
    set: (next): void => {
      shown = next;
      changed();
    },
    subscribe: (listener): (() => void) => {
      changed = listener;

      return vi.fn();
    },
    thumb: () => shown,
  };
};

const show = (model: PlaceBarModel, isAcross = false): ReturnType<typeof render> =>
  render(<PlaceBar controls="rows" isAcross={isAcross} label="Place in the file" model={model} />, {
    wrapper: ({ children }) => (
      <I18nProvider core={dictionary} locale="en">
        {children}
      </I18nProvider>
    ),
  });

const bar = (): HTMLElement => screen.getByRole('scrollbar', { name: 'Place in the file' });
const thumb = (): HTMLElement => bar().firstElementChild as HTMLElement;
const pointer = (type: string, clientY: number, over: PointerEventInit = {}): void => {
  fireEvent(bar(), new PointerEvent(type, { bubbles: true, button: 0, buttons: 1, clientY, pointerId: 1, ...over }));
};

describe('PlaceBar', () => {
  let restore = (): void => undefined;

  beforeEach(() => {
    restore = withLayout({ height: HEIGHT });
    HTMLElement.prototype.setPointerCapture = vi.fn();
  });

  afterEach(() => {
    restore();
  });

  describe('negative cases', () => {
    it('is not there when the whole file is seen', () => {
      show(barOf(null));

      expect(screen.queryByRole('scrollbar')).toBeNull();
    });

    it('a drag of the lowest thumb goes by the way that is left to it', () => {
      const model = barOf({ from: 0, length: 0.001 });
      show(model);

      pointer('pointerdown', 12);
      pointer('pointermove', 12 + (HEIGHT - 24) / 2);

      expect(vi.mocked(model.onMove).mock.calls).toEqual([[0.5]]);
      expect(thumb().style.getPropertyValue('--thumb-length')).toBe('0.1%');
    });

    it('a press of another button and a move without a press do nothing', () => {
      const model = barOf({ from: 0, length: 0.1 });
      show(model);

      pointer('pointerdown', 200, { button: 2, buttons: 2 });
      pointer('pointermove', 300);

      expect(model.onGrab).not.toHaveBeenCalled();
      expect(model.onMove).not.toHaveBeenCalled();
    });

    it('a press on the thumb moves nothing', () => {
      const model = barOf({ from: 0.5, length: 0.1 });
      show(model);

      pointer('pointerdown', 210);
      pointer('pointerup', 210);

      expect(model.onGrab).toHaveBeenCalledOnce();
      expect(model.onMove).not.toHaveBeenCalled();
      expect(model.onDrop).toHaveBeenCalledOnce();
    });

    it('a release that was not told of ends the drag at the next move', () => {
      const model = barOf({ from: 0, length: 0.1 });
      show(model);
      pointer('pointerdown', 10);

      pointer('pointermove', 100, { buttons: 0 });
      pointer('pointermove', 200);

      expect(model.onMove).not.toHaveBeenCalled();
      expect(model.onDrop).toHaveBeenCalledOnce();
    });
  });

  describe('positive cases', () => {
    it('across, it is dragged by its width', () => {
      const model = barOf({ from: 0, length: 0.5 });
      show(model, true);
      Object.defineProperty(bar(), 'clientWidth', { configurable: true, get: () => 200 });

      pointer('pointerdown', 0, { clientX: 10 });
      pointer('pointermove', 300, { clientX: 60 });

      expect(bar()).toHaveAttribute('aria-orientation', 'horizontal');
      expect(vi.mocked(model.onMove).mock.calls).toEqual([[0.5]]);
    });

    it('says the place in hundredths and what it scrolls', () => {
      const model = barOf({ from: 0.45, length: 0.1 });
      show(model);

      expect(bar().getAttribute('aria-valuenow')).toBe('50');
      expect(bar().getAttribute('aria-controls')).toBe('rows');
      act(() => {
        model.set({ from: 0.9, length: 0.1 });
      });
      expect(bar().getAttribute('aria-valuenow')).toBe('100');
    });

    it('a drag moves the thumb by as much as the pointer', () => {
      const model = barOf({ from: 0, length: 0.1 });
      show(model);

      pointer('pointerdown', 10);
      pointer('pointermove', 190);
      pointer('pointermove', 900);
      pointer('pointerup', 900);

      expect(vi.mocked(model.onMove).mock.calls).toEqual([[0.5], [1]]);
      expect(model.onDrop).toHaveBeenCalledOnce();
    });

    it('a press beside the thumb puts its middle there', () => {
      const model = barOf({ from: 0, length: 0.1 });
      show(model);

      pointer('pointerdown', 200);

      expect(vi.mocked(model.onMove).mock.calls).toEqual([[0.5]]);
    });
  });
});
