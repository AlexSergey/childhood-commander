import { type KeyboardEvent, type ReactElement, useRef } from 'react';

import { Icon } from './icons';

export type SearchFieldProps = {
  readonly clearLabel: string;
  readonly label: string;
  readonly onChange: (value: string) => void;
  readonly onEnter: () => void;
  readonly value: string;
};

export function SearchField({ clearLabel, label, onChange, onEnter, value }: SearchFieldProps): ReactElement {
  const inputRef = useRef<HTMLInputElement>(null);

  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>): void => {
    // `Escape` is the settings screen's: it clears the query wherever the focus is.
    if (event.key === 'Enter') {
      event.preventDefault();
      onEnter();
    }
  };

  return (
    <div className="mk-search" data-filled={value !== '' ? '' : undefined}>
      <span className="mk-search-icon">
        <Icon name="search" />
      </span>
      <input
        aria-label={label}
        autoComplete="off"
        className="mk-search-input"
        onChange={(event) => {
          onChange(event.target.value);
        }}
        onKeyDown={onKeyDown}
        placeholder={label}
        ref={inputRef}
        spellCheck={false}
        type="search"
        value={value}
      />
      {value !== '' && (
        <button
          aria-label={clearLabel}
          className="mk-icon-button mk-search-clear"
          data-size="small"
          onClick={() => {
            onChange('');
            inputRef.current?.focus();
          }}
          type="button"
        >
          <Icon name="close" />
        </button>
      )}
    </div>
  );
}
