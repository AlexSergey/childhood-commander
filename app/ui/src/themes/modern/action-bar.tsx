import type { ReactElement } from 'react';

import type { ActionBarProps } from '../../kit';

import { useI18n } from '../../i18n';

/** A toolbar of key captions and action names; a click runs the action. */
export function ActionBar({ actions }: ActionBarProps): ReactElement {
  const { t } = useI18n();

  return (
    <div aria-label={t('ui.kit.actions')} className="mk-actions" role="toolbar">
      {actions.map((action) => (
        <button
          className="mk-button mk-action"
          data-size="small"
          data-variant="ghost"
          key={action.id}
          onClick={action.run}
          title={action.description}
          type="button"
        >
          {action.key === null ? null : <kbd className="mk-action-key">{action.key}</kbd>}
          <span>{action.name}</span>
        </button>
      ))}
    </div>
  );
}
