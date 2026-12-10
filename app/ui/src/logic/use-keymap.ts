import { useEffect } from 'react';

import type { KeyBinding, KeyChord, KeyCommand, Modifier, PanelId, Snapshot } from '../ipc/bindings.generated';

import { activatePanel, moveCursor, openEntry, openParent, runAction, selectByMask, toggleSelect } from '../ipc';
import { send } from '../state/connect';
import { useCoreStore } from './use-send';

const HELD: Readonly<Record<Modifier, (event: KeyboardEvent) => boolean>> = {
  command: (event) => event.metaKey,
  control: (event) => event.ctrlKey,
  option: (event) => event.altKey,
  shift: (event) => event.shiftKey,
};

/** Whether the key press is exactly the chord: its key (`Space` is the space bar) and its modifiers, no more. */
export const matches = (event: KeyboardEvent, chord: KeyChord): boolean =>
  event.key === (chord.key === 'Space' ? ' ' : chord.key) &&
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

type KeymapOptions = {
  readonly onOpenSettings: () => void;
  /** While `true` no key is matched: a sheet of the UI's own is open. */
  readonly paused: boolean;
};

const other = (panel: PanelId): PanelId => (panel === 'left' ? 'right' : 'left');

// The command to send for a bound key, or null when it has nothing to act on (no cursor).
const commandFor = (
  command: KeyCommand,
  snapshot: Snapshot,
  onOpenSettings: () => void,
): (() => Promise<void>) | null => {
  const { active } = snapshot;
  const cursor = snapshot[active].cursor?.entry ?? null;

  switch (command.kind) {
    case 'move-cursor': {
      return (): Promise<void> => moveCursor(active, command.to);
    }
    case 'open': {
      return cursor === null ? null : (): Promise<void> => openEntry(active, cursor);
    }
    case 'open-parent': {
      return (): Promise<void> => openParent(active);
    }
    case 'open-settings': {
      return (): Promise<void> => {
        onOpenSettings();

        return Promise.resolve();
      };
    }
    case 'run-action': {
      return (): Promise<void> => runAction(command.action, active);
    }
    case 'select-by-mask': {
      return (): Promise<void> => selectByMask(active, command.mode);
    }
    case 'switch-panel': {
      return (): Promise<void> => activatePanel(other(active));
    }
    case 'toggle-select': {
      return cursor === null ? null : (): Promise<void> => toggleSelect(active, cursor);
    }
  }
};

/** Binds a `keydown` listener on `window`; a matched chord sends its command on the active panel. */
export const useKeymap = ({ onOpenSettings, paused }: KeymapOptions): void => {
  const store = useCoreStore();

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      const state = store.getState();

      // A modal view does not stop `keydown` from reaching `window`, so nothing is matched while one is open.
      if (
        paused ||
        state.snapshot === null ||
        state.views.length > 0 ||
        isTextField(event.target) ||
        isButtonActivation(event)
      ) {
        return;
      }

      const binding = state.snapshot.keymap.find((candidate: KeyBinding) => matches(event, candidate.chord));

      if (binding === undefined) {
        return;
      }

      event.preventDefault();

      const command = commandFor(binding.command, state.snapshot, onOpenSettings);

      if (command !== null) {
        void send(store, command);
      }
    };

    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [onOpenSettings, paused, store]);
};
