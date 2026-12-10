import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { UserCommand, UserCommandsView } from '../ipc/bindings.generated';
import type { CommandDraftModel, UserCommandsModel } from './models';

import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { events, snapshot, text } from '../test/fixtures';
import { useUserCommands } from './use-user-commands';

const WRITE: UserCommand = {
  args: [
    { kind: 'literal', text: '--' },
    { kind: 'placeholder', placeholder: { kind: 'cursor-path' } },
  ],
  folder: { kind: 'active-folder' },
  group: null,
  id: 1,
  name: 'Write args',
  output: 'hidden',
  program: '/bin/echo',
};
const NOTE: UserCommand = {
  args: [{ kind: 'placeholder', placeholder: { kind: 'asked', prompt: 'Message' } }],
  folder: { kind: 'fixed', path: '/tmp' },
  group: 'Tools',
  id: 2,
  name: 'Note',
  output: 'shown',
  program: '/usr/bin/note',
};
const LAST: UserCommand = { ...WRITE, args: [], id: 3, name: 'Last' };

const page: UserCommandsView = {
  buttons: [],
  commands: [WRITE, NOTE, LAST],
  placeholders: [
    { label: text('core.placeholder.cursor-path'), placeholder: { kind: 'cursor-path' } },
    { label: text('core.placeholder.other-folder'), placeholder: { kind: 'other-folder' } },
    { label: text('core.placeholder.asked'), placeholder: { kind: 'asked', prompt: '' } },
  ],
  runnable: [],
};

const MAKE_FOLDER = { action: 'file-operations.make-folder', kind: 'run-action' } as const;
const MAKE_FOLDER_KEY = JSON.stringify(MAKE_FOLDER);
const USER_MENU_KEY = JSON.stringify({ kind: 'user-menu' });
const buttonsPage: UserCommandsView = {
  ...page,
  buttons: [
    { id: 7, label: 'Menu', runs: { kind: 'user-menu' }, symbol: 'star' },
    { id: 8, label: 'Folder', runs: MAKE_FOLDER, symbol: null },
  ],
  runnable: [
    { command: MAKE_FOLDER, title: text('core.command.make-folder.name') },
    { command: { kind: 'user-menu' }, title: text('core.command.user-menu.name') },
  ],
};

const edits = (): readonly unknown[] =>
  calls()
    .filter((call) => call.command === 'edit_user_commands')
    .map((call) => call.args);
const savedCommands = (): readonly unknown[] =>
  (edits() as readonly { readonly edit: { readonly command: unknown } }[]).map((call) => call.edit.command);
const asked = (): number => calls().filter((call) => call.command === 'get_user_commands').length;

const started = async (
  overrides: Parameters<typeof mockCore>[0] = {},
): Promise<{ readonly model: () => UserCommandsModel; readonly store: ReturnType<typeof storeWith> }> => {
  mockCore({ editUserCommands: () => null, getUserCommands: () => page, ...overrides });
  const store = storeWith(snapshot);
  const { result } = renderHook(() => useUserCommands(), { wrapper: coreWrapper(store) });

  await waitFor(() => {
    expect(result.current).not.toBeNull();
  });

  return {
    model: (): UserCommandsModel => {
      if (result.current === null) {
        throw new Error('the model is not ready');
      }

      return result.current;
    },
    store,
  };
};

const draftOf = (model: () => UserCommandsModel): CommandDraftModel => {
  const { draft } = model();

  if (draft === null) {
    throw new Error('no draft is open');
  }

  return draft;
};

const fill = (model: () => UserCommandsModel): void => {
  act(() => {
    draftOf(model).name.change('Echo');
  });
  act(() => {
    draftOf(model).program.change('/bin/echo');
  });
};

