import type { ReactElement } from 'react';

import type { ProgressProps } from '../../kit';

import { useI18n } from '../../i18n';

/** A bar with the core's label; an unknown total draws an indeterminate bar. */
export function Progress({ done, label, onCancel, total }: ProgressProps): ReactElement {
  const { t } = useI18n();

  return (
    <div className="mk-progress">
      <progress
        aria-label={label}
        className="mk-progress-bar"
        max={total ?? undefined}
        value={total === null ? undefined : done}
      />
      <span>{label}</span>
      {onCancel === null ? null : (
        <button className="mk-button" data-variant="secondary" onClick={onCancel} type="button">
          {t('ui.kit.cancel')}
        </button>
      )}
    </div>
  );
}
