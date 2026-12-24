import { useCallback, useEffect, useRef } from 'react';

import type {
  EntryId,
  KeyBinding,
  KeyChord,
  KeyCommand,
  MenuBar,
  MenuItem,
  Modifier,
  PanelId,
  Snapshot,
} from '../ipc/bindings.generated';
import type { CoreState } from '../state/core-state';
import type { CoreSignal } from '../state/store';
import type { FavouriteActChoice, NativeMenuApi, ZoneActChoice } from './use-native-menu';

import {
  activatePanel,
  actOnZone,
  askQuit,
  breakdown,
  cancelSizing,
  clearHistory,
  comparePanels,
  contextMenu,
  countEntries,
  editFavourites,
  filter,
  filterByMask,
  goBack,
  goForward,
  goToFolder,
  loadSelection,
  mirrorPanel,
  moveCursor,
  openEntry,
  openFavourite,
  openInOther,
  openParent,
  openPlace,
  picker,
  runAction,
  runUserCommand,
  saveSelection,
  select,
  selectByMask,
  setAgentControl,
  setDebugJournal,
  sizeFolders,
  sortBy,
  swapPanels,
  toggleFoldersFirst,
  toggleHidden,
  toggleLinked,
  updateSetting,
  viewer,
} from '../ipc';
import { send } from '../state/connect';
import { pressedKey } from './chord-of';
import { cursorAnchor, favouriteTabAt, panelAnchor, zoneTabAt } from './panel-anchor';
import { useCoreStore } from './use-send';
import { settingValue } from './use-setting-value';
import { viewerDeed, WRAP } from './viewer-command';
import { popFavouriteMenu, popZoneMenu } from './zone-menu';

const HELD: Readonly<Record<Modifier, (event: KeyboardEvent) => boolean>> = {
  command: (event) => event.metaKey,
  control: (event) => event.ctrlKey,
  option: (event) => event.altKey,
  shift: (event) => event.shiftKey,
};

// Space is the space bar; a one-letter key is compared in either case, as Shift makes `n` arrive as `N`.
const sameKey = (pressed: string, chord: string): boolean => {
  const named = chord === 'Space' ? ' ' : chord;

  return pressed.length === 1 && named.length === 1 ? pressed.toLowerCase() === named.toLowerCase() : pressed === named;
};

/**
 * Whether the key press is exactly the chord: its key (`Space` is the space bar) and its modifiers, no more. `pressed`
 * is the key it is read as.
 */
export const matches = (event: KeyboardEvent, chord: KeyChord, pressed = pressedKey(event)): boolean =>
  sameKey(pressed, chord.key) &&
  (Object.keys(HELD) as Modifier[]).every((modifier) => HELD[modifier](event) === chord.modifiers.includes(modifier));

/** Whether the key goes into a field that types: an input, a text area, a select or an editable text. */
export const isTextField = (target: EventTarget | null): boolean =>
  target instanceof HTMLInputElement ||
  target instanceof HTMLTextAreaElement ||
  target instanceof HTMLSelectElement ||
  (target instanceof HTMLElement && target.isContentEditable);

// A key pressed inside a dialog is the dialog's: Escape closes it and never reaches a command.
const isInDialog = (target: EventTarget | null): boolean =>
  target instanceof Element && target.closest('dialog') !== null;

// Enter and Space on a focused button activate that button: the keymap leaves them to it, unless the button refused
// its own press (a zone tab refuses Space, which is the keymap's select).
const isButtonActivation = (event: KeyboardEvent): boolean =>
  event.target instanceof HTMLButtonElement && (event.key === 'Enter' || event.key === ' ') && !event.defaultPrevented;

/**
 * Whether a key press is the app's (the keymap's, or the open breakdown's or picker's): none of a text field, of a dialog,
 * nor Enter or Space on a focused button.
 */
export const isAppKey = (event: KeyboardEvent): boolean =>
  !isTextField(event.target) && !isInDialog(event.target) && !isButtonActivation(event);

/** Whether the command starts, or asks for, an operation on the files: the core's word, in the snapshot. */
const worksOnFiles = (command: KeyCommand, { fileCommandKinds }: Snapshot): boolean =>
  fileCommandKinds.includes(command.kind);

/** Whether `event` is bound to a command that works on the files. */
export const isFileCommand = (event: KeyboardEvent, snapshot: Snapshot): boolean =>
  snapshot.keymap.some(({ chord, command }) => worksOnFiles(command, snapshot) && matches(event, chord));

export type KeymapApi = {
  /**
   * Runs a command as its key would: nothing while paused, while a module view is open or before the snapshot. With
   * the viewer, the breakdown or the picker open (a command from the menu bar, the context menu, the palette or the
   * button bar) it closes it first, then runs; an act of the viewer's own runs on it. A file command chosen over the
   * viewer only closes it: its entries were covered, so the user chooses again with them in sight.
   */
  readonly runCommand: (command: KeyCommand) => void;
};

