import { type ReactElement, useRef } from 'react';

import type { PanelProps } from '../../kit';
import type { PanelModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Breakdown } from './breakdown';
import { ColumnHeaders } from './column-headers';
import { EntryRow } from './entry-row';
import { ROW_HEIGHT } from './list-metrics';
import { PathBar } from './path-bar';
import { StatusBar } from './status-bar';
import { useVirtualRows } from './use-virtual-rows';

// A click in a panel, off its zone tabs, takes the keyboard's place from a focused zone tab of either panel: Space and
// Enter are the keymap's again, never the tab's.
const leaveZoneTabs = (clicked: EventTarget): void => {
  const focused = document.activeElement;
  const isOnTabs = clicked instanceof Element && clicked.closest('[role="tablist"]') !== null;
  if (!isOnTabs && focused instanceof HTMLElement && focused.closest('[role="tablist"]') !== null) {
    focused.blur();
  }
};

/** The rows from `first`: a row the core has sent, else a placeholder until it arrives. */
const rowsOf = (panel: PanelModel, first: number, count: number): readonly ReactElement[] =>
  Array.from({ length: count }, (_, offset) => {
    const index = first + offset;
    const entry = panel.rowAt(index);

    return entry === null ? (
      <li aria-hidden className="mk-entry" data-placeholder="" key={`placeholder-${index}`} />
    ) : (
      <EntryRow
        entry={entry}
        key={entry.id}
        onMenu={(point) => {
          panel.contextMenu(entry.id, point);
        }}
        onOpen={() => {
          panel.open(entry.id);
        }}
        onPoint={() => {
          panel.moveCursorTo(entry.id);
        }}
        panelActive={panel.active}
        position={index + 1}
        setSize={panel.total}
      />
    );
  });

/**
 * A panel: zone tabs, path, then the rows or the breakdown open over them, and status; the active panel carries
 * `data-active`.
 */
export function Panel({ panel, zoneTabs }: PanelProps): ReactElement {
  const { t } = useI18n();

  return (
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events, jsx-a11y-x/no-noninteractive-element-interactions -- a click activates the panel; keys are the keymap's job
    <section
      aria-busy={panel.loading}
      aria-label={t(panel.id === 'left' ? 'ui.kit.panel-left' : 'ui.kit.panel-right')}
      className="mk-panel"
      data-active={panel.active ? '' : undefined}
      data-panel={panel.id}
      data-stale={panel.stale ? '' : undefined}
      onClick={(event) => {
        leaveZoneTabs(event.target);
        panel.activate();
      }}
      onContextMenu={(event) => {
        event.preventDefault();
        panel.contextMenu(null, { x: event.clientX, y: event.clientY });
      }}
    >
      {zoneTabs}
      <PathBar path={panel.path} stale={panel.stale} />
      {panel.breakdown === null ? <Rows panel={panel} /> : <Breakdown model={panel.breakdown} />}
      <StatusBar stale={panel.stale} text={panel.status} />
    </section>
  );
}

/** The column headers, the loading bar and the virtual list; mounted afresh when the breakdown gives them back. */
function Rows({ panel }: { readonly panel: PanelModel }): ReactElement {
  const { t } = useI18n();
  const scrollerRef = useRef<HTMLDivElement>(null);
  const { count, first } = useVirtualRows(panel, scrollerRef);
  const message = panel.failed ? panel.status : panel.empty && !panel.loading ? t('ui.kit.empty') : null;

  return (
    <>
      <ColumnHeaders columns={panel.columns} />
      <div aria-hidden className="mk-loading">
        {panel.loading ? <span className="mk-loading-bar" /> : null}
      </div>
      <div className="mk-list" ref={scrollerRef}>
        <div className="mk-list-sizer" style={{ height: panel.total * ROW_HEIGHT }} />
        <ul
          aria-label={t('ui.kit.entries')}
          className="mk-entries"
          role="listbox"
          style={{ transform: `translateY(${first * ROW_HEIGHT}px)` }}
        >
          {panel.failed ? null : rowsOf(panel, first, count)}
        </ul>
        {message === null ? null : <p className="mk-list-message">{message}</p>}
      </div>
    </>
  );
}
