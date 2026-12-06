import type { ReactElement } from 'react';

import type { ConfirmProps } from '../../kit';

import { useI18n } from '../../i18n';

/** A question naming the items. `data-default` marks Cancel when dangerous, else Confirm; the dialog focuses it. */
export function Confirm({ confirm, items, onCancel, onConfirm, question, tone }: ConfirmProps): ReactElement {
  const { t } = useI18n();
  const danger = tone === 'danger';

  return (
    <div className="mk-confirm">
      <p>{question}</p>
      <ul className="mk-confirm-items">
        {items.map((item, index) => (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- names may repeat
          <li key={`${index}-${item}`}>{item}</li>
        ))}
      </ul>
      <div className="mk-confirm-buttons">
        <button
          className="mk-button"
          data-default={danger ? '' : undefined}
          data-variant="secondary"
          onClick={onCancel}
          type="button"
        >
          {t('ui.kit.cancel')}
        </button>
        <button
          className="mk-button"
          data-default={danger ? undefined : ''}
          data-variant={danger ? 'danger' : 'primary'}
          onClick={onConfirm}
          type="button"
        >
          {confirm}
        </button>
      </div>
    </div>
  );
}
