import { type ReactElement, type RefObject, useEffect, useId, useRef } from 'react';

import type { PickerProps } from '../../kit';
import type { PickerEditsModel, PickerRowModel } from '../../logic/models';

const optionId = (listId: string, index: number): string => `${listId}-${index}`;

/**
 * The picker: the typed text in a line above its rows, each with its letter, label, detail and state. While its list is
 * edited a row is dragged onto another, a right-click asks its menu, and the edit keys are hinted under the rows.
 */
export function Picker({ model }: PickerProps): ReactElement {
  const listId = useId();
  const titleId = useId();
  const listRef = useRef<HTMLUListElement>(null);
  const draggedRef = useRef<null | number>(null);
  const { edits, empty, placeholder, rows, title, typed } = model;
  const active = rows.findIndex((row) => row.highlighted);

  // The list takes the focus as it is drawn: the keys are the model's, but a focused button would keep Enter.
  useEffect(() => {
    listRef.current?.focus();
  }, []);

  return (
    <section className="mk-picker">
      <h2 className="mk-picker-title" id={titleId}>
        {title}
      </h2>
      <p className="mk-picker-typed" data-empty={typed === '' ? '' : undefined}>
        {typed === '' ? placeholder : typed}
      </p>
      <ul
        aria-activedescendant={active < 0 ? undefined : optionId(listId, active)}
        aria-labelledby={titleId}
        className="mk-picker-list"
        data-lettered={rows.some((row) => row.letter !== null) ? '' : undefined}
        ref={listRef}
        role="listbox"
        tabIndex={0}
      >
        {rows.map((row, index) => (
          <Row
            dragged={draggedRef}
            edits={edits}
            id={optionId(listId, index)}
            key={row.id}
            onPick={model.pick}
            row={row}
          />
        ))}
      </ul>
      {empty === null ? null : <p className="mk-picker-empty">{empty}</p>}
      {edits === null ? null : <p className="mk-picker-hint">{edits.hint}</p>}
    </section>
  );
}

function Row({
  dragged,
  edits,
  id,
  onPick,
  row,
}: {
  readonly dragged: RefObject<null | number>;
  readonly edits: null | PickerEditsModel;
  readonly id: string;
  readonly onPick: (id: number) => void;
  readonly row: PickerRowModel;
}): ReactElement {
  const ref = useRef<HTMLLIElement>(null);
  const { current, detail, highlighted, label, letter, state, stateText } = row;

  useEffect(() => {
    if (highlighted && typeof ref.current?.scrollIntoView === 'function') {
      ref.current.scrollIntoView({ block: 'nearest' });
    }
  }, [highlighted]);

  return (
    // The list keeps the focus (aria-activedescendant): a press on a row must not take it.
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the model has the keys
    <li
      aria-disabled={state === 'here' ? undefined : true}
      aria-selected={highlighted}
      className="mk-picker-row"
      data-current={current ? '' : undefined}
      data-state={state}
      draggable={edits === null ? undefined : true}
      id={id}
      onClick={() => {
        onPick(row.id);
      }}
      onContextMenu={(event) => {
        if (edits !== null) {
          event.preventDefault();
          event.stopPropagation();
          edits.menu(row.id, { x: event.clientX, y: event.clientY });
        }
      }}
      onDragEnd={() => {
        dragged.current = null;
      }}
      onDragOver={(event) => {
        if (dragged.current !== null) {
          event.preventDefault();
        }
      }}
      onDragStart={(event) => {
        dragged.current = row.id;
        event.dataTransfer.effectAllowed = 'move';
      }}
      onDrop={(event) => {
        const moved = dragged.current;
        dragged.current = null;
        if (moved !== null && edits !== null) {
          event.preventDefault();
          edits.drop(moved, row.id);
        }
      }}
      onMouseDown={(event) => {
        // A press that is not swallowed goes to the list, the focusable box around the row, so the focus stays; a
        // row that is dragged must not swallow it, or WebKit never begins the drag.
        if (edits === null) {
          event.preventDefault();
        }
      }}
      ref={ref}
      role="option"
    >
      <span className="mk-picker-letter">{letter === null ? null : <kbd className="mk-key-cap">{letter}</kbd>}</span>
      <span className="mk-picker-label">{label}</span>
      <span className="mk-picker-detail">{detail}</span>
      <span className="mk-picker-state">{stateText}</span>
    </li>
  );
}
