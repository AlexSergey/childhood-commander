import type { ReactElement } from 'react';

import type { AgentMarkProps } from '../../kit';

import { useI18n } from '../../i18n';
import { Icon } from './icons';

/** The title bar's mark while an agent controls the window: its words, an icon, and Disconnect. */
export function AgentMark({ onDisconnect }: AgentMarkProps): ReactElement {
  const { t } = useI18n();
  const words = t('ui.agent.mark');

  return (
    <div className="mk-agent-mark" role="status">
      <Icon name="agent" />
      <span className="mk-agent-mark-words" title={words}>
        {words}
      </span>
      <button className="mk-button" data-size="small" data-variant="secondary" onClick={onDisconnect} type="button">
        {t('ui.agent.disconnect')}
      </button>
    </div>
  );
}
