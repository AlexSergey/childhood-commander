import type { ReactElement } from 'react';

import type { OutcomeProps } from '../../kit';
import type { OutcomeTone } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Icon, type IconName } from './icons';

const ICONS: Readonly<Record<OutcomeTone, IconName>> = {
  cancelled: 'minus',
  done: 'check',
  failed: 'close',
  refused: 'close',
  warning: 'alert',
};

/** How the last operation ended: a status strip in the frame's operation slot, its lines behind Details. */
export function Outcome({ outcome }: OutcomeProps): ReactElement {
  const { t } = useI18n();
  const { dryRun, lines, summary, tone } = outcome;

  return (
    <div aria-live="polite" className="mk-outcome" data-tone={tone} role="status">
      <span className="mk-outcome-icon">
        <Icon name={ICONS[tone]} />
      </span>
      <div className="mk-outcome-body">
        <p className="mk-outcome-summary">{summary}</p>
        {dryRun === null ? null : <p className="mk-outcome-dry-run">{dryRun}</p>}
        {lines.length === 0 ? null : (
          <details className="mk-outcome-details" open={outcome.linesOpen}>
            <summary className="mk-outcome-toggle">{t('ui.outcome.lines')}</summary>
            <ul className="mk-outcome-lines">
              {lines.map((line, index) => (
                // eslint-disable-next-line @eslint-react/no-array-index-key -- lines may repeat
                <li className="mk-outcome-line" data-kind={line.kind} key={`${index}-${line.text}`}>
                  <span className="mk-outcome-kind">{line.label}</span>
                  <span>{line.text}</span>
                </li>
              ))}
            </ul>
          </details>
        )}
      </div>
      <button className="mk-button" data-variant="ghost" onClick={outcome.close} type="button">
        {t('ui.outcome.close')}
      </button>
    </div>
  );
}
