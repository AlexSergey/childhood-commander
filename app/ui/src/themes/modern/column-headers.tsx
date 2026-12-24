import type { ReactElement } from 'react';

import type { SortKey } from '../../ipc/bindings.generated';
import type { ColumnModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { keepFocus, pressOnce } from './column-button';
import { Icon } from './icons';

const cells: Record<SortKey, string> = {
  extension: 'mk-cell-ext',
  modified: 'mk-cell-date',
  name: 'mk-cell-name',
  size: 'mk-cell-size',
};

/** The headers of the list's columns on the rows' grid; each sorts its panel, the sorted one shows its direction. */
export function ColumnHeaders({ columns }: { readonly columns: readonly ColumnModel[] }): ReactElement {
  const { t } = useI18n();

  return (
    <div aria-label={t('ui.kit.columns')} role="table">
      <div className="mk-columns" role="row">
        {columns.map((column) => (
          <span aria-sort={column.sorted ?? undefined} className={cells[column.id]} key={column.id} role="columnheader">
            <button
              className="mk-column"
              onClick={column.sort}
              onKeyDown={pressOnce}
              onMouseDown={keepFocus}
              type="button"
            >
              {column.label}
              {column.sorted === null ? null : (
                <Icon name={column.sorted === 'ascending' ? 'chevron-up' : 'chevron-down'} />
              )}
            </button>
          </span>
        ))}
      </div>
    </div>
  );
}
