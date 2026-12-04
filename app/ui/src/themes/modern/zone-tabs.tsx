import type { ReactElement } from 'react';

import type { ZoneTabsProps } from '../../kit';

import { useI18n } from '../../i18n';

/** The panel's places as tabs, the current one marked, with the free space. */
export function ZoneTabs({ freeSpace, tabs }: ZoneTabsProps): ReactElement {
  const { t } = useI18n();

  return (
    <div aria-label={t('ui.kit.zones')} className="mk-zones" role="tablist">
      {tabs.map((tab) => (
        <button
          aria-current={tab.current ? 'true' : undefined}
          aria-selected={tab.current}
          className="mk-zone"
          data-kind={tab.kind}
          key={tab.id}
          onClick={tab.open}
          role="tab"
          type="button"
        >
          {tab.name}
        </button>
      ))}
      {freeSpace === null ? null : <span className="mk-zones-space">{freeSpace}</span>}
    </div>
  );
}
