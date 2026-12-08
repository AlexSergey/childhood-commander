import type { ReactElement } from 'react';

import type { ProgressProps } from '../../kit';

import { useI18n } from '../../i18n';

/** A bar named by its label, the item being handled and the detail under it; an unknown total is indeterminate. */
export function Progress({ current, detail, done, label, onCancel, total }: ProgressProps): ReactElement {
  const { t } = useI18n();

  return (
    <div className="mk-progress">
      <progress
        aria-label={label}
        className="mk-progress-bar"
        max={total ?? undefined}
        value={total === null ? undefined : done}
      />
      <span className="mk-progress-title">{label}</span>
      {current === null ? null : <span className="mk-progress-current">{current}</span>}
      {detail === null ? null : <span className="mk-progress-detail">{detail}</span>}
      {onCancel === null ? null : (
        <button className="mk-button" data-variant="secondary" onClick={onCancel} type="button">
          {t('ui.kit.cancel')}
        </button>
      )}
    </div>
  );
}
