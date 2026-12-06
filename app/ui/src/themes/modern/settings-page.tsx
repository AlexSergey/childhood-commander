import type { ReactElement } from 'react';

import type { SettingsNoticeModel, SettingsPageModel } from '../../logic/models';

import { Notice } from './notice';
import { MarkedText, SettingsRow } from './settings-row';

/** One section's page: the settings file's notice, the title and description, one panel of rows. */
export function SettingsPage({
  notice,
  page,
}: {
  readonly notice: null | SettingsNoticeModel;
  readonly page: SettingsPageModel;
}): ReactElement {
  return (
    <>
      {notice === null ? null : <Notice text={notice.text} title={notice.title} tone="warning" />}
      <div className="mk-settings-heading">
        <h1 className="mk-settings-title">
          <MarkedText parts={page.title} />
        </h1>
        <p className="mk-settings-description">{page.description}</p>
      </div>
      <div className="mk-settings-panel">
        {page.rows.map((row) => (
          <SettingsRow key={row.key} row={row} />
        ))}
      </div>
    </>
  );
}
