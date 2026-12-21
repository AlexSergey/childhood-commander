import {
  type KeyboardEvent,
  type MouseEvent,
  type ReactElement,
  useEffect,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';

import type { ZoneTabsProps } from '../../kit';
import type { ZoneTabModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { AddFavourite, FavouriteTabs } from './favourite-tabs';
import { Icon, iconForZone } from './icons';
import { useRowEnds } from './use-row-ends';
import { ZoneNotice, type ZoneNoticeProps } from './zone-notice';

// The press of the button leaves the focus where it was: the keyboard's place is the tab.
const keepFocus = (event: MouseEvent): void => {
  event.preventDefault();
};

// A button is pressed by Space when the key goes up: a tab never is. Whether the key was Space.
const refuseSpace = (event: KeyboardEvent): boolean => {
  if (event.key !== ' ') {
    return false;
  }
  event.preventDefault();

  return true;
};

// The tab to focus for a key, from the focused one; `null` for a key the tabs do not handle.
const targetOf = (key: string, from: number, count: number): null | number => {
  switch (key) {
    case 'ArrowLeft': {
      return (from + count - 1) % count;
    }
    case 'ArrowRight': {
      return (from + 1) % count;
    }
    case 'End': {
      return count - 1;
    }
    case 'Home': {
      return 0;
    }
    default: {
      return null;
    }
  }
};

/** The tab under the pointer or with the keyboard's focus, and whether its name is cut. */
type Pointed = { readonly button: HTMLElement; readonly cut: boolean; readonly id: number };

const pointed = (id: number, button: HTMLElement): Pointed => ({
  button,
  cut: Array.from(button.querySelectorAll('.mk-zone-name > span')).some((name) => name.scrollWidth > name.clientWidth),
  id,
});

// The same tab after the window changed its width.
const pointedAgain = (at: null | Pointed): null | Pointed => (at === null ? null : pointed(at.id, at.button));

// What a tab cannot show in words: the kind of a volume, that it is read only, why the place cannot be used now.
const linesOf = ({ notice, volume }: ZoneTabModel, readOnly: string): readonly string[] =>
  [volume?.what ?? null, volume?.readOnly === true ? readOnly : null, notice].filter((line) => line !== null);

// A volume that is not mounted: drawn muted, its notice no warning.
const isUnmounted = ({ volume }: ZoneTabModel): boolean => volume?.mounted === false;

// What there is to say of it; `null` for nothing, also when its tab went away.
const saidOf = (tabs: ZoneTabsProps['tabs'], at: null | Pointed, readOnly: string): null | ZoneNoticeProps => {
  const tab = tabs.find((one) => one.id === at?.id);
  if (tab === undefined) {
    return null;
  }
  const lines = linesOf(tab, readOnly);
  const name = at?.cut === true ? tab.name : null;

  return name === null && lines.length === 0
    ? null
    : { lines, name, warning: tab.notice !== null && !isUnmounted(tab) };
};

// Scrolls the row until the tab's item, its button with it, is whole and clear of the faded ends.
const reveal = (button: HTMLElement | null | undefined): void => {
  const slot = button?.parentElement;
  if (typeof slot?.scrollIntoView === 'function') {
    slot.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
};

// Puts the bubble under the tab `at`, moved in to stay whole inside the row. The inset it keeps from the row's edges
// is the stylesheet's `inset-inline-start`, read with the bubble's own place cleared; one that is no length leaves it
// where the stylesheet puts it.
const placeUnder = (bubble: HTMLElement, at: HTMLElement): void => {
  const row = bubble.offsetParent;
  bubble.style.insetInlineStart = '';
  const inset = Number.parseFloat(getComputedStyle(bubble).insetInlineStart);
  if (!(row instanceof HTMLElement) || !Number.isFinite(inset)) {
    return;
  }
  const [tab, box] = [at.getBoundingClientRect(), row.getBoundingClientRect()];
  const start = getComputedStyle(row).direction === 'rtl' ? box.right - tab.right : tab.left - box.left;
  const last = row.clientWidth - bubble.offsetWidth - inset;
  bubble.style.insetInlineStart = `${String(Math.max(inset, Math.min(start, last)))}px`;
};

/**
 * The panel's places as tabs, the current one marked and alone in the tab order, then the favourites; the free space and
 * `+` after them, outside the part that scrolls. The arrows move along the places and the favourites; the place or the
 * favourite the panel goes to is scrolled into view, and an end with more behind it fades. A place that cannot be used
 * now has an exclamation mark, a read-only volume a lock; a volume that is not mounted is muted and
 * dashed instead. Why, what a volume is on and a name that is cut show under the tabs on hover and on the keyboard's
 * focus. Of a storage's name the device's half is cut first.
 */
export function ZoneTabs({
  addLabel,
  favourites,
  favouritesReadOnly,
  freeSpace,
  onAdd,
  onMove,
  tabs,
}: ZoneTabsProps): ReactElement {
  const { t } = useI18n();
  const tabsRef = useRef<(HTMLButtonElement | null)[]>([]);
  const noticeId = useId();
  const [hovered, setHovered] = useState<null | Pointed>(null);
  const [focused, setFocused] = useState<null | Pointed>(null);
  useEffect(() => {
    const measure = (): void => {
      setHovered(pointedAgain);
      setFocused(pointedAgain);
    };
    window.addEventListener('resize', measure);

    return (): void => {
      window.removeEventListener('resize', measure);
    };
  }, []);
  const readOnly = t('ui.zone.read-only');
  // The pointer's tab, else the focused one: the bubble speaks of one of them.
  const spoken = saidOf(tabs, hovered, readOnly) === null ? focused : hovered;
  const said = saidOf(tabs, spoken, readOnly);
  const bubbleRef = useRef<HTMLDivElement>(null);
  const rowRef = useRef<HTMLDivElement>(null);
  const { more, onScroll } = useRowEnds(rowRef);
  // Again on each drawing, and when the row of tabs scrolls under it.
  const placeBubble = (): void => {
    if (bubbleRef.current !== null && spoken !== null) {
      placeUnder(bubbleRef.current, spoken.button);
    }
  };
  useLayoutEffect(placeBubble);
  const current = Math.max(
    0,
    tabs.findIndex((tab) => tab.current),
  );
  const place = tabs[current]?.id;
  const favourite = favourites.find((tab) => tab.current)?.id;
  const reachPlace = useEffectEvent((): void => {
    reveal(tabsRef.current[current]);
  });
  const reachFavourite = useEffectEvent((): void => {
    reveal(tabsRef.current[tabs.length + favourites.findIndex((tab) => tab.current)]);
  });
  useEffect(() => {
    reachPlace();
  }, [place]);
  // After the place's: the favourite is what the panel shows. One left leaves the row where it is.
  useEffect(() => {
    if (favourite !== undefined) {
      reachFavourite();
    }
  }, [favourite]);

  const onKeyDown = (event: KeyboardEvent): void => {
    // Space never presses a tab: it goes on to the keymap, whose select it is. Enter opens the tab.
    if (refuseSpace(event)) {
      return;
    }
    if (event.key === 'Escape' && said !== null) {
      event.preventDefault();
      event.stopPropagation();
      setHovered(null);
      setFocused(null);

      return;
    }
    const from = tabsRef.current.findIndex((button) => button === event.target);
    // The places and the favourites: one row of tabs for the keys.
    const to = from < 0 ? null : targetOf(event.key, from, tabs.length + favourites.length);
    if (to === null) {
      return;
    }
    // The core's keymap listens on the window: a key the tabs handled is theirs alone.
    event.preventDefault();
    event.stopPropagation();
    tabsRef.current[to]?.focus({ preventScroll: true });
    reveal(tabsRef.current[to]);
  };

  return (
    <div className="mk-zones-row" data-favourites={favourites.length === 0 ? undefined : ''}>
      {/* eslint-disable-next-line jsx-a11y-x/interactive-supports-focus -- the focus is on the tabs, the list only routes their keys */}
      <div
        aria-label={t('ui.kit.zones')}
        className="mk-zones"
        data-more={more}
        onKeyDown={onKeyDown}
        onKeyUp={refuseSpace}
        onScroll={() => {
          placeBubble();
          onScroll();
        }}
        ref={rowRef}
        role="tablist"
      >
        <div className="mk-track">
          {tabs.map((tab, index) => (
            <span
              className={tab.current ? 'mk-zone-slot mk-track-segment' : 'mk-zone-slot'}
              key={tab.id}
              role="presentation"
            >
              <button
                aria-describedby={linesOf(tab, readOnly).length === 0 ? undefined : `${noticeId}-${tab.id}`}
                aria-label={tab.parts === null ? undefined : tab.name}
                aria-selected={tab.current}
                className={isUnmounted(tab) ? 'mk-zone mk-zone-unmounted' : 'mk-zone'}
                data-kind={tab.kind}
                data-zone={tab.id}
                onBlur={() => {
                  setFocused(null);
                }}
                onClick={tab.open}
                onContextMenu={(event) => {
                  event.preventDefault();
                  event.stopPropagation();
                  tab.menu({ x: event.clientX, y: event.clientY });
                }}
                onFocus={(event) => {
                  // A press of the pointer gives the focus too, and its message goes with the pointer.
                  setFocused(
                    event.currentTarget.matches(':focus-visible') ? pointed(tab.id, event.currentTarget) : null,
                  );
                }}
                onMouseEnter={(event) => {
                  setHovered(pointed(tab.id, event.currentTarget));
                }}
                onMouseLeave={() => {
                  setHovered(null);
                }}
                ref={(button) => {
                  tabsRef.current[index] = button;
                }}
                role="tab"
                tabIndex={index === current ? 0 : -1}
                type="button"
              >
                <Icon name={iconForZone(tab)} />
                {tab.parts === null ? (
                  <span className="mk-zone-name">
                    <span>{tab.name}</span>
                  </span>
                ) : (
                  <span className="mk-zone-name mk-zone-parts">
                    <span>{tab.parts.device}</span>
                    <span>{tab.parts.storage}</span>
                  </span>
                )}
                {tab.volume?.readOnly === true ? (
                  <span className="mk-zone-lock">
                    <Icon name="lock" />
                  </span>
                ) : null}
                {tab.notice === null || isUnmounted(tab) ? null : (
                  <span className="mk-zone-mark">
                    <Icon name="alert" />
                  </span>
                )}
              </button>
              {tab.eject === null ? null : (
                <button
                  aria-hidden="true"
                  className="mk-zone-eject"
                  onClick={tab.eject.run}
                  onMouseDown={keepFocus}
                  tabIndex={-1}
                  title={tab.eject.label}
                  type="button"
                >
                  <Icon name="eject" />
                </button>
              )}
            </span>
          ))}
          <FavouriteTabs
            favourites={favourites}
            favouritesReadOnly={favouritesReadOnly}
            onMove={onMove}
            register={(index, button) => {
              tabsRef.current[tabs.length + index] = button;
            }}
          />
        </div>
      </div>
      {freeSpace === null ? null : <span className="mk-zones-space">{freeSpace}</span>}
      <AddFavourite addLabel={addLabel} favouritesReadOnly={favouritesReadOnly} onAdd={onAdd} />
      {tabs.map((tab) => (
        <span hidden id={`${noticeId}-${tab.id}`} key={tab.id}>
          {linesOf(tab, readOnly).join(' ')}
        </span>
      ))}
      {said === null ? null : <ZoneNotice {...said} ref={bubbleRef} />}
    </div>
  );
}
