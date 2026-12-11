import { type ReactElement, useEffect, useId, useRef } from 'react';

import type { BreakdownProps } from '../../kit';
import type { BreakdownLineModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Icon } from './icons';

const optionId = (listId: string, index: number): string => `${listId}-${index}`;

/** The breakdown of a folder: its title and total, Back and Close, and the lines with their share bars. */
export function Breakdown({ model }: BreakdownProps): ReactElement {
  const { t } = useI18n();
  const listId = useId();
  const listRef = useRef<HTMLUListElement>(null);
  const { back, close, focusKey, lines, note, others, title, total } = model;
  const active = lines.findIndex((line) => line.highlighted);

  // Each view the core sends gives the list the focus back (a dialog or the settings keep theirs: the list is inert).
  useEffect(() => {
    listRef.current?.focus();
  }, [focusKey]);

  return (
    // A click anywhere in it gives the list the focus back (no key: the model takes the keys wherever the focus is).
    /* eslint-disable-next-line jsx-a11y-x/click-events-have-key-events,
       jsx-a11y-x/no-noninteractive-element-interactions -- the click only moves the focus */
    <section
      aria-label={t('ui.kit.breakdown')}
      className="mk-breakdown"
      onClick={() => {
        listRef.current?.focus();
      }}
    >
      <header className="mk-breakdown-header">
        <h2 className="mk-breakdown-title">{title}</h2>
        <p className="mk-breakdown-total">{total}</p>
        {back === null ? null : (
          <button className="mk-button" data-size="small" data-variant="secondary" onClick={back} type="button">
            {t('ui.breakdown.back')}
          </button>
        )}
        <button className="mk-button" data-size="small" data-variant="secondary" onClick={close} type="button">
          {t('ui.breakdown.close')}
        </button>
      </header>
      {note === null ? null : <p className="mk-breakdown-note">{note}</p>}
      <ul
        aria-activedescendant={active < 0 ? undefined : optionId(listId, active)}
        aria-label={title}
        className="mk-breakdown-list"
        ref={listRef}
        role="listbox"
        tabIndex={0}
      >
        {lines.map((line, index) => (
          <Line id={optionId(listId, index)} key={line.line} line={line} />
        ))}
      </ul>
      {others === null ? null : (
        <p className="mk-breakdown-others">
          <span className="mk-breakdown-name">{others.name}</span>
          <span className="mk-breakdown-size">{others.size}</span>
          <span className="mk-breakdown-share">{others.share}</span>
        </p>
      )}
    </section>
  );
}

function Line({ id, line }: { readonly id: string; readonly line: BreakdownLineModel }): ReactElement {
  const ref = useRef<HTMLLIElement>(null);
  const { folder, highlighted, name, open, press, share, shareValue, size } = line;

  useEffect(() => {
    if (highlighted && typeof ref.current?.scrollIntoView === 'function') {
      ref.current.scrollIntoView({ block: 'nearest' });
    }
  }, [highlighted]);

  return (
    // The list keeps the focus (aria-activedescendant): a press on a line must not take it. A click highlights the
    // line, a double click goes into its folder, as a panel row opens.
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the model has the keys
    <li
      aria-selected={highlighted}
      className="mk-breakdown-line"
      data-kind={folder ? 'folder' : 'file'}
      id={id}
      onClick={press}
      onDoubleClick={open ?? undefined}
      onMouseDown={(event) => {
        event.preventDefault();
      }}
      ref={ref}
      role="option"
    >
      <span className="mk-breakdown-bar" style={{ width: `${shareValue / 10}%` }} />
      <span className="mk-breakdown-name">
        {folder ? <Icon name="folder" /> : null}
        <span>{name}</span>
      </span>
      <span className="mk-breakdown-size">{size}</span>
      <span className="mk-breakdown-share">{share}</span>
    </li>
  );
}
