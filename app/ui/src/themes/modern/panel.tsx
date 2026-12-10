import { type ReactElement, useRef } from 'react';

import type { PanelProps } from '../../kit';
import type { PanelModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { ColumnHeaders } from './column-headers';
import { EntryRow } from './entry-row';
import { ROW_HEIGHT } from './list-metrics';
import { PathBar } from './path-bar';
import { StatusBar } from './status-bar';
import { useVirtualRows } from './use-virtual-rows';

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

/** A panel: zone tabs, path, column headers, the virtual list and status; the active panel carries `data-active`. */
export function Panel({ panel, zoneTabs }: PanelProps): ReactElement {
  const { t } = useI18n();
  const scrollerRef = useRef<HTMLDivElement>(null);
  const { count, first } = useVirtualRows(panel, scrollerRef);
  const message = panel.failed ? panel.status : panel.empty && !panel.loading ? t('ui.kit.empty') : null;

  return (
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events, jsx-a11y-x/no-noninteractive-element-interactions -- a click activates the panel; keys are the keymap's job
    <section
      aria-busy={panel.loading}
      aria-label={t(panel.id === 'left' ? 'ui.kit.panel-left' : 'ui.kit.panel-right')}
      className="mk-panel"
      data-active={panel.active ? '' : undefined}
      data-panel={panel.id}
      onClick={panel.activate}
      onContextMenu={(event) => {
        event.preventDefault();
        panel.contextMenu(null, { x: event.clientX, y: event.clientY });
      }}
    >
      {zoneTabs}
      <PathBar path={panel.path} />
      <ColumnHeaders />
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
      <StatusBar text={panel.status} />
    </section>
  );
}
