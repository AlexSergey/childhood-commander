import { type MouseEvent, type ReactElement, useEffect, useRef } from 'react';

import type { FindBarProps } from '../../kit';

import { useI18n } from '../../i18n';
import { Icon } from './icons';

/** The most characters the field takes; the core has no limit of its own for a text. */
const MOST = 1_024;

/** A press on a button leaves the focus in the field, where Enter goes on. */
const keepFocus = (event: MouseEvent): void => {
  event.preventDefault();
};

/**
 * The bar over a text: its field and what came of it, and for a search how the text is meant and the ways on. Why a text
 * is no place is said on a line of its own, under the field.
 */
export function FindBar({ model }: FindBarProps): ReactElement {
  const { t } = useI18n();
  const fieldRef = useRef<HTMLInputElement>(null);
  const { close, label, onFocus, onKeyDown, search, setText, state, text } = model;

  useEffect(
    () =>
      onFocus(() => {
        fieldRef.current?.focus();
        fieldRef.current?.select();
      }),
    [onFocus],
  );

  return (
    <div aria-label={label} className="mk-find-bar" data-kind={search === null ? 'go-to' : 'find'} role="search">
      <div className="mk-search mk-find-field">
        <span className="mk-search-icon">
          <Icon name="search" />
        </span>
        <input
          aria-label={label}
          autoComplete="off"
          className="mk-search-input"
          data-find-field=""
          maxLength={MOST}
          onChange={(event) => {
            setText(event.target.value);
          }}
          onKeyDown={(event) => {
            onKeyDown(event.nativeEvent);
          }}
          placeholder={label}
          ref={fieldRef}
          spellCheck={false}
          type="search"
          value={text}
        />
      </div>
      {search?.switches.map(({ id, label: name, on, toggle }) => (
        <button
          aria-pressed={on}
          className="mk-button mk-find-switch"
          data-size="small"
          data-variant="secondary"
          key={id}
          onClick={toggle}
          onMouseDown={keepFocus}
          type="button"
        >
          {name}
        </button>
      ))}
      <p
        aria-live={state?.isPassing === true ? 'off' : 'polite'}
        className="mk-find-state"
        role="status"
        title={state?.text}
      >
        {state?.text}
      </p>
      {search === null ? null : (
        <>
          <button
            aria-label={t('ui.viewer.find.previous')}
            className="mk-icon-button"
            data-size="small"
            onClick={search.previous}
            onMouseDown={keepFocus}
            type="button"
          >
            <Icon name="chevron-up" />
          </button>
          <button
            aria-label={t('ui.viewer.find.next')}
            className="mk-icon-button"
            data-size="small"
            onClick={search.next}
            onMouseDown={keepFocus}
            type="button"
          >
            <Icon name="chevron-down" />
          </button>
        </>
      )}
      <button
        aria-label={t('ui.viewer.find.close')}
        className="mk-icon-button"
        data-size="small"
        onClick={close}
        onMouseDown={keepFocus}
        type="button"
      >
        <Icon name="close" />
      </button>
    </div>
  );
}
