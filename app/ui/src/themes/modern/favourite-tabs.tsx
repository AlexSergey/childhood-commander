import { type DragEvent, type MouseEvent, type ReactElement, useRef } from 'react';

import type { ZoneTabsProps } from '../../kit';
import type { FavouriteTabModel } from '../../logic/models';
import type { MenuPoint } from '../../logic/use-native-menu';

import { Icon } from './icons';

type FavouriteTabsProps = Pick<ZoneTabsProps, 'favourites' | 'favouritesReadOnly' | 'onMove'> & {
  /** Gives the row's keys the tab at `index` of the favourites. */
  readonly register: (index: number, button: HTMLButtonElement | null) => void;
};

// Under the tab: where a group's folders drop down, whether the pointer or a key pressed it.
const underTab = (event: MouseEvent<HTMLElement>): MenuPoint => {
  const box = event.currentTarget.getBoundingClientRect();

  return { x: box.left, y: box.bottom };
};

const classOf = (tab: FavouriteTabModel): string =>
  tab.available ? 'mk-zone mk-favourite' : 'mk-zone mk-favourite mk-favourite-greyed';

/**
 * `+`: adds the panel's folder; outside the scrolling row, so it is never scrolled away. While the list is read-only it
 * is off by `aria-disabled` alone, so it keeps the focus it may have.
 */
export function AddFavourite({
  addLabel,
  favouritesReadOnly,
  onAdd,
}: Pick<ZoneTabsProps, 'addLabel' | 'favouritesReadOnly' | 'onAdd'>): ReactElement {
  return (
    <button
      aria-disabled={favouritesReadOnly ? true : undefined}
      aria-label={addLabel}
      className="mk-favourite-add"
      onClick={favouritesReadOnly ? undefined : onAdd}
      title={addLabel}
      type="button"
    >
      <Icon name="plus" />
    </button>
  );
}

/**
 * The favourites after the places. A tab not available is greyed; a group's tab drops its folders down; the one the
 * panel shows is `aria-current`, never a second selected tab. A tab is dragged among the favourites alone, unless the
 * list is read-only: its drop on another names that one's place.
 */
export function FavouriteTabs({ favourites, favouritesReadOnly, onMove, register }: FavouriteTabsProps): ReactElement {
  const draggedRef = useRef<null | number>(null);

  const allowDrop = (event: DragEvent): void => {
    if (draggedRef.current !== null) {
      event.preventDefault();
    }
  };

  const dropAt = (event: DragEvent, index: number): void => {
    const moved = draggedRef.current;
    draggedRef.current = null;
    if (moved === null) {
      return;
    }
    event.preventDefault();
    if (favourites[index]?.id !== moved) {
      onMove(moved, index);
    }
  };

  return (
    <>
      {favourites.map((tab, index) => (
        <span className="mk-zone-slot" key={tab.id} role="presentation">
          <button
            aria-current={tab.current ? 'true' : undefined}
            aria-disabled={tab.available ? undefined : true}
            aria-haspopup={tab.kind === 'group' ? 'menu' : undefined}
            aria-selected={false}
            className={classOf(tab)}
            data-favourite={tab.id}
            data-kind={tab.kind}
            draggable={!favouritesReadOnly}
            onClick={(event) => {
              tab.open(underTab(event));
            }}
            onContextMenu={(event) => {
              event.preventDefault();
              event.stopPropagation();
              tab.menu({ x: event.clientX, y: event.clientY });
            }}
            onDragEnd={() => {
              draggedRef.current = null;
            }}
            onDragOver={allowDrop}
            onDragStart={(event) => {
              draggedRef.current = tab.id;
              event.dataTransfer.effectAllowed = 'move';
              event.dataTransfer.setData('text/plain', String(tab.id));
            }}
            onDrop={(event) => {
              dropAt(event, index);
            }}
            ref={(button) => {
              register(index, button);
            }}
            role="tab"
            tabIndex={-1}
            title={tab.name}
            type="button"
          >
            <Icon name={tab.kind === 'group' ? 'folder' : 'star'} />
            <span className="mk-zone-name">
              <span>{tab.name}</span>
            </span>
            {tab.kind === 'group' ? <Icon name="chevron-down" /> : null}
          </button>
        </span>
      ))}
    </>
  );
}
