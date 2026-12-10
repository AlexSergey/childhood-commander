import { useCallback, useEffect } from 'react';

import type { KeyBinding, KeyChord, KeyCommand, Modifier, PanelId, Snapshot } from '../ipc/bindings.generated';
import type { CoreState } from '../state/core-state';
import type { CoreSignal } from '../state/store';
import type { NativeMenuApi } from './use-native-menu';

import {
  activatePanel,
  askQuit,
  contextMenu,
  moveCursor,
  openEntry,
  openParent,
  runAction,
  runUserCommand,
  selectByMask,
  toggleSelect,
  updateSetting,
} from '../ipc';
import { send } from '../state/connect';
import { cursorAnchor, panelAnchor } from './panel-anchor';
import { useCoreStore } from './use-send';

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

/** Whether the key press is exactly the chord: its key (`Space` is the space bar) and its modifiers, no more. */
export const matches = (event: KeyboardEvent, chord: KeyChord): boolean =>
  sameKey(event.key, chord.key) &&
  (Object.keys(HELD) as Modifier[]).every((modifier) => HELD[modifier](event) === chord.modifiers.includes(modifier));

/** Whether the key goes into a field that types: an input, a text area, a select or an editable text. */
export const isTextField = (target: EventTarget | null): boolean =>
  target instanceof HTMLInputElement ||
  target instanceof HTMLTextAreaElement ||
  target instanceof HTMLSelectElement ||
  (target instanceof HTMLElement && target.isContentEditable);

// Enter and Space on a focused button activate that button: the keymap leaves them to it.
const isButtonActivation = (event: KeyboardEvent): boolean =>
  event.target instanceof HTMLButtonElement && (event.key === 'Enter' || event.key === ' ');

export type KeymapApi = {
  /** Runs a command as its key would: nothing while paused, while a module view is open or before the snapshot. */
  readonly runCommand: (command: KeyCommand) => void;
};

type KeymapOptions = {
  /** The native menu: an activation of its items runs their commands. */
  readonly menu: NativeMenuApi;
  readonly onOpenPalette: () => void;
  readonly onOpenSettings: () => void;
  readonly onShowKeys: () => void;
  /** While `true` no key is matched: a sheet of the UI's own is open. */
  readonly paused: boolean;
};

// The snapshot a command runs on, or null when none may run: paused, a module view open (it does not stop `keydown`
// from reaching `window`), or no snapshot yet.
const runnable = (state: CoreState, paused: boolean): null | Snapshot =>
  paused || state.views.length > 0 ? null : state.snapshot;

const other = (panel: PanelId): PanelId => (panel === 'left' ? 'right' : 'left');

// The command to send for a bound key, or null when it has nothing to act on (no cursor).
const commandFor = (
  command: KeyCommand,
  snapshot: Snapshot,
  handlers: Pick<KeymapOptions, 'menu' | 'onOpenPalette' | 'onOpenSettings' | 'onShowKeys'>,
): (() => Promise<void>) | null => {
  const { active } = snapshot;
  const cursor = snapshot[active].cursor?.entry ?? null;

  switch (command.kind) {
    case 'context-menu': {
      return async (): Promise<void> => {
        handlers.menu.popup(await contextMenu(active, cursor), cursorAnchor(active));
      };
    }
    case 'move-cursor': {
      return (): Promise<void> => moveCursor(active, command.to);
    }
    case 'open': {
      return cursor === null ? null : (): Promise<void> => openEntry(active, cursor);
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
    case 'open-settings': {
      return (): Promise<void> => {
        handlers.onOpenSettings();

        return Promise.resolve();
      };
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
    case 'select-by-mask': {
      return (): Promise<void> => selectByMask(active, command.mode);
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
    case 'switch-panel': {
      return (): Promise<void> => activatePanel(other(active));
    }
    case 'toggle-button-bar': {
      const { setting, shown } = snapshot.buttons;

      return setting === '' ? null : (): Promise<void> => updateSetting({ key: setting, value: !shown });
    }
    case 'toggle-select': {
      return cursor === null ? null : (): Promise<void> => toggleSelect(active, cursor);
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
    default: {
      // A command of a kind this UI does not know runs nothing.
      return null;
    }
  }
};

/**
 * Binds a `keydown` listener on `window`; a matched chord sends its command on the active panel. Listens
 * (`store.listen`) for `menu-activated` and runs `menu.commandOf(item)` through `runCommand` (an unknown id, or any
 * while paused, runs nothing).
 */
export const useKeymap = ({ menu, onOpenPalette, onOpenSettings, onShowKeys, paused }: KeymapOptions): KeymapApi => {
  const store = useCoreStore();

  const runCommand = useCallback(
    (command: KeyCommand): void => {
      const snapshot = runnable(store.getState(), paused);

      if (snapshot === null) {
        return;
      }

      const run = commandFor(command, snapshot, { menu, onOpenPalette, onOpenSettings, onShowKeys });

      if (run !== null) {
        void send(store, run);
      }
    },
    [menu, onOpenPalette, onOpenSettings, onShowKeys, paused, store],
  );

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      const snapshot = runnable(store.getState(), paused);

      if (snapshot === null || isTextField(event.target) || isButtonActivation(event)) {
        return;
      }

      const binding = snapshot.keymap.find((candidate: KeyBinding) => matches(event, candidate.chord));

      if (binding === undefined) {
        return;
      }

      event.preventDefault();
      runCommand(binding.command);
    };

    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [paused, runCommand, store]);

  useEffect(
    () =>
      store.listen((signal: CoreSignal) => {
        const command = menu.commandOf(signal.item);

        if (command !== null) {
          runCommand(command);
        }
      }),
    [menu, runCommand, store],
  );

  return { runCommand };
};
