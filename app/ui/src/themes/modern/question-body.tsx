import { type ReactElement, useId } from 'react';

import type { ItemModel, QuestionBodyModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Icon, iconForEntry } from './icons';

/** What the question is about: the names of a delete or a transfer, a failed item and its reason. */
export function QuestionBody({ body }: { readonly body: QuestionBodyModel }): null | ReactElement {
  switch (body.kind) {
    case 'conflict': {
      return <ConflictBody existing={body.existing} incoming={body.incoming} />;
    }
    case 'delete':
    case 'transfer': {
      return <Names more={body.more} names={body.names} />;
    }
    case 'error': {
      return (
        <>
          <p className="mk-question-path">{body.item}</p>
          <p>{body.reason}</p>
        </>
      );
    }
    case 'form': {
      return null;
    }
    case 'protected': {
      return <p className="mk-question-path">{body.item}</p>;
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
