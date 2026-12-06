import { fireEvent, render, screen } from '@testing-library/react';
import { createRef } from 'react';
import { describe, expect, it, vi } from 'vitest';

import type { DividerModel } from '../../logic/models';

import { Divider } from './divider';

const model = (over: Partial<DividerModel> = {}): DividerModel => ({
  commit: vi.fn(),
  fraction: 0.5,
  label: 'Divider position',
  max: 0.8,
  min: 0.2,
  steps: 1000,
  ...over,
});

// The panels' area is 1000 px wide starting at 0: a pointer at x is x / 1000 of the width.
const show = (divider: DividerModel, onWindowKey = vi.fn()): HTMLElement => {
  const areaRef = createRef<HTMLElement>();
  const panels = document.createElement('main');

  panels.getBoundingClientRect = (): DOMRect => ({ left: 0, width: 1000 }) as DOMRect;
  Object.assign(areaRef, { current: panels });
  window.addEventListener('keydown', onWindowKey, { once: true });
  render(<Divider areaRef={areaRef} divider={divider} onPreview={vi.fn()} />);

  const separator = screen.getByRole('separator');

  separator.setPointerCapture = vi.fn();

  return separator;
};

const dragTo = (separator: HTMLElement, x: number): void => {
  fireEvent.pointerMove(separator, { clientX: x });
};

describe('Divider', () => {
  describe('negative cases', () => {
    it('a drag past the left edge stops at 20 %', () => {
      const separator = show(model());

      fireEvent.pointerDown(separator);
      dragTo(separator, -300);

      expect(separator).toHaveAttribute('aria-valuenow', '20');
    });

    it('a drag past the right edge stops at 80 %', () => {
      const separator = show(model());

      fireEvent.pointerDown(separator);
      dragTo(separator, 1400);

      expect(separator).toHaveAttribute('aria-valuenow', '80');
    });

    it('nothing is committed while dragging', () => {
      const divider = model();
      const separator = show(divider);

      fireEvent.pointerDown(separator);
      dragTo(separator, 400);
      dragTo(separator, 600);

      expect(divider.commit).not.toHaveBeenCalled();
    });

    it('a move without a press does nothing', () => {
      const separator = show(model());

      dragTo(separator, 700);

      expect(separator).toHaveAttribute('aria-valuenow', '50');
    });

    it('an arrow at the bound stays', () => {
      const separator = show(model({ fraction: 0.8 }));

      fireEvent.keyDown(separator, { key: 'ArrowRight' });

      expect(separator).toHaveAttribute('aria-valuenow', '80');
    });

    it("arrow keys never reach the core's keymap", () => {
      const onWindowKey = vi.fn();
      const separator = show(model(), onWindowKey);

      fireEvent.keyDown(separator, { key: 'ArrowLeft' });

      expect(onWindowKey).not.toHaveBeenCalled();
    });

    it('another key is left alone', () => {
      const divider = model();
      const separator = show(divider);

      fireEvent.keyDown(separator, { key: 'a' });
      fireEvent.keyUp(separator, { key: 'a' });

      expect(divider.commit).not.toHaveBeenCalled();
    });

    it('no separator before the model', () => {
      render(<div />);

      expect(screen.queryByRole('separator')).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('a drag commits once on release', () => {
      const divider = model();
      const separator = show(divider);

      fireEvent.pointerDown(separator);
      dragTo(separator, 400);
      dragTo(separator, 900);
      fireEvent.pointerUp(separator);

      expect(divider.commit).toHaveBeenCalledExactlyOnceWith(0.8);
    });

    it('the arrows step 2 % and commit on release', () => {
      const divider = model();
      const separator = show(divider);

      fireEvent.keyDown(separator, { key: 'ArrowRight' });
      fireEvent.keyDown(separator, { key: 'ArrowRight' });

      expect(separator).toHaveAttribute('aria-valuenow', '54');
      expect(divider.commit).not.toHaveBeenCalled();

      fireEvent.keyUp(separator, { key: 'ArrowRight' });

      expect(divider.commit).toHaveBeenCalledExactlyOnceWith(expect.closeTo(0.54, 5));
    });

    it('the separator says where it is', () => {
      const separator = show(model());

      expect(separator).toHaveAttribute('aria-orientation', 'vertical');
      expect(separator).toHaveAttribute('aria-valuenow', '50');
      expect(separator).toHaveAttribute('aria-valuemin', '20');
      expect(separator).toHaveAttribute('aria-valuemax', '80');
      expect(separator).toHaveAccessibleName('Divider position');
    });
  });
});
