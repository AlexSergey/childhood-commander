import type { ReactElement } from 'react';

import type { PanelProps } from '../../kit';

import { useI18n } from '../../i18n';
import { EntryRow } from './entry-row';
import { StatusBar } from './status-bar';

/** A plain list panel: zone tabs, path, entries and status; the active panel carries `data-active`. */
export function Panel({ panel, zoneTabs }: PanelProps): ReactElement {
  const { t } = useI18n();

  return (
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events, jsx-a11y-x/no-noninteractive-element-interactions -- a click activates the panel; keys are the keymap's job
    <section
      aria-busy={panel.loading}
      aria-label={t(panel.id === 'left' ? 'ui.kit.panel-left' : 'ui.kit.panel-right')}
      className="mk-panel"
      data-active={panel.active ? '' : undefined}
      onClick={panel.activate}
    >
      {zoneTabs}
      <ol aria-label={t('ui.kit.path')} className="mk-path">
        {panel.path.map((segment, index) => (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- a path may repeat a name
          <li key={`${index}-${segment}`}>{segment}</li>
        ))}
      </ol>
      <ul aria-label={t('ui.kit.entries')} className="mk-entries" role="listbox">
        {panel.entries.map((entry) => (
          <EntryRow
            entry={entry}
            key={entry.id}
            onOpen={() => {
              panel.open(entry.id);
            }}
            onPoint={() => {
              panel.moveCursorTo(entry.id);
            }}
            panelActive={panel.active}
          />
        ))}
      </ul>
      <StatusBar text={panel.status} />
    </section>
  );
}
