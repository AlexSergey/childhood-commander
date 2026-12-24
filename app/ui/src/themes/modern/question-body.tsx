import { type ReactElement, useId } from 'react';

import type { ItemModel, QuestionBodyModel, RefusedModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { noteIds } from '../../kit';
import { Icon, iconForEntry } from './icons';

type ProgramModel = Extract<QuestionBodyModel, { readonly kind: 'program' }>;

/** What the question is about: the names of a delete or a transfer (with what the destination refuses and the notes),
 * a failed item and its reason. */
export function QuestionBody({
  body,
  notesId,
}: {
  readonly body: QuestionBodyModel;
  /** Of it the notes' ids are made (`noteIds`). */
  readonly notesId: string;
}): null | ReactElement {
  switch (body.kind) {
    // The message is all of it.
    case 'address':
    case 'form': {
      return null;
    }
    case 'conflict': {
      return <ConflictBody existing={body.existing} incoming={body.incoming} />;
    }
    case 'delete': {
      return (
        <>
          <Names more={body.more} names={body.names} />
          <Notes ids={noteIds(body, notesId)} notes={body.notes} />
        </>
      );
    }
    case 'error': {
      return (
        <>
          <p className="mk-question-path">{body.item}</p>
          <p>{body.reason}</p>
        </>
      );
    }
    case 'notes': {
      return <Notes ids={noteIds(body, notesId)} notes={body.notes} />;
    }
    case 'program': {
      return <ProgramBody body={body} />;
    }
    case 'protected': {
      return <p className="mk-question-path">{body.item}</p>;
    }
    case 'transfer': {
      return (
        <>
          <Names more={body.more} names={body.names} />
          <Refused more={body.moreRefused} refused={body.refused} />
          <Notes ids={noteIds(body, notesId)} notes={body.notes} />
        </>
      );
    }
  }
}

function ConflictBody({
  existing,
  incoming,
}: {
  readonly existing: ItemModel;
  readonly incoming: ItemModel;
}): ReactElement {
  const { t } = useI18n();

  return (
    <div className="mk-question-pair">
      <ConflictItem heading={t('ui.question.existing')} item={existing} />
      <ConflictItem heading={t('ui.question.incoming')} item={incoming} />
    </div>
  );
}

function ConflictItem({ heading, item }: { readonly heading: string; readonly item: ItemModel }): ReactElement {
  const { t } = useI18n();
  const headingId = useId();

  return (
    <div aria-labelledby={headingId} className="mk-question-item" role="group">
      <p className="mk-question-item-heading" id={headingId}>
        {heading}
      </p>
      <p className="mk-question-item-name">
        <Icon name={iconForEntry(item.kind)} />
        {item.name}
      </p>
      <p>{item.size}</p>
      <p>
        {item.modified}
        {item.newer ? <span className="mk-question-newer"> {t('ui.question.newer')}</span> : null}
      </p>
    </div>
  );
}

function Names({ more, names }: { readonly more: null | string; readonly names: readonly string[] }): ReactElement {
  return (
    <>
      <ul className="mk-question-names">
        {names.map((name, index) => (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- names may repeat
          <li key={`${index}-${name}`}>{name}</li>
        ))}
      </ul>
      {more === null ? null : <p className="mk-question-more">{more}</p>}
    </>
  );
}

function Notes({ ids, notes }: { readonly ids: readonly string[]; readonly notes: readonly string[] }): ReactElement {
  return (
    <>
      {notes.map((note, index) => (
        // eslint-disable-next-line @eslint-react/no-array-index-key -- notes may repeat
        <p className="mk-question-note" id={ids[index]} key={`${index}-${note}`}>
          {note}
        </p>
      ))}
    </>
  );
}

function ProgramBody({ body }: { readonly body: ProgramModel }): ReactElement {
  const { t } = useI18n();
  const argumentsId = useId();

  return (
    <>
      <p className="mk-question-item-heading">{t('ui.question.program')}</p>
      <p className="mk-question-path">{body.program}</p>
      <p className="mk-question-item-heading" id={argumentsId}>
        {t('ui.question.arguments')}
      </p>
      <ul aria-labelledby={argumentsId} className="mk-question-args">
        {body.args.map((arg, index) => (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- arguments may repeat
          <li data-empty={arg.empty ? '' : undefined} key={`${index}-${arg.text}`}>
            {arg.text}
          </li>
        ))}
      </ul>
      <p className="mk-question-item-heading">{t('ui.question.folder')}</p>
      <p className="mk-question-path">{body.folder}</p>
      <p className="mk-question-note">{body.note}</p>
    </>
  );
}

function Refused({
  more,
  refused,
}: {
  readonly more: null | string;
  readonly refused: readonly RefusedModel[];
}): null | ReactElement {
  if (refused.length === 0 && more === null) {
    return null;
  }

  return (
    <>
      <ul className="mk-question-refused">
        {refused.map((item, index) => (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- names may repeat
          <li key={`${index}-${item.name}`}>
            <span className="mk-question-refused-name">{item.name}</span>
            <span className="mk-question-refused-reason">{item.reason}</span>
          </li>
        ))}
      </ul>
      {more === null ? null : <p className="mk-question-more">{more}</p>}
    </>
  );
}
