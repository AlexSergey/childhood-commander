import type { ReactElement } from 'react';

import type { EntryRowProps } from '../../kit';

import { Icon, iconForEntry } from './icons';
import { splitName } from './split-name';

/** One entry of a panel: the cursor row is `aria-selected`, a selected row carries `data-selected`. */
export function EntryRow({
  entry,
  onMenu,
  onOpen,
  onPoint,
  panelActive,
  position,
  setSize,
}: EntryRowProps): ReactElement {
  const { stem, tail } = splitName(entry.name, entry.extension);

  return (
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the keys are the keymap's job
    <li
      aria-checked={entry.selected}
      aria-posinset={position}
      aria-selected={entry.atCursor}
      aria-setsize={setSize}
      className="mk-entry"
      data-hidden={entry.hidden ? '' : undefined}
      data-kind={entry.kind}
      data-panel-active={panelActive ? '' : undefined}
      data-selected={entry.selected ? '' : undefined}
      onClick={onPoint}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
        onMenu({ x: event.clientX, y: event.clientY });
      }}
      onDoubleClick={onOpen}
      role="option"
    >
      <span className="mk-cell-name">
        <Icon name={iconForEntry(entry.kind)} />
        <bdi className="mk-entry-name">
          <span className="mk-entry-stem">{stem}</span>
          {tail === '' ? null : <span className="mk-entry-tail">{tail}</span>}
        </bdi>
      </span>
      <span className="mk-cell-ext">{entry.extension}</span>
      <span className="mk-cell-size">{entry.size}</span>
      <span className="mk-cell-date">{entry.modified}</span>
    </li>
  );
}
