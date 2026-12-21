import { useEffect, useRef } from 'react';

import type { I18n } from '../i18n/i18n-context';
import type { UiKey } from '../i18n/keys';
import type { EntryView, PanelId, PanelView, PathView, SortKey, Space } from '../ipc/bindings.generated';
import type { ColumnModel, EntryModel, PanelModel, PathSegmentModel } from './models';
import type { NativeMenuApi } from './use-native-menu';

import { formatDateTime, useI18n } from '../i18n';
import {
  activatePanel,
  contextMenu,
  moveCursor,
  openAncestor,
  openEntry,
  openParent,
  select,
  showRows,
  sortBy,
} from '../ipc';
import { useCore } from '../state/store';
import { sizeText } from './size-text';
import { useBreakdown } from './use-breakdown';
import { usePicker } from './use-picker';
import { useSend } from './use-send';

// The columns in the order shown, each with its header's word.
const COLUMNS: readonly { readonly id: SortKey; readonly label: UiKey }[] = [
  { id: 'name', label: 'ui.kit.column.name' },
  { id: 'extension', label: 'ui.kit.column.extension' },
  { id: 'size', label: 'ui.kit.column.size' },
  { id: 'modified', label: 'ui.kit.column.date' },
];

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
  const picker = usePicker(panel, popup, paused);
  // The entries under the last two clicks, the older first: those of a double click when one ends; `null`: none seen.
  const clickedRef = useRef<readonly [null | number, null | number]>([null, null]);

  // The click that brings the window back never reaches the page: an older one must not pass for it.
  useEffect(() => {
    const forget = (): void => {
      clickedRef.current = [null, null];
    };

    window.addEventListener('blur', forget);

    return (): void => {
      window.removeEventListener('blur', forget);
    };
  }, []);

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
    columns: COLUMNS.map(({ id, label }): ColumnModel => ({
      id,
      label: t(label),
      sort: (): void => {
        send(() => sortBy(panel, id));
      },
      sorted: view.sort.key === id ? view.sort.direction : null,
    })),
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
    linked: snapshot.linked,
    loading: view.listing === 'loading',
    moveCursorTo: (entry): void => {
      clickedRef.current = [clickedRef.current[1], entry];
      send(() => moveCursor(panel, { entry, kind: 'to' }));
    },
    open: (entry): void => {
      // A sort moved the rows between the two clicks: the entry now under the pointer is not the one meant.
      const [first] = clickedRef.current;

      if (first !== null && first !== entry) {
        return;
      }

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
    picker,
    rowAt: (index): EntryModel | null => rows.get(index) ?? null,
    showRows: (first, count): void => {
      // Asked by the list as it scrolls or resizes, not by the user: the notice stays.
      send(() => showRows(panel, first, count), 'keeps');
    },
    stale: view.stale,
    status: tText(view.status),
    toggleSelect: (entry): void => {
      send(() => select(panel, { entry, kind: 'toggle' }));
    },
    total: view.total,
  };
};
