import { type KeyboardEvent, type ReactElement, useEffect, useId, useRef, useState } from 'react';

import type { ZoneTabsProps } from '../../kit';

import { useI18n } from '../../i18n';
import { Icon, iconForZone } from './icons';
import { ZoneNotice, type ZoneNoticeProps } from './zone-notice';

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

// What there is to say of it; `null` for nothing, also when its tab went away.
const saidOf = (tabs: ZoneTabsProps['tabs'], at: null | Pointed): null | ZoneNoticeProps => {
  const tab = tabs.find((one) => one.id === at?.id);
  if (tab === undefined || (tab.notice === null && at?.cut !== true)) {
    return null;
  }

  return { name: at?.cut === true ? tab.name : null, notice: tab.notice };
};

/**
 * The panel's places as tabs, the current one marked and alone in the tab order, with the free space. A place that
 * cannot be used now has an exclamation mark; why, and a name that is cut, shows under the tabs on hover and on the
 * keyboard's focus. Of a storage's name the device's half is cut first.
 */
export function ZoneTabs({ freeSpace, tabs }: ZoneTabsProps): ReactElement {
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
  const said = saidOf(tabs, hovered) ?? saidOf(tabs, focused);
  const current = Math.max(
    0,
    tabs.findIndex((tab) => tab.current),
  );

  const onKeyDown = (event: KeyboardEvent): void => {
    if (event.key === 'Escape' && said !== null) {
      event.preventDefault();
      event.stopPropagation();
      setHovered(null);
      setFocused(null);

      return;
    }
    const from = tabsRef.current.findIndex((button) => button === event.target);
    const to = from < 0 ? null : targetOf(event.key, from, tabs.length);
    if (to === null) {
      return;
    }
    // The core's keymap listens on the window: a key the tabs handled is theirs alone.
    event.preventDefault();
    event.stopPropagation();
    tabsRef.current[to]?.focus();
  };

  return (
    <div className="mk-zones-row">
      {/* eslint-disable-next-line jsx-a11y-x/interactive-supports-focus -- the focus is on the tabs, the list only routes their keys */}
      <div aria-label={t('ui.kit.zones')} className="mk-zones" onKeyDown={onKeyDown} role="tablist">
        <div className="mk-track">
          {tabs.map((tab, index) => (
            <button
              aria-current={tab.current ? 'true' : undefined}
              aria-describedby={tab.notice === null ? undefined : `${noticeId}-${tab.id}`}
              aria-label={tab.parts === null ? undefined : tab.name}
              aria-selected={tab.current}
              className={tab.current ? 'mk-zone mk-track-segment' : 'mk-zone'}
              data-kind={tab.kind}
              key={tab.id}
              onBlur={() => {
                setFocused(null);
              }}
              onClick={tab.open}
              onFocus={(event) => {
                // A press of the pointer gives the focus too, and its message goes with the pointer.
                setFocused(event.currentTarget.matches(':focus-visible') ? pointed(tab.id, event.currentTarget) : null);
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
              <Icon name={iconForZone(tab.kind)} />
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
              {tab.notice === null ? null : (
                <span className="mk-zone-mark">
                  <Icon name="alert" />
                </span>
              )}
            </button>
          ))}
        </div>
        {freeSpace === null ? null : <span className="mk-zones-space">{freeSpace}</span>}
      </div>
      {tabs.map((tab) =>
        tab.notice === null ? null : (
          <span hidden id={`${noticeId}-${tab.id}`} key={tab.id}>
            {tab.notice}
          </span>
        ),
      )}
      {said === null ? null : <ZoneNotice {...said} />}
    </div>
  );
}
