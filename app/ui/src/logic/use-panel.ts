import type { I18n } from '../i18n/i18n-context';
import type { EntryView, PanelId, PanelView, PathView, Space } from '../ipc/bindings.generated';
import type { EntryModel, PanelModel, PathSegmentModel } from './models';
import type { NativeMenuApi } from './use-native-menu';

import { formatDateTime, useI18n } from '../i18n';
import { activatePanel, contextMenu, moveCursor, openAncestor, openEntry, openParent, select, showRows } from '../ipc';
import { useCore } from '../state/store';
import { sizeText } from './size-text';
import { useBreakdown } from './use-breakdown';
import { useSend } from './use-send';

const entryModel = (entry: EntryView, view: PanelView, i18n: Pick<I18n, 'locale' | 't'>): EntryModel => ({
  atCursor: view.cursor?.entry === entry.id,
  extension: entry.extension ?? '',
  hidden: entry.hidden,
  id: entry.id,
  kind: entry.kind,
  modified: entry.modified === null ? '' : formatDateTime(entry.modified, i18n.locale),
  name: entry.name,
  selected: entry.selected,
  size: sizeText(entry.size, i18n),
});

const freeSpaceOf = (space: null | Space, t: ReturnType<typeof useI18n>['t']): null | string =>
  space === null
    ? null
    : t('ui.panel.free-space', {
        free: { kind: 'size', value: space.free },
        total: { kind: 'size', value: space.total },
      });

type Crumb = { readonly depth: number; readonly name: string };

/** The path as the core starts it: the zone's name at depth 0 and every segment, or the home folder and below. */
const crumbsOf = (folder: PathView, zoneName: string): readonly Crumb[] => {
  const segments = folder.segments.map((name, index): Crumb => ({ depth: index + 1, name }));

  return folder.start.kind === 'home'
    ? segments.slice(folder.start.depth - 1)
    : [{ depth: 0, name: zoneName }, ...segments];
};

/** One panel as data and callbacks; `null` before the snapshot. `paused`: a sheet of the UI's own takes the keys. */
export const usePanel = (panel: PanelId, popup: NativeMenuApi['popup'], paused: boolean): null | PanelModel => {
  const snapshot = useCore((state) => state.snapshot);
  const { locale, t, tText } = useI18n();
  const send = useSend();
  const breakdown = useBreakdown(panel, paused);

  if (snapshot === null) {
    return null;
  }

  const view = snapshot[panel];
  const zoneName = snapshot.zones.find((zone) => zone.id === view.zone)?.name ?? '';
  const rows = new Map(
    view.rows.entries.map(
      (entry, offset) => [view.rows.first + offset, entryModel(entry, view, { locale, t })] as const,
    ),
  );

  return {
    activate: (): void => {
      send(() => activatePanel(panel));
    },
    active: snapshot.active === panel,
    breakdown,
    contextMenu: (entry, point): void => {
      send(async () => {
        popup(await contextMenu(panel, entry), point);
      });
    },
    cursorIndex: view.cursor?.index ?? null,
    empty: view.total === 0 || (view.total === 1 && rows.get(0)?.kind === 'parent'),
    failed: view.listing === 'failed',
    freeSpace: freeSpaceOf(view.space, t),
    id: panel,
    loading: view.listing === 'loading',
    moveCursorTo: (entry): void => {
      send(() => moveCursor(panel, { entry, kind: 'to' }));
    },
    open: (entry): void => {
      send(() => openEntry(panel, entry));
    },
    openParent: (): void => {
      send(() => openParent(panel));
    },
    path: crumbsOf(view.folder, zoneName).map(({ depth, name }): PathSegmentModel => ({
      name,
      open: (): void => {
        send(() => openAncestor(panel, depth));
      },
    })),
    rowAt: (index): EntryModel | null => rows.get(index) ?? null,
    showRows: (first, count): void => {
      // Asked by the list as it scrolls or resizes, not by the user: the notice stays.
      send(() => showRows(panel, first, count), 'keeps');
    },
    status: tText(view.status),
    toggleSelect: (entry): void => {
      send(() => select(panel, { entry, kind: 'toggle' }));
    },
    total: view.total,
  };
};
