import { type KeyboardEvent, type ReactElement, useRef } from 'react';

import type { ZoneTabsProps } from '../../kit';

import { useI18n } from '../../i18n';
import { Icon, iconForZone } from './icons';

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

/** The panel's places as tabs, the current one marked and alone in the tab order, with the free space. */
export function ZoneTabs({ freeSpace, tabs }: ZoneTabsProps): ReactElement {
  const { t } = useI18n();
  const tabsRef = useRef<(HTMLButtonElement | null)[]>([]);
  const current = Math.max(
    0,
    tabs.findIndex((tab) => tab.current),
  );

  const onKeyDown = (event: KeyboardEvent): void => {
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
    // eslint-disable-next-line jsx-a11y-x/interactive-supports-focus -- the focus is on the tabs, the list only routes their keys
    <div aria-label={t('ui.kit.zones')} className="mk-zones" onKeyDown={onKeyDown} role="tablist">
      <div className="mk-track">
        {tabs.map((tab, index) => (
          <button
            aria-current={tab.current ? 'true' : undefined}
            aria-selected={tab.current}
            className={tab.current ? 'mk-zone mk-track-segment' : 'mk-zone'}
            data-kind={tab.kind}
            key={tab.id}
            onClick={tab.open}
            ref={(button) => {
              tabsRef.current[index] = button;
            }}
            role="tab"
            tabIndex={index === current ? 0 : -1}
            type="button"
          >
            <Icon name={iconForZone(tab.kind)} />
            {tab.name}
          </button>
        ))}
      </div>
      {freeSpace === null ? null : <span className="mk-zones-space">{freeSpace}</span>}
    </div>
  );
}
