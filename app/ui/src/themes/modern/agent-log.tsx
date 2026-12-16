import { type ReactElement, useEffect, useId, useRef } from 'react';

import type { AgentLogProps } from '../../kit';

import { useI18n } from '../../i18n';
import { Icon } from './icons';

/** What the agent did, under the panels: a header that folds it, and its lines, the newest in view. */
export function AgentLog({ dropped, folded, lines, onToggle }: AgentLogProps): ReactElement {
  const { t } = useI18n();
  const headerId = useId();
  const listRef = useRef<HTMLOListElement>(null);
  const newest = lines.at(-1)?.number;

  useEffect(() => {
    const list = listRef.current;
    if (list !== null) {
      list.scrollTop = list.scrollHeight;
    }
  }, [newest, folded]);

  return (
    <section aria-labelledby={headerId} className="mk-agent-log">
      <button aria-expanded={!folded} className="mk-agent-log-header" id={headerId} onClick={onToggle} type="button">
        <Icon name={folded ? 'chevron-right' : 'chevron-down'} />
        {t('ui.agent.log')}
      </button>
      <div hidden={folded}>
        {dropped === null ? null : <p className="mk-agent-log-dropped">{dropped}</p>}
        <ol className="mk-agent-log-lines" ref={listRef} role="log">
          {lines.map((line) => (
            <li className="mk-agent-log-line" data-outcome={line.kind} key={line.number}>
              <span className="mk-agent-log-number">{line.number}</span>
              <span className="mk-agent-log-tool">{line.tool}</span>
              <span className="mk-agent-log-details">{line.details}</span>
              <span className="mk-agent-log-outcome">{line.outcome}</span>
            </li>
          ))}
        </ol>
      </div>
    </section>
  );
}
