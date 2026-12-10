import { useRef, useState } from 'react';

import type { UiKey } from '../i18n/keys';
import type { ButtonSymbol, KeyCommand, UserCommandsView } from '../ipc/bindings.generated';
import type { ButtonDraftModel } from './models';

import { useI18n } from '../i18n';
import { editUserCommands } from '../ipc';
import { send } from '../state/connect';
import { useCoreStore } from './use-send';

/** What the user changed in one button over what is stored; `runs` is the key of a line of `runnable`. */
type Change = {
  readonly label?: string;
  readonly problems: Problems;
  readonly runs?: string;
  readonly symbol?: ButtonSymbol | null;
};

type Problems = Readonly<Record<string, string>>;

const NOTHING: Change = { problems: {} };

const SYMBOLS: Readonly<Record<ButtonSymbol, UiKey>> = {
  copy: 'ui.buttons.symbol.copy',
  folder: 'ui.buttons.symbol.folder',
  gear: 'ui.buttons.symbol.gear',
  move: 'ui.buttons.symbol.move',
  play: 'ui.buttons.symbol.play',
  star: 'ui.buttons.symbol.star',
  terminal: 'ui.buttons.symbol.terminal',
  trash: 'ui.buttons.symbol.trash',
};

const keyOf = (command: KeyCommand): string => JSON.stringify(command);

type Drafts = {
  readonly buttons: readonly ButtonDraftModel[];
  readonly newButton: () => void;
};

type Options = {
  /** Called after an edit the core took. */
  readonly onDone: () => void;
  /** A refusal that belongs to no field, in the core's words; `null` clears it. */
  readonly onProblem: (problem: null | string) => void;
  readonly view: null | UserCommandsView;
};

/** The buttons' part of the commands' section: a draft per stored button and the new one being made. */
export const useButtonDrafts = ({ onDone, onProblem, view }: Options): Drafts => {
  const store = useCoreStore();
  const { t, tText } = useI18n();
  const [changes, setChanges] = useState<Readonly<Record<number, Change>>>({});
  const [fresh, setFresh] = useState<Change | null>(null);
  // A save in flight: a second Save before it ends would add the button twice.
  const savingRef = useRef(false);

  if (view === null) {
    return { buttons: [], newButton: (): void => undefined };
  }

  const lines = view.runnable.map((line) => ({
    command: line.command,
    key: keyOf(line.command),
    title: tText(line.title),
  }));
  const runnable = lines.map(({ key, title }) => ({ key, title }));
  const symbols = (Object.keys(SYMBOLS) as ButtonSymbol[]).map((symbol) => ({ label: t(SYMBOLS[symbol]), symbol }));

  // The new button is `id: null`; the others are told apart by their id.
  const patch = (id: null | number, edit: (current: Change) => Change): void => {
    if (id === null) {
      setFresh((current) => (current === null ? current : edit(current)));
    } else {
      setChanges((all) => ({ ...all, [id]: edit(all[id] ?? NOTHING) }));
    }
  };
  const forget = (id: null | number): void => {
    if (id === null) {
      setFresh(null);
    } else {
      setChanges((all) => Object.fromEntries(Object.entries(all).filter(([key]) => Number(key) !== id)));
    }
  };

  const sendEdit = (change: Parameters<typeof editUserCommands>[0], done?: () => void): void => {
    onProblem(null);
    void send(store, () => editUserCommands(change)).then((refusal) => {
      if (refusal === null) {
        done?.();
        onDone();
      } else {
        onProblem(tText(refusal.text));
      }
    });
  };

  const draftOf = (id: null | number, index: number): ButtonDraftModel => {
    const stored = view.buttons.find((button) => button.id === id);
    const change = (id === null ? fresh : changes[id]) ?? NOTHING;
    const label = change.label ?? stored?.label ?? '';
    const symbol = change.symbol === undefined ? (stored?.symbol ?? null) : change.symbol;
    const runs = change.runs ?? (stored === undefined ? (lines[0]?.key ?? '') : keyOf(stored.runs));

    const update = (next: Partial<Change>, field?: string): void => {
      patch(id, (current) => ({
        ...current,
        ...next,
        problems: Object.fromEntries(Object.entries(current.problems).filter(([key]) => key !== field)),
      }));
    };
    const move = (to: number): void => {
      if (id !== null) {
        sendEdit({ id, kind: 'move-button', to });
      }
    };

    return {
      down: (): void => {
        move(index + 1);
      },
      id,
      label,
      problems: change.problems,
      remove: (): void => {
        if (id !== null) {
          sendEdit({ id, kind: 'remove-button' }, () => {
            forget(id);
          });
        }
      },
      runnable,
      runs,
      save: (): void => {
        const command = lines.find((line) => line.key === runs)?.command ?? stored?.runs;

        if (savingRef.current || command === undefined) {
          return;
        }
        savingRef.current = true;
        onProblem(null);
        void send(store, () =>
          editUserCommands({ button: { id, label, runs: command, symbol }, kind: 'save-button' }),
        ).then((refusal) => {
          savingRef.current = false;
          if (refusal === null) {
            forget(id);
            onDone();

            return;
          }
          const runsProblem = refusal.fields.find((field) => field.field === 'runs');

          if (refusal.code === 'invalid-fields' && runsProblem !== undefined) {
            patch(id, (current) => ({ ...current, problems: { runs: tText(runsProblem.text) } }));
          } else {
            onProblem(tText(refusal.text));
          }
        });
      },
      setLabel: (value): void => {
        update({ label: value });
      },
      setRuns: (key): void => {
        update({ runs: key }, 'runs');
      },
      setSymbol: (value): void => {
        update({ symbol: value });
      },
      symbol,
      symbols,
      up: (): void => {
        move(Math.max(0, index - 1));
      },
    };
  };

  const stored = view.buttons.map((button, index) => draftOf(button.id, index));

  return {
    buttons: fresh === null ? stored : [...stored, draftOf(null, stored.length)],
    newButton: (): void => {
      setFresh(NOTHING);
    },
  };
};
