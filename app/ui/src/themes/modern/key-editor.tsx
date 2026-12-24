import { type ReactElement, useRef } from 'react';

import type { UiKey } from '../../i18n/keys';
import type { KeyContext } from '../../ipc/bindings.generated';
import type { KeyEditorProps } from '../../kit';
import type { ChordModel, KeyRowModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Icon } from './icons';
import { Notice } from './notice';
import { SearchField } from './search-field';
import { MarkedText } from './settings-row';

const CONTEXTS: readonly KeyContext[] = ['panels', 'viewer'];

const HEADINGS: Readonly<Record<KeyContext, UiKey>> = {
  panels: 'ui.keys.context.panels',
  viewer: 'ui.keys.context.viewer',
};

/** The keys' section after its settings: every command with its chords, a search, adding, removing and a reset. */
export function KeyEditor({ model }: KeyEditorProps): ReactElement {
  const { t } = useI18n();
  const rootRef = useRef<HTMLDivElement>(null);

  return (
    <div className="mk-key-editor" ref={rootRef}>
      {model.notice !== null && <Notice text={null} title={model.notice} tone="warning" />}
      <SearchField
        clearLabel={t('ui.settings.search.clear')}
        label={t('ui.keys.search')}
        onChange={model.search}
        onEnter={() => {
          rootRef.current?.querySelector<HTMLElement>('[data-record]')?.focus();
        }}
        value={model.query}
      />
      {CONTEXTS.map((context) => {
        const rows = model.rows.filter((row) => row.context === context);

        return (
          rows.length > 0 && (
            <div className="mk-key-group" key={context}>
              <h2 className="mk-key-context">{t(HEADINGS[context])}</h2>
              <ul className="mk-key-list">
                {rows.map((row) => (
                  <KeyRow key={row.id} onStop={model.stopRecording} row={row} />
                ))}
              </ul>
            </div>
          )
        );
      })}
      {model.dropped.length > 0 && (
        <ul className="mk-key-dropped">
          {model.dropped.map((sentence) => (
            <li key={sentence}>{sentence}</li>
          ))}
        </ul>
      )}
      <button className="mk-button mk-key-reset" data-variant="secondary" onClick={model.reset} type="button">
        {t('ui.keys.reset')}
      </button>
    </div>
  );
}

function ChordCap({ chord, onRemove }: { readonly chord: ChordModel; readonly onRemove: () => void }): ReactElement {
  return (
    <span className="mk-key-chord">
      <kbd className="mk-key-cap">{chord.label}</kbd>
      <button
        aria-label={chord.removeLabel}
        className="mk-icon-button mk-key-remove"
        data-size="small"
        onClick={onRemove}
        type="button"
      >
        <Icon name="close" />
      </button>
    </span>
  );
}

function KeyRow({ onStop, row }: { readonly onStop: () => void; readonly row: KeyRowModel }): ReactElement {
  const { t } = useI18n();
  const recordRef = useRef<HTMLButtonElement>(null);
  const warned = row.chords.filter((chord) => chord.warning !== null);

  return (
    <li className="mk-key-row" data-recording={row.recording ? '' : undefined}>
      <div className="mk-key-row-text">
        <p className="mk-key-row-title">
          <span>
            <MarkedText parts={row.title} />
          </span>
          {row.changed && <span className="mk-key-changed">{t('ui.keys.changed')}</span>}
        </p>
        <p className="mk-key-row-description">
          <MarkedText parts={row.description} />
        </p>
      </div>
      <div className="mk-key-row-keys">
        {row.chords.length === 0 && <span className="mk-key-none">{t('ui.keys.none')}</span>}
        {row.chords.map((chord) => (
          <ChordCap
            chord={chord}
            key={chord.label}
            onRemove={() => {
              // The pressed button goes with the chord: the focus stays in the row, on its record button.
              recordRef.current?.focus();
              chord.remove();
            }}
          />
        ))}
        <button
          className="mk-button"
          data-record=""
          data-size="small"
          data-variant="secondary"
          onBlur={row.recording ? onStop : undefined}
          onClick={() => {
            // A click in WebKit gives a button no focus: take it, so leaving the button blurs it and stops.
            recordRef.current?.focus();
            row.record();
          }}
          ref={recordRef}
          type="button"
        >
          {row.recording ? t('ui.keys.recording') : t('ui.keys.record')}
        </button>
      </div>
      {warned.map((chord) => (
        <p className="mk-key-warning" key={chord.label}>
          <Icon name="alert" />
          <span>{chord.warning}</span>
        </p>
      ))}
      {row.problem !== null && (
        <p className="mk-key-problem" role="alert">
          <Icon name="alert" />
          <span>{row.problem}</span>
        </p>
      )}
    </li>
  );
}
