import type { EntryView, PanelId, PanelView, Space } from '../ipc/bindings.generated';
import type { EntryModel, PanelModel } from './models';

import { formatSize, useI18n } from '../i18n';
import { activatePanel, moveCursor, openEntry, toggleSelect } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';

const entryModel = (entry: EntryView, view: PanelView, locale: string): EntryModel => ({
  atCursor: view.cursor === entry.id,
  id: entry.id,
  kind: entry.kind,
  name: entry.name,
  selected: view.selected.includes(entry.id),
  size: entry.size === null ? '' : formatSize(entry.size, locale),
});

const freeSpaceOf = (space: null | Space, t: ReturnType<typeof useI18n>['t']): null | string =>
  space === null
    ? null
    : t('ui.panel.free-space', {
        free: { kind: 'size', value: space.free },
        total: { kind: 'size', value: space.total },
      });

/** One panel as data and callbacks; `null` before the snapshot. */
export const usePanel = (panel: PanelId): null | PanelModel => {
  const snapshot = useCore((state) => state.snapshot);
  const { locale, t, tText } = useI18n();
  const send = useSend();

  if (snapshot === null) {
    return null;
  }

  const view = snapshot[panel];

  return {
    activate: (): void => {
      send(() => activatePanel(panel));
    },
    active: snapshot.active === panel,
    entries: view.entries.map((entry) => entryModel(entry, view, locale)),
    freeSpace: freeSpaceOf(view.space, t),
    id: panel,
    loading: view.listing === 'loading',
    moveCursorTo: (entry): void => {
      send(() => moveCursor(panel, { entry, kind: 'to' }));
    },
    open: (entry): void => {
      send(() => openEntry(panel, entry));
    },
    path: view.folder.segments,
    status: tText(view.status),
    toggleSelect: (entry): void => {
      send(() => toggleSelect(panel, entry));
    },
  };
};
