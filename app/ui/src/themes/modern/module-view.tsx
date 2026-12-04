import type { ReactElement } from 'react';

import type { ModuleViewProps } from '../../kit';

import { Confirm } from './confirm';
import { Dialog } from './dialog';
import { Progress } from './progress';

/** A module view in a dialog: text, list, progress or confirm. */
export function ModuleView({ view }: ModuleViewProps): ReactElement {
  const { body } = view;

  return (
    <Dialog onClose={view.close} title={view.title}>
      {body.kind === 'text' ? <p>{body.text}</p> : null}
      {body.kind === 'list' ? (
        <ul>
          {body.items.map((item, index) => (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- lines may repeat
            <li key={`${index}-${item}`}>{item}</li>
          ))}
        </ul>
      ) : null}
      {body.kind === 'progress' ? (
        <Progress done={body.done} label={body.label} onCancel={null} total={body.total} />
      ) : null}
      {body.kind === 'confirm' ? (
        <Confirm
          confirm={body.confirm}
          items={body.items}
          onCancel={view.close}
          onConfirm={body.answer}
          question={body.question}
          tone={body.tone}
        />
      ) : null}
    </Dialog>
  );
}
