import type { ReactElement } from 'react';

import { useI18n } from '../../i18n';

/** The headers of the list's columns: Name, Extension, Size and Date, on the rows' grid. */
export function ColumnHeaders(): ReactElement {
  const { t } = useI18n();

  return (
    <div className="mk-columns">
      <span className="mk-cell-name">{t('ui.kit.column.name')}</span>
      <span className="mk-cell-ext">{t('ui.kit.column.extension')}</span>
      <span className="mk-cell-size">{t('ui.kit.column.size')}</span>
      <span className="mk-cell-date">{t('ui.kit.column.date')}</span>
    </div>
  );
}
