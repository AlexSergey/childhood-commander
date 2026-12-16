import type { ReactElement } from 'react';

import type { StatusBarProps } from '../../kit';

import { useI18n } from '../../i18n';

/** A panel's status line; rows that may be out of date are said first. */
export function StatusBar({ stale, text }: StatusBarProps): ReactElement {
  const { t } = useI18n();

  return (
    <p className="mk-status">
      <span aria-live="polite">
        {stale ? <strong className="mk-status-stale">{t('ui.panel.not-current')}</strong> : null}
      </span>
      {stale ? ' ' : null}
      {text}
    </p>
  );
}
