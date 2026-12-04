import type { ReactElement } from 'react';

import type { EntryRowProps } from '../../kit';

/** One entry of a panel: the cursor row is `aria-selected`, a selected row carries `data-selected`. */
export function EntryRow({ entry, onOpen, onPoint, panelActive }: EntryRowProps): ReactElement {
  return (
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the keys are the keymap's job
    <li
      aria-checked={entry.selected}
      aria-selected={entry.atCursor}
      className="mk-entry"
      data-kind={entry.kind}
      data-panel-active={panelActive ? '' : undefined}
      data-selected={entry.selected ? '' : undefined}
      onClick={onPoint}
      onDoubleClick={onOpen}
      role="option"
    >
      <span className="mk-entry-name">{entry.name}</span>
      <span className="mk-entry-size">{entry.size}</span>
    </li>
  );
}
