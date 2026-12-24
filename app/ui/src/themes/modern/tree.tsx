import { type MouseEvent, type ReactElement, useId, useRef } from 'react';

import type { TreeProps } from '../../kit';
import type { TreeRowModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Icon } from './icons';
import { OVERSCAN, ROW_HEIGHT } from './list-metrics';
import { heightOf } from './tall-sheet';
import { useRowsView } from './use-rows-view';

/** How far each node that a row is inside of moves it in, in px, and how many do: a deeper row stays readable. */
const INDENT = 16;
const INDENTED = 40;

/** What a row is called, on one line; the root that has no name, as the tree `label`. */
const nameOf = ({ depth, joint, kind, name, value }: TreeRowModel, label: string): string => {
  // A comment of XML may be at the top too, beside the root: it is called by itself.
  const called = name ?? (depth === 0 && kind !== 'comment' ? label : '');

  return [called, value].filter((each) => each !== '').join(joint);
};

/**
 * The rows of a tree, of which only those in view are drawn. A press on a row chooses it, one on the sign before it
 * opens it or folds it.
 */
export function Tree({ model }: TreeProps): ReactElement {
  const id = useId();
  const scrollerRef = useRef<HTMLDivElement>(null);
  const { all, cursor, label, point, rowAt, said, total } = model;
  const rows = useRowsView(model, 0, scrollerRef);

  const first = Math.max(rows.first - OVERSCAN, 0);
  const end = rows.count === 0 ? 0 : Math.min(rows.first + rows.count + OVERSCAN, total);
  const drawn = Array.from({ length: Math.max(end - first, 0) }, (_, index) => first + index);

  const onMouseDown = (event: MouseEvent): void => {
    const { target } = event;
    const row = target instanceof Element ? target.closest<HTMLElement>('[data-at]') : null;

    if (event.button !== 0 || !(target instanceof Element) || row === null) {
      return;
    }
    const at = Number(row.dataset.at);
    const toggle = target.closest('.mk-tree-sign') === null ? null : (rowAt(at)?.toggle ?? null);

    if (toggle === null) {
      point(at);
    } else {
      toggle();
    }
  };

  return (
    <div className="mk-text">
      <div className="mk-text-area">
        <div
          aria-activedescendant={cursor >= first && cursor < end ? `${id}-cursor` : undefined}
          aria-label={label}
          aria-multiselectable="true"
          className="mk-tree"
          onMouseDown={onMouseDown}
          ref={scrollerRef}
          role="tree"
          tabIndex={0}
        >
          <div className="mk-tree-sheet" role="presentation" style={{ height: heightOf(total) }}>
            {drawn.map((at) => {
              const row = rowAt(at);

              return (
                <div
                  aria-expanded={typeof row?.toggle === 'function' ? row.open : undefined}
                  aria-label={row === null ? undefined : nameOf(row, label)}
                  aria-level={row === null ? undefined : row.depth + 1}
                  aria-posinset={row?.at}
                  aria-selected={all || cursor === at}
                  aria-setsize={row?.of}
                  className="mk-tree-row"
                  data-at={at}
                  data-cursor={cursor === at || undefined}
                  data-marked={row?.marked === true || undefined}
                  id={cursor === at ? `${id}-cursor` : undefined}
                  key={at}
                  role="treeitem"
                  style={{
                    paddingInlineStart: Math.min(row?.depth ?? 0, INDENTED) * INDENT,
                    top: at * ROW_HEIGHT + rows.shift,
                  }}
                >
                  {row === null ? null : <Value row={row} />}
                </div>
              );
            })}
          </div>
        </div>
      </div>
      <div className="mk-text-foot mk-hex-foot">
        <span aria-live="polite" className="mk-text-said">
          {said}
        </span>
      </div>
    </div>
  );
}

/** What a row says: its name and its value, after the sign of a branch. */
function Value({ row }: { readonly row: TreeRowModel }): ReactElement {
  const { t } = useI18n();
  const { joint, kind, name, open, toggle, value } = row;

  return (
    <>
      {toggle === null ? (
        <span className="mk-tree-leaf" />
      ) : (
        // The row says whether it is open, and the keys turn it: the sign is the mouse's.
        <span aria-hidden="true" className="mk-tree-sign" title={t(open ? 'ui.viewer.collapse' : 'ui.viewer.expand')}>
          <Icon name={open ? 'chevron-down' : 'chevron-right'} />
        </span>
      )}
      {name === null ? null : (
        <span className="mk-tree-name" data-kind={kind}>
          {name}
        </span>
      )}
      {name === null || value === '' ? null : <span className="mk-tree-joint">{joint}</span>}
      <span className="mk-tree-value" data-kind={kind}>
        {value}
      </span>
    </>
  );
}
