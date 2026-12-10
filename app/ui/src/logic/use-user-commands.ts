import { useCallback, useEffect, useRef, useState } from 'react';

import type { FieldProblem, Placeholder, Refusal, UserCommandsView } from '../ipc/bindings.generated';
import type { ArgModel, CommandDraftModel, DraftText, UserCommandRowModel, UserCommandsModel } from './models';
import type { ArgDraft, CommandDraft } from './user-command-draft';

import { useI18n } from '../i18n';
import { editUserCommands, getUserCommands } from '../ipc';
import { send } from '../state/connect';
import { useCore } from '../state/store';
import { useButtonDrafts } from './use-button-drafts';
import { useCoreStore } from './use-send';
import { argOfPlaceholder, commandOf, draftOf, emptyDraft } from './user-command-draft';

type Editing = { readonly draft: CommandDraft; readonly problems: Problems };

/** The refused fields' problems by field id, in the core's words. */
type Problems = Readonly<Record<string, string>>;

const FIELDS: readonly string[] = ['name', 'program', 'args', 'folder'];

const replaceAt = <T>(items: readonly T[], index: number, item: T): readonly T[] =>
  items.map((candidate, at) => (at === index ? item : candidate));

const omit = (problems: Problems, field: string): Problems =>
  Object.fromEntries(Object.entries(problems).filter(([key]) => key !== field));

const problemsOf = (fields: readonly FieldProblem[], tText: (text: FieldProblem['text']) => string): Problems =>
  Object.fromEntries(fields.map((field) => [field.field, tText(field.text)]));

/** The commands' section: `getUserCommands` on mount and after each `keymap-changed` (the core sends it after every
 * edit); `null` until the page arrives. */
