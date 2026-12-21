import { type ReactElement, useId } from 'react';

import type { FilterBarProps } from '../../kit';

import { Icon } from './icons';

/** The filter bar over a panel's rows: the quick filter's field, the mask's chip with its ×, the count and the ×. */
export function FilterBar({ model }: FilterBarProps): ReactElement {
  const clearId = useId();
  const maskId = useId();

  return (
    <div className="mk-filter-bar">
      <div className="mk-search mk-filter-search" data-filled={model.text === '' ? undefined : ''}>
        <span className="mk-search-icon">
          <Icon name="search" />
        </span>
        <input
          aria-label={model.fieldLabel}
          autoComplete="off"
          className="mk-search-input"
          data-filter-field=""
          onChange={(event) => {
            model.setText(event.target.value);
          }}
          onKeyDown={(event) => {
            model.onKeyDown(event.nativeEvent);
          }}
          placeholder={model.fieldLabel}
          spellCheck={false}
          type="search"
          value={model.text}
        />
      </div>
      {model.mask === null ? null : (
        <span className="mk-filter-chip">
          <span id={maskId} title={model.mask}>
            {model.mask}
          </span>
          <button
            aria-labelledby={`${clearId} ${maskId}`}
            className="mk-icon-button"
            data-size="small"
            onClick={model.clearMask}
            type="button"
          >
            <span hidden id={clearId}>
              {model.clearLabel}
            </span>
            <Icon name="close" />
          </button>
        </span>
      )}
      {model.leftOut === null ? null : <span className="mk-filter-count">{model.leftOut}</span>}
      <button
        aria-label={model.clearLabel}
        className="mk-icon-button"
        data-size="small"
        onClick={model.clear}
        type="button"
      >
        <Icon name="close" />
      </button>
    </div>
  );
}
