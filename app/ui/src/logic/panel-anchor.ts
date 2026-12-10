import type { PanelId } from '../ipc/bindings.generated';
import type { MenuPoint } from './use-native-menu';

// How far inside the corner a menu opens, in logical pixels.
const INSET = 8;

/**
 * The point a menu of `panel` pops up at: 8 logical pixels inside the top-left corner of the element marked
 * `data-panel={panel}` (the kit's panel root); the window's 8, 8 when none is drawn.
 */
export const panelAnchor = (panel: PanelId): MenuPoint => {
  const element = document.querySelector(`[data-panel="${panel}"]`);
  const corner = element?.getBoundingClientRect();

  return { x: (corner?.left ?? 0) + INSET, y: (corner?.top ?? 0) + INSET };
};

/**
 * Where the keymap's context menu opens: the bottom-left corner of `panel`'s cursor row, else the panel's top-left,
 * else the window's.
 */
export const cursorAnchor = (panel: PanelId): MenuPoint => {
  const row = document.querySelector(`[data-panel="${panel}"] [role="option"][aria-selected="true"]`);

  if (row === null) {
    return panelAnchor(panel);
  }

  const box = row.getBoundingClientRect();

  return { x: box.left, y: box.bottom };
};
