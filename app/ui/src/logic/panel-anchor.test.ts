import { afterEach, describe, expect, it } from 'vitest';

import { cursorAnchor, panelAnchor } from './panel-anchor';

const attached: HTMLElement[] = [];

// A panel's element at the given corner, as the kit marks it.
const panelAt = (id: string, left: number, top: number): void => {
  const element = document.createElement('section');

  element.dataset.panel = id;
  element.getBoundingClientRect = (): DOMRect => new DOMRect(left, top, 300, 200);
  document.body.append(element);
  attached.push(element);
};

afterEach(() => {
  attached.splice(0).forEach((element) => {
    element.remove();
  });
});

describe('panelAnchor', () => {
  describe('negative cases', () => {
    it("without the panel's element the window's corner is used", () => {
      panelAt('right', 400, 50);

      expect(panelAnchor('left')).toEqual({ x: 8, y: 8 });
    });
  });

  describe('positive cases', () => {
    it("the anchor is inside the panel's corner", () => {
      panelAt('left', 0, 40);
      panelAt('right', 400, 50);

      expect(panelAnchor('left')).toEqual({ x: 8, y: 48 });
      expect(panelAnchor('right')).toEqual({ x: 408, y: 58 });
    });
  });
});

// A cursor row inside a panel's element, at the given box.
const cursorRowIn = (id: string, left: number, top: number): void => {
  const row = document.createElement('li');

  row.setAttribute('role', 'option');
  row.setAttribute('aria-selected', 'true');
  row.getBoundingClientRect = (): DOMRect => new DOMRect(left, top, 280, 24);
  document.querySelector(`[data-panel="${id}"]`)?.append(row);
};

describe('cursorAnchor', () => {
  describe('negative cases', () => {
    it("without a panel element it is the window's top-left", () => {
      expect(cursorAnchor('left')).toEqual({ x: 8, y: 8 });
    });

    it("without a cursor row it is the panel's top-left", () => {
      panelAt('left', 0, 40);

      expect(cursorAnchor('left')).toEqual({ x: 8, y: 48 });
    });
  });

  describe('positive cases', () => {
    it("opens at the bottom-left of the active panel's cursor row", () => {
      panelAt('left', 0, 40);
      panelAt('right', 400, 50);
      cursorRowIn('left', 2, 100);
      cursorRowIn('right', 402, 300);

      expect(cursorAnchor('left')).toEqual({ x: 2, y: 124 });
      expect(cursorAnchor('right')).toEqual({ x: 402, y: 324 });
    });
  });
});
