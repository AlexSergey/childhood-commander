import type { ReactElement } from 'react';

import type { ModuleViewProps } from '../../kit';

import { Dialog } from './dialog';
import { Progress } from './progress';

/** A module view in a dialog: text, list or progress. */
export function ModuleView({ view }: ModuleViewProps): ReactElement {
  const { body } = view;

  return (
    <Dialog onClose={view.close} title={view.title}>
      {body.kind === 'text' ? <p className="mk-view-text">{body.text}</p> : null}
      {body.kind === 'list' ? (
        <ul>
          {body.items.map((item, index) => (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- lines may repeat
            <li key={`${index}-${item}`}>{item}</li>
          ))}
        </ul>
      ) : null}
      {body.kind === 'progress' ? (
        <Progress current={null} detail={null} done={body.done} label={body.label} onCancel={null} total={body.total} />
      ) : null}
    </Dialog>
  );
}
