// How a picture lies in its area. Pure: lengths in CSS pixels, `x` and `y` the picture's centre from the area's.

export type PictureView = {
  /** Scaled so that the whole picture is seen; `scale`, `x` and `y` count only while it is not. */
  readonly fit: boolean;
  readonly scale: number;
  readonly turn: Turn;
  readonly x: number;
  readonly y: number;
};
export type Size = { readonly height: number; readonly width: number };
export type Turn = 0 | 90 | 180 | 270;
type Point = { readonly x: number; readonly y: number };

export const MIN_SCALE = 1 / 32;
export const MAX_SCALE = 32;
export const FITTED: PictureView = { fit: true, scale: 1, turn: 0, x: 0, y: 0 };

// What rounding may leave over, in CSS pixels.
const ROUNDING = 0.5;

/** The picture's sides as it stands turned. */
const sidesOf = ({ height, width }: Size, turn: Turn): Size =>
  turn % 180 === 0 ? { height, width } : { height: width, width: height };

/** The scale at which the whole picture is seen; never above 1: a small picture stays its size. */
export const fitScale = (picture: Size, area: Size, turn: Turn): number => {
  const sides = sidesOf(picture, turn);

  return [sides.width, sides.height, area.width, area.height].every((length) => length > 0)
    ? Math.min(1, area.width / sides.width, area.height / sides.height)
    : 1;
};

/** The scale the picture is drawn at. */
export const scaleOf = (view: PictureView, picture: Size, area: Size): number =>
  view.fit ? fitScale(picture, area, view.turn) : view.scale;

// A side that fits stays in the middle; a longer one never shows what is behind it.
const held = (offset: number, side: number, room: number): number => {
  const limit = Math.max(0, (side - room) / 2);

  // `|| 0`: never the negative zero.
  return Math.min(limit, Math.max(-limit, offset)) || 0;
};

/** `view`, not fitted, with its place within the limits of the area. */
export const settled = (view: PictureView, picture: Size, area: Size): PictureView => {
  if (view.fit) {
    return view;
  }
  const sides = sidesOf(picture, view.turn);

  return {
    ...view,
    x: held(view.x, sides.width * view.scale, area.width),
    y: held(view.y, sides.height * view.scale, area.height),
  };
};

/** At the scale `next`, the point under `at` staying where it is. */
const scaled = (view: PictureView, next: number, at: Point, picture: Size, area: Size): PictureView => {
  const ratio = next / scaleOf(view, picture, area);

  return settled(
    {
      fit: false,
      scale: next,
      turn: view.turn,
      x: at.x - (at.x - view.x) * ratio,
      y: at.y - (at.y - view.y) * ratio,
    },
    picture,
    area,
  );
};

/** Scaled by `factor` with the point under `at` staying where it is, within the two limits. */
export const zoomAt = (view: PictureView, factor: number, at: Point, picture: Size, area: Size): PictureView => {
  const current = scaleOf(view, picture, area);
  // A picture fitted below the lower limit is never made larger by zooming out.
  const next =
    factor >= 1
      ? Math.max(current, Math.min(current * factor, MAX_SCALE))
      : Math.min(current, Math.max(current * factor, MIN_SCALE));

  return next === current ? view : scaled(view, next, at, picture, area);
};

/** A point of the picture as a point of the screen, what is in the middle staying there. */
export const actualSize = (view: PictureView, picture: Size, area: Size): PictureView =>
  scaled(view, 1, { x: 0, y: 0 }, picture, area);

/** Moved, but never so far that the picture leaves the area; a side that fits stays in the middle. */
export const panBy = (view: PictureView, dx: number, dy: number, picture: Size, area: Size): PictureView =>
  view.fit ? view : settled({ ...view, x: view.x + dx, y: view.y + dy }, picture, area);

/** Turned by a quarter about the middle of the area. */
export const turnBy = (view: PictureView, by: -90 | 90, picture: Size, area: Size): PictureView => {
  const turn = ((view.turn + by + 360) % 360) as Turn;
  const [x, y] = by === 90 ? [-view.y, view.x] : [view.y, -view.x];

  return settled({ ...view, turn, x: x || 0, y: y || 0 }, picture, area);
};

/** Whether the whole picture is seen: the arrows then go through the folder. */
export const fits = (view: PictureView, picture: Size, area: Size): boolean => {
  const scale = scaleOf(view, picture, area);
  const sides = sidesOf(picture, view.turn);

  return sides.width * scale <= area.width + ROUNDING && sides.height * scale <= area.height + ROUNDING;
};
