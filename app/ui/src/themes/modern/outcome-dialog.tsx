import { type ReactElement, useId } from 'react';

import type { OutcomeProps } from '../../kit';

import { useI18n } from '../../i18n';
import { Dialog } from './dialog';

/** An operation that did nothing, and why, in the kit's dialog: its lines, the reason first, and OK. */
export function OutcomeDialog({ outcome }: OutcomeProps): ReactElement {
  const { t } = useI18n();
  const linesId = useId();

  return (
    <Dialog
      describedBy={linesId}
      onClose={outcome.close}
      onKeyDown={(event) => {
        if (event.key === 'Enter') {
          event.preventDefault();
          if (!event.repeat) {
            outcome.close();
          }
        }
      }}
      role="alertdialog"
      title={outcome.summary}
    >
      <div className="mk-question">
        <div className="mk-question-content">
          {outcome.dryRun === null ? null : <p className="mk-outcome-dry-run">{outcome.dryRun}</p>}
          <ul className="mk-outcome-lines" id={linesId}>
            {outcome.lines.map((line, index) => (
              // eslint-disable-next-line @eslint-react/no-array-index-key -- lines may repeat
              <li className="mk-outcome-line" data-kind={line.kind} key={`${index}-${line.text}`}>
                <span className="mk-outcome-kind">{line.label}</span>
                <span>{line.text}</span>
              </li>
            ))}
          </ul>
        </div>
        <div className="mk-question-answers">
          <button className="mk-button" data-default="" data-variant="primary" onClick={outcome.close} type="button">
            {t('ui.outcome.ok')}
          </button>
        </div>
      </div>
    </Dialog>
  );
}