type KeymapOptions = {
  /** The native menu: an activation of its items runs their commands. */
  readonly menu: NativeMenuApi;
  readonly onOpenPalette: () => void;
  readonly onOpenSettings: () => void;
  /** `quick-filter`: the UI opens the bar of `panel` (the active one) and puts the focus in its field. */
  readonly onQuickFilter: (panel: PanelId) => void;
  /**
   * Offered every app key (`isAppKey`) before its binding runs, `bound` telling whether one matches; `true`: the quick
   * search took the key and the keymap does nothing more.
   */
  readonly onQuickSearchKey: (event: KeyboardEvent, bound: boolean) => boolean;
  readonly onShowKeys: () => void;
  /** While `true` no key is matched: a sheet of the UI's own is open. */
  readonly paused: boolean;
};

/**
 * The snapshot a command runs on, or null when none may run: paused, a module view open (it does not stop `keydown`
 * from reaching `window`), or no snapshot yet.
 */
export const runnable = (state: CoreState, paused: boolean): null | Snapshot =>
  paused || state.views.length > 0 ? null : state.snapshot;

// Held, each of these would act again on every repeat: turn the order or a switch over, most saving the settings file.
const ONCE_PER_PRESS: ReadonlySet<KeyCommand['kind']> = new Set([
  'eject-zone',
  'quick-view',
  'sort-by',
  'swap-panels',
  'toggle-agent-control',
  'toggle-debug-journal',
  'toggle-folders-first',
  'toggle-hidden',
  'toggle-linked',
  // Held, F3 would open the viewer again as soon as its own repeats closed it.
  'view',
]);

// Whether the item of `items`, or of their submenus, that runs a command of `kind` is checked.
const checkedIn = (items: readonly MenuItem[], kind: KeyCommand['kind']): boolean =>
  items.some((item) =>
    item.kind === 'submenu'
      ? checkedIn(item.items, kind)
      : item.kind === 'command' && item.command.kind === kind && item.checked === true,
  );

// Whether the bar's item that runs a command of `kind` is checked; `false` when the bar has none.
const checkedOf = (menu: MenuBar, kind: KeyCommand['kind']): boolean =>
  menu.menus.some((bar) => checkedIn(bar.items, kind));

const other = (panel: PanelId): PanelId => (panel === 'left' ? 'right' : 'left');

// What a favourite's menu item runs: an open in its panel or the other, or an edit of the list.
const favouriteActFor = ({ act, favourite, panel }: FavouriteActChoice): (() => Promise<void>) => {
  switch (act) {
    case 'open': {
      return (): Promise<void> => openFavourite(panel, favourite, 'this-panel');
    }
    case 'open-in-other': {
      return (): Promise<void> => openFavourite(panel, favourite, 'other-panel');
    }
    case 'remove': {
      return (): Promise<void> => editFavourites({ favourite, kind: 'remove' });
    }
    case 'rename': {
      return (): Promise<void> => editFavourites({ favourite, kind: 'rename' });
    }
  }
};

// A command that acts on the entry under the cursor: null when there is none.
const onCursor = (cursor: EntryId | null, run: (entry: EntryId) => Promise<void>): (() => Promise<void>) | null =>
  cursor === null ? null : (): Promise<void> => run(cursor);

