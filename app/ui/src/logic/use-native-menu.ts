import { useEffect, useMemo, useRef } from 'react';

import type {
  FavouriteAct,
  FavouriteId,
  KeyCommand,
  MenuBar,
  MenuItem,
  NativeItem,
  NativeMenuBar,
  PanelId,
  Text,
  ZoneAct,
  ZoneId,
} from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';

import { useI18n } from '../i18n';
import { popupMenu, setMenu } from '../ipc';
import { send } from '../state/connect';
import { useCore } from '../state/store';
import { panelAnchor } from './panel-anchor';
import { useCoreStore } from './use-send';

/** An act on a favourite that a menu item of its tab names, with the panel whose row the menu was opened in. */
export type FavouriteActChoice = {
  readonly act: FavouriteAct;
  readonly favourite: FavouriteId;
  readonly panel: PanelId;
};

/** A point of the window in logical pixels, from its top-left: where a popup opens. */
export type MenuPoint = { readonly x: number; readonly y: number };

export type NativeMenuApi = {
  /** The command an item id names (`m:` or `p:` and the command's wire form); `null` for an id that names none. */
  readonly commandOf: (id: string) => KeyCommand | null;
  /** The act on a favourite that an item id names (`f:` and its act, panel and favourite); `null` for any other id. */
  readonly favouriteActOf: (id: string) => FavouriteActChoice | null;
  /** Pops `items` up at `point` (logical pixels of the window), without the system items; ids `p:` and the command. */
  readonly popup: (items: readonly MenuItem[], point: MenuPoint) => void;
  /** Pops the whole bar up as one menu, a submenu per menu, at the active panel. */
  readonly showBar: () => void;
  /** The act on a zone that an item id names (`z:` and its wire form); `null` for any other id. */
  readonly zoneActOf: (id: string) => null | ZoneActChoice;
};

/** An act on a zone that a menu item names. */
export type ZoneActChoice = { readonly act: ZoneAct; readonly zone: ZoneId };

// The bar's ids and a popup's: both name their command, so a stale id never resolves to another command.
const BAR_PREFIX = 'm:';
const POPUP_PREFIX = 'p:';
const ZONE_ACT_PREFIX = 'z:';
const ZONE_ACTS: readonly ZoneAct[] = ['eject', 'unmount', 'mount'];
const FAVOURITE_ACT_PREFIX = 'f:';
const FAVOURITE_ACTS: readonly FavouriteAct[] = ['open', 'open-in-other', 'rename', 'remove'];
const PANELS: readonly PanelId[] = ['left', 'right'];

// A command item's id names its command, not its place: a choice made on an older bar still runs what it showed.
const idOf = (prefix: string, command: KeyCommand): string => `${prefix}${JSON.stringify(command)}`;

const isCommand = (value: unknown): value is KeyCommand =>
  typeof value === 'object' &&
  value !== null &&
  !Array.isArray(value) &&
  typeof Reflect.get(value, 'kind') === 'string';

/** The command `id` names (the ids come from `idOf` of the core's own commands), or `null` for any other id. */
const commandOf = (id: string): KeyCommand | null => {
  const prefix = [BAR_PREFIX, POPUP_PREFIX].find((candidate) => id.startsWith(candidate));

  if (prefix === undefined) {
    return null;
  }

  try {
    const command: unknown = JSON.parse(id.slice(prefix.length));

    return isCommand(command) ? command : null;
  } catch {
    return null;
  }
};

const isZoneAct = (value: unknown): value is ZoneAct => ZONE_ACTS.some((act) => act === value);

/** The act and the zone `id` names, or `null` for any other id: only the three acts and a whole number count. */
const zoneActOf = (id: string): null | ZoneActChoice => {
  if (!id.startsWith(ZONE_ACT_PREFIX)) {
    return null;
  }

  try {
    const choice: unknown = JSON.parse(id.slice(ZONE_ACT_PREFIX.length));
    const act: unknown = typeof choice === 'object' && choice !== null ? Reflect.get(choice, 'act') : undefined;
    const zone: unknown = typeof choice === 'object' && choice !== null ? Reflect.get(choice, 'zone') : undefined;

    return isZoneAct(act) && typeof zone === 'number' && Number.isInteger(zone) && zone >= 0 ? { act, zone } : null;
  } catch {
    return null;
  }
};

const isFavouriteAct = (value: unknown): value is FavouriteAct => FAVOURITE_ACTS.some((act) => act === value);

const isPanel = (value: unknown): value is PanelId => PANELS.some((panel) => panel === value);

/** The act, the panel and the favourite `id` names, or `null` for any other id: only the four acts, a panel and a
 * whole number count. */
const favouriteActOf = (id: string): FavouriteActChoice | null => {
  if (!id.startsWith(FAVOURITE_ACT_PREFIX)) {
    return null;
  }

  try {
    const choice: unknown = JSON.parse(id.slice(FAVOURITE_ACT_PREFIX.length));
    const field = (name: string): unknown =>
      typeof choice === 'object' && choice !== null ? Reflect.get(choice, name) : undefined;
    const act = field('act');
    const panel = field('panel');
    const favourite = field('favourite');

    return isFavouriteAct(act) &&
      isPanel(panel) &&
      typeof favourite === 'number' &&
      Number.isInteger(favourite) &&
      favourite >= 0
      ? { act, favourite, panel }
      : null;
  } catch {
    return null;
  }
};

