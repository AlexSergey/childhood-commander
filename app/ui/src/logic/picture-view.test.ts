import { describe, expect, it } from 'vitest';

import {
  actualSize,
  fits,
  fitScale,
  FITTED,
  MAX_SCALE,
  MIN_SCALE,
  panBy,
  type PictureView,
  scaleOf,
  turnBy,
  zoomAt,
} from './picture-view';

const area = { height: 600, width: 800 };
const photo = { height: 1200, width: 2400 };
const icon = { height: 100, width: 200 };
const centre = { x: 0, y: 0 };

/** The point of the picture that lies under `at`, from the picture's centre, in its own pixels. */
const under = (view: PictureView, at: { x: number; y: number }, picture = photo): { x: number; y: number } => {
  const scale = scaleOf(view, picture, area);

  return { x: (at.x - view.x) / scale, y: (at.y - view.y) / scale };
};

describe('picture view', () => {
  describe('negative cases', () => {
    it('no scale leaves the limits', () => {
      const close = zoomAt(FITTED, 1e9, centre, photo, area);
      const far = zoomAt(FITTED, 1e-9, centre, photo, area);

      expect([close.scale, far.scale]).toEqual([MAX_SCALE, MIN_SCALE]);
    });

    it('zooming out never makes a picture fitted below the limit larger', () => {
      const strip = { height: 10, width: 100_000 };

      const out = zoomAt(FITTED, 0.5, centre, strip, area);

      expect(scaleOf(out, strip, area)).toBe(fitScale(strip, area, 0));
    });

    it('a picture that fits does not move', () => {
      expect(panBy(FITTED, 50, 50, photo, area)).toEqual(FITTED);
      expect(panBy(actualSize(FITTED, icon, area), 50, -50, icon, area)).toMatchObject({ x: 0, y: 0 });
    });

    it('a picture is never moved out of the area', () => {
      const moved = panBy(actualSize(FITTED, photo, area), 1e6, -1e6, photo, area);

      expect(moved).toMatchObject({ x: 800, y: -300 });
    });

    it('a size of 0 does not divide', () => {
      const nothing = { height: 0, width: 0 };

      expect(fitScale(nothing, area, 0)).toBe(1);
      expect(fitScale(photo, nothing, 90)).toBe(1);
      expect(zoomAt(FITTED, 2, centre, nothing, area)).toMatchObject({ x: 0, y: 0 });
    });
  });

  describe('positive cases', () => {
    it('the point under the pointer stays', () => {
      const at = { x: 120, y: -60 };
      const once = zoomAt(FITTED, 4, at, photo, area);
      const twice = zoomAt(once, 1.25, at, photo, area);

      expect(under(once, at).x).toBeCloseTo(under(FITTED, at).x);
      expect(under(once, at).y).toBeCloseTo(under(FITTED, at).y);
      expect(under(twice, at).x).toBeCloseTo(under(once, at).x);
      expect(under(twice, at).y).toBeCloseTo(under(once, at).y);
    });

    it('a small picture is not enlarged to fit', () => {
      expect(fitScale(icon, area, 0)).toBe(1);
      expect(fitScale(photo, area, 0)).toBeCloseTo(1 / 3);
    });

    it('a turned picture fits by its other side', () => {
      expect(fitScale(photo, area, 90)).toBe(0.25);
      expect(fitScale(photo, area, 270)).toBe(0.25);
      expect(fits(turnBy(FITTED, 90, photo, area), photo, area)).toBe(true);
    });

    it('four turns come back', () => {
      const moved = panBy(actualSize(FITTED, photo, area), 100, 40, photo, area);
      let right = moved;
      let left = FITTED;

      for (let turns = 0; turns < 4; turns += 1) {
        right = turnBy(right, 90, photo, area);
        left = turnBy(left, -90, photo, area);
      }

      expect(right).toEqual(moved);
      expect(left).toEqual(FITTED);
    });

    it('the whole picture is seen until it is larger than the area', () => {
      expect(fits(FITTED, photo, area)).toBe(true);
      expect(fits(actualSize(FITTED, photo, area), photo, area)).toBe(false);
      expect(fits(actualSize(FITTED, icon, area), icon, area)).toBe(true);
    });

    it('actual size is a point of the picture as a point of the screen', () => {
      expect(actualSize(FITTED, photo, area)).toEqual({ fit: false, scale: 1, turn: 0, x: 0, y: 0 });
    });
  });
});
