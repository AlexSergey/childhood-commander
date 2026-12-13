import type { ReactElement } from 'react';

export type ZoneNoticeProps = {
  /** The whole name of the place, when its tab is too narrow for it. */
  readonly name: null | string;
  /** Why the place cannot be used now. */
  readonly notice: null | string;
};

/** What a place's tab has no room for, in a small bubble under the tabs. */
export function ZoneNotice({ name, notice }: ZoneNoticeProps): ReactElement {
  return (
    <div className="mk-zone-notice" data-tone={notice === null ? undefined : 'warning'} role="tooltip">
      {name === null ? null : <p>{name}</p>}
      {notice === null ? null : <p>{notice}</p>}
    </div>
  );
}