type Worder = (text: Text) => string;

// An item with every title resolved and each command item named by its command (`idOf`).
const wordItem = (source: MenuItem, prefix: string, tText: Worder): NativeItem => {
  switch (source.kind) {
    case 'command': {
      return {
        checked: source.checked,
        chord: source.chord,
        enabled: source.enabled,
        id: idOf(prefix, source.command),
        kind: 'command',
        title: tText(source.title),
      };
    }
    case 'favourite': {
      const choice = { act: source.act, favourite: source.favourite, panel: source.panel };

      return {
        checked: null,
        chord: null,
        enabled: source.enabled,
        id: `${FAVOURITE_ACT_PREFIX}${JSON.stringify(choice)}`,
        kind: 'command',
        title: tText(source.title),
      };
    }
    case 'separator': {
      return { kind: 'separator' };
    }
    case 'submenu': {
      return {
        items: source.items.map((inner) => wordItem(inner, prefix, tText)),
        kind: 'submenu',
        title: tText(source.title),
      };
    }
    case 'system': {
      return { item: source.item, kind: 'system' };
    }
    case 'zone-act': {
      return {
        checked: null,
        chord: null,
        enabled: source.enabled,
        id: `${ZONE_ACT_PREFIX}${JSON.stringify({ act: source.act, zone: source.zone })}`,
        kind: 'command',
        title: tText(source.title),
      };
    }
  }
};

const word = (menu: MenuBar, tText: Worder): NativeMenuBar => ({
  menus: menu.menus.map((source) => ({
    id: source.id,
    items: source.items.map((item) => wordItem(item, BAR_PREFIX, tText)),
    title: tText(source.title),
  })),
});

// A popup holds no system items (they act on the app, the bar keeps them), no submenu left empty, and no separator
// first, last or doubled.
const forPopup = (items: readonly NativeItem[]): NativeItem[] => {
  const kept: NativeItem[] = [];

  for (const item of items) {
    if (item.kind === 'system') {
      continue;
    }

    const next = item.kind === 'submenu' ? { ...item, items: forPopup(item.items) } : item;
    const useless =
      (next.kind === 'submenu' && next.items.length === 0) ||
      (next.kind === 'separator' && (kept.length === 0 || kept.at(-1)?.kind === 'separator'));

    if (!useless) {
      kept.push(next);
    }
  }

  if (kept.at(-1)?.kind === 'separator') {
    kept.pop();
  }

  return kept;
};

/** The bars on their way to the shell: one `setMenu` at a time, so an older bar never lands after a newer one. */
type Outbox = { busy: boolean; next: NativeMenuBar | null; sent: null | string };

// Sends the newest bar waiting, one at a time; a bar that waited while a newer came is never sent, nor one equal to
// the bar sent last.
const drain = async (store: CoreStore, outbox: Outbox): Promise<void> => {
  outbox.busy = true;

  try {
    while (outbox.next !== null) {
      const bar = outbox.next;
      const json = JSON.stringify(bar);

      outbox.next = null;

      // Not the user's command: a notice shown stays. A refused bar is not taken as sent: the next change sends it.
      if (json !== outbox.sent && (await send(store, () => setMenu(bar), 'keeps')) === null) {
        outbox.sent = json;
      }
    }
  } finally {
    outbox.busy = false;
  }
};

/**
 * Sends the bar (`setMenu`) once the snapshot and the dictionary are loaded and again whenever `snapshot.menu` or the
 * locale changes (an unchanged resolved bar is not sent again); each command item's id is `m:` and its command's
 * wire form, so `commandOf` reads the command from the id itself. One bar is sent at a time: while one is unanswered,
 * only the newest that follows waits. Mounted once, by the screen.
 */
export const useNativeMenu = (): NativeMenuApi => {
  const store = useCoreStore();
  const menu = useCore((state) => state.snapshot?.menu ?? null);
  const loaded = useCore((state) => state.dictionary !== null);
  const { tText } = useI18n();
  const outboxRef = useRef<Outbox>({ busy: false, next: null, sent: null });

  useEffect(() => {
    if (menu === null || !loaded) {
      return;
    }

    const outbox = outboxRef.current;

    outbox.next = word(menu, tText);

    if (!outbox.busy) {
      void drain(store, outbox);
    }
  }, [loaded, menu, store, tText]);

  return useMemo<NativeMenuApi>(() => {
    const show = (items: readonly NativeItem[], point: MenuPoint): void => {
      const shown = forPopup(items);

      if (shown.length > 0) {
        // Not the user's command: a notice shown stays.
        void send(store, () => popupMenu({ id: 'commands', items: shown, title: '' }, point.x, point.y), 'keeps');
      }
    };

    const popup = (items: readonly MenuItem[], point: MenuPoint): void => {
      show(
        items.map((item) => wordItem(item, POPUP_PREFIX, tText)),
        point,
      );
    };

    const showBar = (): void => {
      const current = store.getState().snapshot;

      if (current === null) {
        return;
      }

      show(
        current.menu.menus.map((source) => ({
          items: source.items.map((item) => wordItem(item, POPUP_PREFIX, tText)),
          kind: 'submenu',
          title: tText(source.title),
        })),
        panelAnchor(current.active),
      );
    };

    return { commandOf, favouriteActOf, popup, showBar, zoneActOf };
  }, [store, tText]);
};
