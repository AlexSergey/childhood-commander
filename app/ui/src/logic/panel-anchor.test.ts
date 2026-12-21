import { afterEach, describe, expect, it } from 'vitest';

import { cursorAnchor, favouriteTabAt, panelAnchor, zoneTabAt } from './panel-anchor';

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

// A tab as a kit marks it, with the zone written as the kit writes it.
const tabOf = (zone: string, left: number, bottom: number): HTMLElement => {
  const element = document.createElement('div');

  element.dataset.zone = zone;
  element.getBoundingClientRect = (): DOMRect => new DOMRect(left, bottom - 20, 100, 20);
  document.body.append(element);
  attached.push(element);

  return element;
};

describe('zoneTabAt', () => {
  describe('negative cases', () => {
    it.each(['', '-1', '1.5', 'x'])('a tab marked "%s" is no zone', (zone) => {
      expect(zoneTabAt(tabOf(zone, 0, 0))).toBeNull();
    });

    it('an element outside any tab, and a target that is no element, are no tab', () => {
      expect(zoneTabAt(document.body)).toBeNull();
      expect(zoneTabAt(null)).toBeNull();
    });
  });

  describe('positive cases', () => {
    it("gives the zone and the tab's bottom-left corner, also for a zone 0", () => {
      expect(zoneTabAt(tabOf('0', 12, 40))).toEqual({ point: { x: 12, y: 40 }, zone: 0 });
    });
  });
});

// A favourite's tab marked `favourite` inside a panel marked `panel`, its box at the given corner.
const favouriteIn = (panel: string, favourite: string, left: number, top: number): HTMLElement => {
  const element = document.createElement('section');
  const tab = document.createElement('button');

  element.dataset.panel = panel;
  tab.dataset.favourite = favourite;
  tab.getBoundingClientRect = (): DOMRect => new DOMRect(left, top - 20, 60, 20);
  element.append(tab);
  document.body.append(element);
  attached.push(element);

  return tab;
};

describe('favouriteTabAt', () => {
  describe('negative cases', () => {
    it.each(['', '-1', '1.5', 'x'])('a tab marked "%s" is no favourite', (favourite) => {
      expect(favouriteTabAt(favouriteIn('left', favourite, 0, 0))).toBeNull();
    });

    it('a tab in no panel, an element outside any tab and no element are no favourite', () => {
      expect(favouriteTabAt(favouriteIn('middle', '3', 0, 0))).toBeNull();
      expect(favouriteTabAt(document.body)).toBeNull();
      expect(favouriteTabAt(null)).toBeNull();
    });
  });

  describe('positive cases', () => {
    it("gives the panel, the favourite and the tab's bottom-left corner", () => {
      expect(favouriteTabAt(favouriteIn('right', '3', 12, 40))).toEqual({
        favourite: 3,
        panel: 'right',
        point: { x: 12, y: 40 },
      });
    });
  });
});
