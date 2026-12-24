import { memo, type ReactElement } from 'react';

import type { TextRowsProps } from '../../kit';
import type { TextRowModel } from '../../logic/models';

import { pointAt } from './point-at';
import { RowText } from './row-text';
import { RowsDocument } from './rows-document';
import { TextFoot } from './text-foot';

/** Drawn again only when the rows are others: the thumb and the notes change more often. */
const Rows = memo(({ rows }: { readonly rows: readonly TextRowModel[] }): ReactElement => (
  <>
    {rows.map(({ code, line, marks, offset, selected, text }) => (
      <div className="mk-text-row" data-offset={offset} key={offset}>
        <span aria-hidden="true" className="mk-text-number">
          {line}
        </span>
        <span className="mk-text-line" data-selected={text === '' && selected !== null ? '' : undefined} dir="auto">
          <RowText code={code} marks={marks} selected={selected} text={text} />
        </span>
      </div>
    ))}
  </>
));
Rows.displayName = 'Rows';

/** The rows of a text, each with the number of its line, and how it is read under them. */
export function TextRows({ model }: TextRowsProps): ReactElement {
  return (
    <RowsDocument
      at={pointAt}
      foot={(onLeave) => <TextFoot model={model.foot} onLeave={onLeave} />}
      model={model}
      wrapped={model.wrapped}
    >
      <Rows rows={model.rows} />
    </RowsDocument>
  );
}
