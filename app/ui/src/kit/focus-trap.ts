/**
 * The index that takes the focus after Tab (`back` for Shift+Tab) among `count` controls, wrapping; 0 when
 * `current` is outside.
 */
export const nextFocus = (count: number, current: number, back: boolean): number => {
  if (count <= 0 || current < 0 || current >= count) {
    return 0;
  }

  return (current + (back ? count - 1 : 1)) % count;
};