// The command to send for a bound key, or null when it has nothing to act on (no cursor).
const commandFor = (
  command: KeyCommand,
  snapshot: Snapshot,
  handlers: Pick<KeymapOptions, 'menu' | 'onOpenPalette' | 'onOpenSettings' | 'onQuickFilter' | 'onShowKeys'> & {
    /** Whether long lines go on below in the viewer. */
    readonly wraps: boolean;
  },
): (() => Promise<void>) | null => {
  const { active } = snapshot;
  const cursor = snapshot[active].cursor?.entry ?? null;

  switch (command.kind) {
    case 'add-favourite': {
      return (): Promise<void> => editFavourites({ both: command.both, kind: 'add', panel: active });
    }
    case 'cancel-sizing': {
      return (): Promise<void> => cancelSizing(active);
    }
    case 'clear-filters': {
      return (): Promise<void> => filter(active, { kind: 'clear-all' });
    }
    case 'clear-history': {
      return (): Promise<void> => clearHistory();
    }
    case 'compare-panels': {
      return (): Promise<void> => comparePanels();
    }
    case 'context-menu': {
      return async (): Promise<void> => {
        handlers.menu.popup(await contextMenu(active, cursor), cursorAnchor(active));
      };
    }
    case 'count-entries': {
      return (): Promise<void> => countEntries(active);
    }
    case 'eject-zone': {
      return (): Promise<void> => actOnZone(snapshot[active].zone, 'eject');
    }
    case 'filter-by-mask': {
      return (): Promise<void> => filterByMask(active);
    }
    case 'go-back': {
      return (): Promise<void> => goBack(active);
    }
    case 'go-forward': {
      return (): Promise<void> => goForward(active);
    }
    case 'go-to-folder': {
      return (): Promise<void> => goToFolder(active);
    }
    case 'load-selection': {
      return onCursor(cursor, (entry) => loadSelection(active, entry));
    }
    case 'mirror-panel': {
      return (): Promise<void> => mirrorPanel(active);
    }
    case 'move-cursor': {
      return (): Promise<void> => moveCursor(active, command.to);
    }
    case 'open': {
      return onCursor(cursor, (entry) => openEntry(active, entry));
    }
    case 'open-in-other': {
      return onCursor(cursor, () => openInOther(active));
    }
    case 'open-palette': {
      return (): Promise<void> => {
        handlers.onOpenPalette();

        return Promise.resolve();
      };
    }
    case 'open-parent': {
      return (): Promise<void> => openParent(active);
    }
    case 'open-place': {
      return (): Promise<void> => openPlace(active, command.place);
    }
    case 'open-settings': {
      return (): Promise<void> => {
        handlers.onOpenSettings();

        return Promise.resolve();
      };
    }
    case 'quick-filter': {
      return (): Promise<void> => {
        handlers.onQuickFilter(active);

        return Promise.resolve();
      };
    }
    case 'quick-view': {
      return (): Promise<void> => viewer({ kind: 'toggle-quick-view' });
    }
    case 'quit': {
      return (): Promise<void> => askQuit();
    }
    case 'run-action': {
      return (): Promise<void> => runAction(command.action, active);
    }
    case 'run-user-command': {
      return (): Promise<void> => runUserCommand(command.command, active);
    }
    case 'save-selection': {
      return (): Promise<void> => saveSelection(active);
    }
    case 'select': {
      return (): Promise<void> => select(active, command.how);
    }
    case 'select-by-mask': {
      return (): Promise<void> => selectByMask(active, command.mode);
    }
    case 'show-breakdown': {
      return (): Promise<void> => breakdown({ kind: 'show', panel: active });
    }
    case 'show-keys': {
      return (): Promise<void> => {
        handlers.onShowKeys();

        return Promise.resolve();
      };
    }
    case 'show-menu': {
      return (): Promise<void> => {
        handlers.menu.showBar();

        return Promise.resolve();
      };
    }
    case 'show-picker': {
      const panel = command.panel ?? active;

      return (): Promise<void> => picker({ kind: 'open', list: command.list, panel });
    }
    case 'size-folders': {
      return (): Promise<void> => sizeFolders(active, command.which);
    }
    case 'sort-by': {
      return (): Promise<void> => sortBy(active, command.key);
    }
    case 'swap-panels': {
      return (): Promise<void> => swapPanels();
    }
    case 'switch-panel': {
      return (): Promise<void> => activatePanel(other(active));
    }
    case 'toggle-agent-control': {
      const on = checkedOf(snapshot.menu, 'toggle-agent-control');

      return (): Promise<void> => setAgentControl(!on);
    }
    case 'toggle-button-bar': {
      const { setting, shown } = snapshot.buttons;

      return setting === '' ? null : (): Promise<void> => updateSetting({ key: setting, value: !shown });
    }
    case 'toggle-debug-journal': {
      const on = checkedOf(snapshot.menu, 'toggle-debug-journal');

      return (): Promise<void> => setDebugJournal(!on);
    }
    case 'toggle-folders-first': {
      return (): Promise<void> => toggleFoldersFirst();
    }
    case 'toggle-hidden': {
      return (): Promise<void> => toggleHidden();
    }
    case 'toggle-linked': {
      return (): Promise<void> => toggleLinked();
    }
    case 'toggle-select': {
      return onCursor(cursor, (entry) => select(active, { entry, kind: 'toggle-by-key' }));
    }
    case 'user-menu': {
      const items = snapshot.menu.user;

      return items.length === 0
        ? null
        : (): Promise<void> => {
            handlers.menu.popup(items, panelAnchor(active));

            return Promise.resolve();
          };
    }
    case 'view': {
      return onCursor(cursor, () => viewer({ kind: 'open', panel: active }));
    }
    case 'viewer': {
      return snapshot.viewer === null ? null : viewerDeed(command.act, snapshot.viewer, handlers.wraps);
    }
    default: {
      // A command of a kind this UI does not know runs nothing.
      return null;
    }
  }
};

/**
 * Binds a `keydown` listener on `window`; a matched chord sends its command on the active panel (none while the
 * viewer, the breakdown or the picker is open: the keys are its own). Listens
 * (`store.listen`) for `menu-activated` and runs `menu.commandOf(item)` through `runCommand` (an unknown id, or any
 * while paused, runs nothing).
 */