export const useUserCommands = (): null | UserCommandsModel => {
  const store = useCoreStore();
  const { tText } = useI18n();
  const keymap = useCore((state) => state.snapshot?.keymap);
  // The core tells the bar's change by `buttons-changed`; the buttons' drafts follow it.
  const bar = useCore((state) => state.snapshot?.buttons);
  const [view, setView] = useState<null | UserCommandsView>(null);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [problem, setProblem] = useState<null | string>(null);
  // A save in flight: a second Save before it ends would add the command twice.
  const savingRef = useRef(false);

  const load = useCallback((): void => {
    void send(store, async () => {
      setView(await getUserCommands());
    });
  }, [store]);

  useEffect(() => {
    load();
  }, [bar, keymap, load]);

  const sendEdit = useCallback(
    (change: Parameters<typeof editUserCommands>[0], onDone?: () => void): void => {
      setProblem(null);
      void send(store, () => editUserCommands(change)).then((refusal) => {
        if (refusal === null) {
          onDone?.();
        } else {
          setProblem(tText(refusal.text));
        }
      });
    },
    [store, tText],
  );

  const buttons = useButtonDrafts({ onDone: load, onProblem: setProblem, view });

  if (view === null) {
    return null;
  }

  // `update` reads the draft as it is when the change lands, so two changes in one tick both stay.
  const change = (update: (draft: CommandDraft) => Partial<CommandDraft>, field?: string): void => {
    setEditing((current) => {
      if (current === null) {
        return current;
      }
      const problems = field === undefined ? current.problems : omit(current.problems, field);

      return { draft: { ...current.draft, ...update(current.draft) }, problems };
    });
  };
  const open = (draft: CommandDraft): void => {
    setProblem(null);
    setEditing({ draft, problems: {} });
  };
  const close = (): void => {
    setEditing(null);
  };

  const refused = (refusal: Refusal): void => {
    const fields = refusal.fields.filter((field) => FIELDS.includes(field.field));

    if (refusal.code === 'invalid-fields' && fields.length > 0) {
      setEditing((current) => current && { ...current, problems: problemsOf(fields, tText) });
    } else {
      setProblem(tText(refusal.text));
    }
  };

  const save = (draft: CommandDraft): void => {
    if (savingRef.current) {
      return;
    }
    savingRef.current = true;
    setProblem(null);
    void send(store, () => editUserCommands({ command: commandOf(draft), kind: 'save-command' })).then((refusal) => {
      savingRef.current = false;
      if (refusal === null) {
        close();
      } else {
        refused(refusal);
      }
    });
  };
  const labelOf = (kind: Placeholder['kind']): string => {
    const found = view.placeholders.find((candidate) => candidate.placeholder.kind === kind);

    return found === undefined ? kind : tText(found.label);
  };

  const rows = view.commands.map((command, index): UserCommandRowModel => ({
    edit: (): void => {
      open(draftOf(command));
    },
    group: command.group,
    id: command.id,
    moveDown:
      index === view.commands.length - 1
        ? null
        : (): void => {
            sendEdit({ id: command.id, kind: 'move-command', to: index + 1 });
          },
    moveUp:
      index === 0
        ? null
        : (): void => {
            sendEdit({ id: command.id, kind: 'move-command', to: index - 1 });
          },
    name: command.name,
    program: command.program,
    remove: (): void => {
      sendEdit({ id: command.id, kind: 'remove-command' });
    },
  }));

  const draftModel = (state: Editing): CommandDraftModel => {
    const { draft, problems } = state;
    const text = (
      value: string,
      field: string | undefined,
      set: (value: string) => Partial<CommandDraft>,
    ): DraftText => ({
      change: (next: string): void => {
        change(() => set(next), field);
      },
      problem: field === undefined ? null : (problems[field] ?? null),
      value,
    });
    const withArgs = (edit: (args: readonly ArgDraft[]) => readonly ArgDraft[]): void => {
      change((current) => ({ args: edit(current.args) }), 'args');
    };
    const argModel = (arg: ArgDraft, index: number): ArgModel => {
      const remove = (): void => {
        withArgs((args) => args.filter((_, at) => at !== index));
      };

      switch (arg.kind) {
        case 'asked': {
          return {
            id: index,
            kind: 'asked',
            label: labelOf('asked'),
            prompt: {
              change: (value: string): void => {
                withArgs((args) => replaceAt(args, index, { kind: 'asked', prompt: value }));
              },
              problem: null,
              value: arg.prompt,
            },
            remove,
          };
        }
        case 'placeholder': {
          return { id: index, kind: 'placeholder', label: labelOf(arg.placeholder.kind), remove };
        }
        case 'text': {
          return {
            id: index,
            kind: 'text',
            remove,
            text: {
              change: (value: string): void => {
                withArgs((args) => replaceAt(args, index, { kind: 'text', text: value }));
              },
              problem: null,
              value: arg.text,
            },
          };
        }
      }
    };

    return {
      addText: (): void => {
        withArgs((args) => [...args, { kind: 'text', text: '' }]);
      },
      args: draft.args.map(argModel),
      argsProblem: problems.args ?? null,
      cancel: close,
      folder: {
        choice: draft.folderChoice,
        choose: (choice): void => {
          change(() => ({ folderChoice: choice }), 'folder');
        },
        path: text(draft.folderPath, 'folder', (folderPath) => ({ folderPath })),
      },
      group: text(draft.group, undefined, (group) => ({ group })),
      name: text(draft.name, 'name', (name) => ({ name })),
      output: draft.output,
      placeholders: view.placeholders.map((placeholder) => ({
        add: (): void => {
          withArgs((args) => [...args, argOfPlaceholder(placeholder.placeholder)]);
        },
        label: tText(placeholder.label),
      })),
      program: text(draft.program, 'program', (program) => ({ program })),
      save: (): void => {
        save(draft);
      },
      setOutput: (output): void => {
        change(() => ({ output }));
      },
    };
  };

  return {
    buttons: buttons.buttons,
    commands: rows,
    create: (): void => {
      open(emptyDraft);
    },
    draft: editing === null ? null : draftModel(editing),
    newButton: buttons.newButton,
    problem,
  };
};
