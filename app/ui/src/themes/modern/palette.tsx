import { Fragment, type ReactElement, useEffect, useId, useRef } from 'react';

import type { PaletteProps } from '../../kit';
import type { PaletteLineModel } from '../../logic/models';

import { Icon } from './icons';

/** The command palette: a labelled dialog at the top of the window holding a combobox over a list of commands. */
export function Palette({ model }: PaletteProps): ReactElement {
  const listId = useId();
  const dialogRef = useRef<HTMLDialogElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const { close, empty, lines, onKeyDown, placeholder, query, setQuery } = model;
  const active = lines.findIndex((line) => line.highlighted);

  useEffect(() => {
    const dialog = dialogRef.current;

    if (dialog !== null && !dialog.open && typeof dialog.showModal === 'function') {
      dialog.showModal();
    }
    inputRef.current?.focus();
  }, []);

  return (
    <dialog
      aria-label={placeholder}
      className="mk-dialog mk-palette"
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      onKeyDown={(event) => {
        // The field is the dialog's only control: Tab stays on it.
        if (event.key === 'Tab') {
          event.preventDefault();

          return;
        }
        onKeyDown(event.nativeEvent);
      }}
      ref={dialogRef}
    >
      <input
        aria-activedescendant={active < 0 ? undefined : optionId(listId, active)}
        aria-autocomplete="list"
        aria-controls={lines.length === 0 ? undefined : listId}
        aria-expanded={lines.length > 0}
        autoComplete="off"
        className="mk-palette-input"
        onChange={(event) => {
          setQuery(event.target.value);
        }}
        placeholder={placeholder}
        ref={inputRef}
        role="combobox"
        spellCheck={false}
        type="text"
        value={query}
      />
      {lines.length > 0 && (
        <ul aria-label={placeholder} className="mk-palette-list" id={listId} role="listbox">
          {lines.map((line, index) => (
            <Line id={optionId(listId, index)} key={line.key} line={line} />
          ))}
        </ul>
      )}
      {empty !== null && (
        <p className="mk-palette-none" role="status">
          {empty}
        </p>
      )}
    </dialog>
  );
}

const optionId = (listId: string, index: number): string => `${listId}-${index}`;

function Line({ id, line }: { readonly id: string; readonly line: PaletteLineModel }): ReactElement {
  const ref = useRef<HTMLLIElement>(null);
  const { chord, enabled, highlighted, place, title } = line;

  useEffect(() => {
    if (highlighted && typeof ref.current?.scrollIntoView === 'function') {
      ref.current.scrollIntoView({ block: 'nearest' });
    }
  }, [highlighted]);

  return (
    // The field keeps the focus (aria-activedescendant): a press on the line must not take it.
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- a combobox option: the field has the keys
    <li
      aria-disabled={!enabled}
      aria-selected={highlighted}
      className="mk-palette-line"
      id={id}
      onClick={() => {
        line.choose();
      }}
      onMouseDown={(event) => {
        event.preventDefault();
      }}
      ref={ref}
      role="option"
    >
      <span className="mk-palette-title">
        {title.map((part, index) =>
          part.mark ? (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- a title's parts have only their place
            <mark key={index}>{part.text}</mark>
          ) : (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- a title's parts have only their place
            <Fragment key={index}>{part.text}</Fragment>
          ),
        )}
      </span>
      {place.length > 0 && (
        <span className="mk-palette-place">
          {place.map((name, index) => (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- two menus may share a title
            <Fragment key={`${index}-${name}`}>
              {index > 0 && <Icon name="chevron-right" />}
              <span>{name}</span>
            </Fragment>
          ))}
        </span>
      )}
      {chord !== null && <kbd className="mk-palette-chord">{chord}</kbd>}
    </li>
  );
}