export const useKeymap = ({
  menu,
  onOpenPalette,
  onOpenSettings,
  onQuickFilter,
  onQuickSearchKey,
  onShowKeys,
  paused,
}: KeymapOptions): KeymapApi => {
  const store = useCoreStore();
  // The quick search's handler changes with every key typed: the listener reads the latest, it is not bound again.
  const quickSearchKeyRef = useRef(onQuickSearchKey);

  useEffect(() => {
    quickSearchKeyRef.current = onQuickSearchKey;
  }, [onQuickSearchKey]);

  // What a chosen item of any kind goes through: nothing while paused, what is open over the panels closed first. Over
  // the viewer `command` decides: the viewer's own runs on it, a file command closes it and runs nothing.
  const runWith = useCallback(
    (make: (snapshot: Snapshot) => (() => Promise<void>) | null, command?: KeyCommand): void => {
      const snapshot = runnable(store.getState(), paused);
      const run = snapshot === null ? null : make(snapshot);

      if (snapshot === null || run === null) {
        return;
      }
      const covered = snapshot.viewer !== null && command?.kind !== 'viewer';

      if (covered && command !== undefined && worksOnFiles(command, snapshot)) {
        void send(store, () => viewer({ kind: 'close' }));

        return;
      }

      void send(
        store,
        !covered && snapshot.breakdown === null && snapshot.picker === null
          ? run
          : async (): Promise<void> => {
              if (covered) {
                await viewer({ kind: 'close' });
              }
              if (snapshot.breakdown !== null) {
                await breakdown({ kind: 'close' });
              } else if (snapshot.picker !== null) {
                await picker({ kind: 'close' });
              }
              await run();
            },
      );
    },
    [paused, store],
  );

  const runCommand = useCallback(
    (command: KeyCommand): void => {
      runWith(
        (snapshot) =>
          commandFor(command, snapshot, {
            menu,
            onOpenPalette,
            onOpenSettings,
            onQuickFilter,
            onShowKeys,
            wraps: settingValue(store.getState(), WRAP) !== false,
          }),
        command,
      );
    },
    [menu, onOpenPalette, onOpenSettings, onQuickFilter, onShowKeys, runWith, store],
  );

  const runZoneAct = useCallback(
    ({ act, zone }: ZoneActChoice): void => {
      runWith(() => (): Promise<void> => actOnZone(zone, act));
    },
    [runWith],
  );

  const runFavouriteAct = useCallback(
    (choice: FavouriteActChoice): void => {
      runWith(() => favouriteActFor(choice));
    },
    [runWith],
  );

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      const snapshot = runnable(store.getState(), paused);

      // While the viewer, the breakdown or the picker is open the keys are its own (`useViewerKeys`, `useBreakdown`,
      // `usePicker`).
      if (snapshot?.breakdown !== null || snapshot.picker !== null || snapshot.viewer !== null) {
        return;
      }

      const binding = snapshot.keymap.find((candidate: KeyBinding) => matches(event, candidate.chord));
      const tab = zoneTabAt(event.target);
      const favourite = favouriteTabAt(event.target);

      // The same on a favourite's tab: its own menu, in its panel's row.
      if (favourite !== null && binding?.command.kind === 'context-menu') {
        event.preventDefault();

        if (!event.repeat) {
          void send(store, async () => {
            await popFavouriteMenu(favourite.panel, favourite.favourite, favourite.point, menu.popup);
          });
        }

        return;
      }

      // The context menu's key on a tab opens the tab's menu, and never presses the tab (Enter does, on a button).
      if (tab !== null && binding?.command.kind === 'context-menu') {
        event.preventDefault();

        if (!event.repeat) {
          void send(store, async () => {
            await popZoneMenu(tab.zone, tab.point, menu.popup);
          });
        }

        return;
      }

      if (!isAppKey(event)) {
        return;
      }

      if (quickSearchKeyRef.current(event, binding !== undefined)) {
        event.preventDefault();

        return;
      }

      if (binding === undefined) {
        return;
      }

      event.preventDefault();

      if (event.repeat && ONCE_PER_PRESS.has(binding.command.kind)) {
        return;
      }

      runCommand(binding.command);
    };

    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [menu, paused, runCommand, store]);

  useEffect(
    () =>
      store.listen((signal: CoreSignal) => {
        const command = menu.commandOf(signal.item);
        const choice = menu.zoneActOf(signal.item);
        const favourite = menu.favouriteActOf(signal.item);

        if (command !== null) {
          runCommand(command);
        } else if (choice !== null) {
          runZoneAct(choice);
        } else if (favourite !== null) {
          runFavouriteAct(favourite);
        }
      }),
    [menu, runCommand, runFavouriteAct, runZoneAct, store],
  );

  return { runCommand };
};