describe('useUserCommands', () => {
  describe('negative cases', () => {
    it('nothing before the page loads', () => {
      mockCore({ getUserCommands: () => new Promise(() => undefined) });
      const { result } = renderHook(() => useUserCommands(), { wrapper: coreWrapper(storeWith(snapshot)) });

      expect(result.current).toBeNull();
    });

    it('a refused save puts each problem under its field and keeps the draft', async () => {
      const fields = ['name', 'program', 'args', 'folder'].map((field) => ({ field, text: text(`problem.${field}`) }));
      const { model } = await started({
        editUserCommands: () => refuse('invalid-fields', text('core.error.invalid-fields'), fields),
      });
      act(() => {
        model().create();
      });
      act(() => {
        draftOf(model).save();
      });

      await waitFor(() => {
        expect(draftOf(model).name.problem).toBe('problem.name');
      });
      const draft = draftOf(model);
      expect(draft.program.problem).toBe('problem.program');
      expect(draft.argsProblem).toBe('problem.args');
      expect(draft.folder.path.problem).toBe('problem.folder');
      expect(model().problem).toBeNull();
    });

    it('typing in a field clears its problem only', async () => {
      const fields = ['name', 'program'].map((field) => ({ field, text: text(`problem.${field}`) }));
      const { model } = await started({
        editUserCommands: () => refuse('invalid-fields', text('core.error.invalid-fields'), fields),
      });
      act(() => {
        model().create();
      });
      act(() => {
        draftOf(model).save();
      });
      await waitFor(() => {
        expect(draftOf(model).name.problem).not.toBeNull();
      });

      act(() => {
        draftOf(model).name.change('E');
      });

      expect(draftOf(model).name.problem).toBeNull();
      expect(draftOf(model).program.problem).toBe('problem.program');
    });

    it("a read-only file is the section's problem and the draft stays", async () => {
      const { model } = await started({ editUserCommands: () => refuse('settings-read-only', text('core.error.ro')) });
      act(() => {
        model().create();
      });
      fill(model);
      act(() => {
        draftOf(model).save();
      });

      await waitFor(() => {
        expect(model().problem).toBe('core.error.ro');
      });
      expect(model().draft).not.toBeNull();
      expect(draftOf(model).name.problem).toBeNull();
    });

    it('a second save while the first is in flight sends nothing more', async () => {
      let finish: () => void = () => undefined;
      const { model } = await started({
        editUserCommands: () =>
          new Promise<null>((resolve) => {
            finish = (): void => {
              resolve(null);
            };
          }),
      });
      act(() => {
        model().create();
      });
      fill(model);

      act(() => {
        draftOf(model).save();
      });
      act(() => {
        draftOf(model).save();
      });
      await waitFor(() => {
        expect(edits()).toHaveLength(1);
      });
      act(() => {
        finish();
      });

      await waitFor(() => {
        expect(model().draft).toBeNull();
      });
      expect(edits()).toHaveLength(1);
    });

    it('the first command cannot move up and the last cannot move down', async () => {
      const { model } = await started();

      const rows = model().commands;

      expect(rows[0]?.moveUp).toBeNull();
      expect(rows[0]?.moveDown).not.toBeNull();
      expect(rows[2]?.moveDown).toBeNull();
      expect(rows[2]?.moveUp).not.toBeNull();
    });

    it('a refused button save shows the problem under Runs', async () => {
      const { model } = await started({
        editUserCommands: () =>
          refuse('invalid-fields', text('core.error.invalid-fields'), [
            { field: 'runs', text: text('core.field.runs.invalid') },
          ]),
        getUserCommands: () => buttonsPage,
      });

      act(() => {
        model().buttons[0]?.save();
      });

      await waitFor(() => {
        expect(model().buttons[0]?.problems).toEqual({ runs: 'core.field.runs.invalid' });
      });
    });

    it('Remove on a new button sends nothing', async () => {
      const { model } = await started({ getUserCommands: () => buttonsPage });
      act(() => {
        model().newButton();
      });

      act(() => {
        model().buttons[2]?.remove();
      });

      expect(edits()).toEqual([]);
      expect(model().buttons).toHaveLength(3);
    });
  });

  describe('positive cases', () => {
    it('lists the commands of the page', async () => {
      const { model } = await started();

      expect(model().commands.map((row) => [row.id, row.name, row.program, row.group])).toEqual([
        [1, 'Write args', '/bin/echo', null],
        [2, 'Note', '/usr/bin/note', 'Tools'],
        [3, 'Last', '/bin/echo', null],
      ]);
      expect(model().draft).toBeNull();
    });

    it('a new draft is saved with a null id', async () => {
      const { model } = await started();
      act(() => {
        model().create();
      });
      fill(model);

      act(() => {
        draftOf(model).save();
      });

      await waitFor(() => {
        expect(edits()).toEqual([
          {
            edit: {
              command: {
                args: [],
                folder: { kind: 'active-folder' },
                group: null,
                id: null,
                name: 'Echo',
                output: 'hidden',
                program: '/bin/echo',
              },
              kind: 'save-command',
            },
          },
        ]);
      });
      await waitFor(() => {
        expect(model().draft).toBeNull();
      });
    });

    it('texts, placeholders and an asked prompt keep their order in the saved draft', async () => {
      const { model } = await started();
      act(() => {
        model().create();
      });
      fill(model);
      act(() => {
        draftOf(model).addText();
      });
      act(() => {
        draftOf(model).placeholders[0]?.add();
      });
      act(() => {
        draftOf(model).placeholders[2]?.add();
      });
      act(() => {
        const [first, , third] = draftOf(model).args;

        if (first?.kind === 'text') {
          first.text.change('--');
        }
        if (third?.kind === 'asked') {
          third.prompt.change('Message');
        }
      });
      act(() => {
        draftOf(model).save();
      });

      await waitFor(() => {
        expect(edits()).toHaveLength(1);
      });
      const [{ edit }] = edits() as [{ edit: { command: { args: unknown } } }];
      expect(edit.command.args).toEqual([
        { kind: 'literal', text: '--' },
        { kind: 'placeholder', placeholder: { kind: 'cursor-path' } },
        { kind: 'placeholder', placeholder: { kind: 'asked', prompt: 'Message' } },
      ]);
    });

    it('lists the placeholders of the page with their labels', async () => {
      const { model } = await started();
      act(() => {
        model().create();
      });

      expect(draftOf(model).placeholders.map((placeholder) => placeholder.label)).toEqual([
        'core.placeholder.cursor-path',
        'core.placeholder.other-folder',
        'core.placeholder.asked',
      ]);
    });

    it('editing opens the command as a draft with its id and its arguments', async () => {
      const { model } = await started();

      act(() => {
        model().commands[1]?.edit();
      });

      const draft = draftOf(model);
      expect(draft.name.value).toBe('Note');
      expect(draft.group.value).toBe('Tools');
      expect(draft.output).toBe('shown');
      expect(draft.folder.choice).toBe('fixed');
      expect(draft.folder.path.value).toBe('/tmp');
      expect(draft.args.map((arg) => arg.kind)).toEqual(['asked']);
      act(() => {
        draft.save();
      });
      await waitFor(() => {
        expect(edits()).toHaveLength(1);
      });
      expect(savedCommands()).toMatchObject([{ id: 2, name: 'Note' }]);
    });

    it('a fixed folder is sent with its path', async () => {
      const { model } = await started();
      act(() => {
        model().create();
      });
      fill(model);
      act(() => {
        draftOf(model).folder.choose('fixed');
      });
      act(() => {
        draftOf(model).folder.path.change('/Users/me/work');
      });
      act(() => {
        draftOf(model).setOutput('shown');
      });

      act(() => {
        draftOf(model).save();
      });

      await waitFor(() => {
        expect(savedCommands()).toMatchObject([{ folder: { kind: 'fixed', path: '/Users/me/work' }, output: 'shown' }]);
      });
    });

    it('removing an argument and cancelling close nothing else', async () => {
      const { model } = await started();
      act(() => {
        model().commands[0]?.edit();
      });

      act(() => {
        draftOf(model).args[0]?.remove();
      });
      expect(draftOf(model).args.map((arg) => arg.kind)).toEqual(['placeholder']);
      act(() => {
        draftOf(model).cancel();
      });

      expect(model().draft).toBeNull();
      expect(edits()).toEqual([]);
    });

    it('move up sends move-command with the index before', async () => {
      const { model } = await started();

      act(() => {
        model().commands[1]?.moveUp?.();
      });

      await waitFor(() => {
        expect(edits()).toEqual([{ edit: { id: 2, kind: 'move-command', to: 0 } }]);
      });
    });

    it('move down sends move-command with the index after', async () => {
      const { model } = await started();

      act(() => {
        model().commands[0]?.moveDown?.();
      });

      await waitFor(() => {
        expect(edits()).toEqual([{ edit: { id: 1, kind: 'move-command', to: 1 } }]);
      });
    });

    it('remove sends remove-command', async () => {
      const { model } = await started();

      act(() => {
        model().commands[1]?.remove();
      });

      await waitFor(() => {
        expect(edits()).toEqual([{ edit: { id: 2, kind: 'remove-command' } }]);
      });
    });

    it('the page is read again after keymap-changed', async () => {
      const { store } = await started();
      const before = asked();

      act(() => {
        store.dispatch(events.keymapChanged);
      });

      await waitFor(() => {
        expect(asked()).toBe(before + 1);
      });
    });

    it('New button adds a draft running the first runnable line', async () => {
      const { model } = await started({ getUserCommands: () => buttonsPage });

      act(() => {
        model().newButton();
      });

      const added = model().buttons.at(-1);
      expect(model().buttons).toHaveLength(3);
      expect(added).toMatchObject({ id: null, label: '', runs: MAKE_FOLDER_KEY, symbol: null });
      expect(added?.runnable).toEqual([
        { key: MAKE_FOLDER_KEY, title: 'core.command.make-folder.name' },
        { key: USER_MENU_KEY, title: 'core.command.user-menu.name' },
      ]);
      expect(model().buttons[0]).toMatchObject({ id: 7, label: 'Menu', runs: USER_MENU_KEY, symbol: 'star' });
    });

    it('Save sends save-button with id null for a new button', async () => {
      const { model } = await started({ getUserCommands: () => buttonsPage });
      act(() => {
        model().newButton();
      });
      act(() => {
        model().buttons[2]?.setLabel('Folder');
      });
      act(() => {
        model().buttons[2]?.setSymbol('folder');
      });
      act(() => {
        model().buttons[2]?.save();
      });

      await waitFor(() => {
        expect(edits()).toEqual([
          {
            edit: {
              button: {
                id: null,
                label: 'Folder',
                runs: { action: 'file-operations.make-folder', kind: 'run-action' },
                symbol: 'folder',
              },
              kind: 'save-button',
            },
          },
        ]);
      });
      await waitFor(() => {
        expect(model().buttons).toHaveLength(2);
      });
    });

    it('Save sends the changed runs of a stored button', async () => {
      const { model } = await started({ getUserCommands: () => buttonsPage });
      act(() => {
        model().buttons[0]?.setRuns(MAKE_FOLDER_KEY);
      });
      act(() => {
        model().buttons[0]?.save();
      });

      await waitFor(() => {
        expect(edits()).toEqual([
          {
            edit: {
              button: {
                id: 7,
                label: 'Menu',
                runs: { action: 'file-operations.make-folder', kind: 'run-action' },
                symbol: 'star',
              },
              kind: 'save-button',
            },
          },
        ]);
      });
    });

    it('Remove sends remove-button for a stored one', async () => {
      const { model } = await started({ getUserCommands: () => buttonsPage });

      act(() => {
        model().buttons[0]?.remove();
      });

      await waitFor(() => {
        expect(edits()).toEqual([{ edit: { id: 7, kind: 'remove-button' } }]);
      });
    });

    it('Move up sends move-button to the place before', async () => {
      const { model } = await started({ getUserCommands: () => buttonsPage });

      act(() => {
        model().buttons[1]?.up();
      });

      await waitFor(() => {
        expect(edits()).toEqual([{ edit: { id: 8, kind: 'move-button', to: 0 } }]);
      });
    });
  });
});
