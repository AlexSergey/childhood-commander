import { Fragment, type ReactElement, useId } from 'react';

import type { SettingRowModel, TextPart } from '../../logic/models';

import { Icon } from './icons';
import { SettingControl } from './setting-control';

/** A text with the settings search's matches in `<mark>`. */
export function MarkedText({ parts }: { readonly parts: readonly TextPart[] }): ReactElement {
  return (
    <>
      {parts.map((part, index) =>
        part.mark ? (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- the parts of one text have no identity but their place
          <mark className="mk-settings-mark" key={index}>
            {part.text}
          </mark>
        ) : (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- the parts of one text have no identity but their place
          <Fragment key={index}>{part.text}</Fragment>
        ),
      )}
    </>
  );
}

/** One setting: its label and description beside its control, its stored value's problem under the description. */
export function SettingsRow({ row }: { readonly row: SettingRowModel }): ReactElement {
  const labelId = useId();
  const descriptionId = useId();
  const problemId = useId();

  return (
    <div aria-labelledby={labelId} className="mk-settings-row" data-setting={row.key} role="group">
      <div className="mk-settings-row-text">
        <p className="mk-settings-row-label" id={labelId}>
          <MarkedText parts={row.label} />
        </p>
        <p className="mk-settings-row-description" id={descriptionId}>
          <MarkedText parts={row.description} />
        </p>
        {row.problem === null ? null : (
          <p className="mk-settings-row-problem">
            <Icon name="alert" />
            <span id={problemId}>{row.problem}</span>
          </p>
        )}
      </div>
      <div className="mk-settings-row-control">
        <SettingControl
          control={row.control}
          describedBy={row.problem === null ? descriptionId : `${descriptionId} ${problemId}`}
          labelId={labelId}
        />
      </div>
    </div>
  );
}
