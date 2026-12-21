import type { FavouriteId, PanelId, ZoneId } from '../ipc/bindings.generated';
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

/**
 * The tab of a place that `target` is in: its zone, and the point under it (its bottom-left corner) where its menu
 * opens; `null` elsewhere. A kit marks each tab with `data-zone`.
 */
export const zoneTabAt = (target: EventTarget | null): null | { readonly point: MenuPoint; readonly zone: ZoneId } => {
  const tab = target instanceof Element ? target.closest('[data-zone]') : null;
  const id = tab?.getAttribute('data-zone') ?? '';
  const zone = Number(id);

  if (tab === null || id === '' || !Number.isInteger(zone) || zone < 0) {
    return null;
  }

  const box = tab.getBoundingClientRect();

  return { point: { x: box.left, y: box.bottom }, zone };
};

/** A favourite's tab: its panel, its favourite and the point under it where its menu opens. */
export type FavouriteTabAt = { readonly favourite: FavouriteId; readonly panel: PanelId; readonly point: MenuPoint };

/**
 * The favourite's tab that `target` is in, inside the panel marked `data-panel`: its favourite (`data-favourite`, a
 * whole number), its panel and the tab's bottom-left corner; `null` elsewhere.
 */
export const favouriteTabAt = (target: EventTarget | null): FavouriteTabAt | null => {
  const tab = target instanceof Element ? target.closest('[data-favourite]') : null;
  const id = tab?.getAttribute('data-favourite') ?? '';
  const favourite = Number(id);
  const panel = tab?.closest('[data-panel]')?.getAttribute('data-panel');

  if (tab === null || id === '' || !Number.isInteger(favourite) || favourite < 0) {
    return null;
  }
  if (panel !== 'left' && panel !== 'right') {
    return null;
  }

  const box = tab.getBoundingClientRect();

  return { favourite, panel, point: { x: box.left, y: box.bottom } };
};
