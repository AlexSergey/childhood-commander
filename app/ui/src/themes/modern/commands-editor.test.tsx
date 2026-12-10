import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type {
  ArgModel,
  ButtonDraftModel,
  CommandDraftModel,
  DraftText,
  UserCommandRowModel,
  UserCommandsModel,
} from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { CommandsEditor } from './commands-editor';

const field = (value: string, problem: null | string = null): DraftText => ({ change: vi.fn(), problem, value });

const row = (over: Partial<UserCommandRowModel> = {}): UserCommandRowModel => ({
  edit: vi.fn(),
  group: null,
  id: 1,
  moveDown: vi.fn(),
  moveUp: vi.fn(),
  name: 'Write args',
  program: '/bin/echo',
  remove: vi.fn(),
  ...over,
});

const draft = (over: Partial<CommandDraftModel> = {}): CommandDraftModel => ({
  addText: vi.fn(),
  args: [],
  argsProblem: null,
  cancel: vi.fn(),
  folder: { choice: 'active-folder', choose: vi.fn(), path: field('') },
  group: field(''),
  name: field(''),
  output: 'hidden',
  placeholders: [
    { add: vi.fn(), label: 'The path under the cursor' },
    { add: vi.fn(), label: 'A question asked when it runs' },
  ],
  program: field(''),
  save: vi.fn(),
  setOutput: vi.fn(),
  ...over,
});

const buttonDraft = (over: Partial<ButtonDraftModel> = {}): ButtonDraftModel => ({
  down: vi.fn(),
  id: 4,
  label: 'Menu',
  problems: {},
  remove: vi.fn(),
  runnable: [
    { key: 'a', title: 'New folder' },
    { key: 'b', title: 'User menu' },
    { key: 'c', title: 'Copy' },
    { key: 'd', title: 'Move' },
  ],
  runs: 'a',
  save: vi.fn(),
  setLabel: vi.fn(),
  setRuns: vi.fn(),
  setSymbol: vi.fn(),
  symbol: 'star',
  symbols: [
    { label: 'Folder', symbol: 'folder' },
    { label: 'Star', symbol: 'star' },
    { label: 'Copy', symbol: 'copy' },
  ],
  up: vi.fn(),
  ...over,
});

const editor = (over: Partial<UserCommandsModel> = {}): UserCommandsModel => ({
  buttons: [],
  commands: [row()],
  create: vi.fn(),
  draft: null,
  newButton: vi.fn(),
  problem: null,
  ...over,
});

const show = (model: UserCommandsModel): void => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <CommandsEditor model={model} />
    </I18nProvider>,
  );
};

const args: readonly ArgModel[] = [
  { id: 0, kind: 'text', remove: vi.fn(), text: field('--') },
  { id: 1, kind: 'placeholder', label: 'The path under the cursor', remove: vi.fn() },
  { id: 2, kind: 'asked', label: 'A question asked when it runs', prompt: field('Message'), remove: vi.fn() },
];

describe('CommandsEditor', () => {
  describe('negative cases', () => {
    it('with no command it says so', () => {
      show(editor({ commands: [] }));

      expect(screen.getByText('No commands yet.')).toBeInTheDocument();
      expect(screen.queryByRole('list')).not.toBeInTheDocument();
    });

    it('no draft shows no form', () => {
      show(editor());

      expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'New command' })).toBeInTheDocument();
    });

    it("a field's problem is shown under it and the field is aria-invalid", () => {
      show(editor({ draft: draft({ name: field('', 'Give it a name.'), program: field('x', 'Not absolute.') }) }));

      const name = screen.getByRole('textbox', { name: 'Name' });
      const program = screen.getByRole('textbox', { name: 'Program' });

      expect(name).toBeInvalid();
      expect(name).toHaveAccessibleDescription('Give it a name.');
      expect(program).toBeInvalid();
      expect(program).toHaveAccessibleDescription('Not absolute.');
      expect(screen.getByRole('textbox', { name: 'Submenu' })).toBeValid();
    });

    it("the arguments' problem and the section's problem are alerts", () => {
      show(editor({ draft: draft({ argsProblem: 'A question needs words.' }), problem: 'The file is read-only.' }));

      expect(screen.getAllByRole('alert').map((alert) => alert.textContent)).toEqual([
        'The file is read-only.',
        'A question needs words.',
      ]);
    });

    it('a new button cannot be removed or moved, and its refused Runs shows the problem', () => {
      show(editor({ buttons: [buttonDraft({ id: null, problems: { runs: 'Pick one.' } })], commands: [] }));

      expect(screen.getByRole('button', { name: 'Remove' })).toBeDisabled();
      expect(screen.getByRole('button', { name: 'Move up' })).toBeDisabled();
      expect(screen.getByRole('button', { name: 'Move down' })).toBeDisabled();
      expect(screen.getByRole('alert')).toHaveTextContent('Pick one.');
      expect(screen.getByRole('combobox', { name: 'Runs' })).toHaveAccessibleDescription('Pick one.');
    });

    it('the first row has no Move up and the last no Move down', () => {
      show(editor({ commands: [row({ moveUp: null }), row({ id: 2, moveDown: null })] }));

      const [first, last] = screen.getAllByRole('listitem');

      expect(within(first as HTMLElement).getByRole('button', { name: 'Move up' })).toBeDisabled();
      expect(within(last as HTMLElement).getByRole('button', { name: 'Move down' })).toBeDisabled();
    });
  });

  describe('positive cases', () => {
    it('draws a stored button as a form that saves, removes and moves it', () => {
      const button = buttonDraft();
      show(editor({ buttons: [button], commands: [] }));

      fireEvent.change(screen.getByRole('textbox', { name: 'Label' }), { target: { value: 'Mine' } });
      fireEvent.change(screen.getByRole('combobox', { name: 'Icon' }), { target: { value: 'folder' } });
      fireEvent.change(screen.getByRole('combobox', { name: 'Icon' }), { target: { value: 'none' } });
      fireEvent.change(screen.getByRole('combobox', { name: 'Runs' }), { target: { value: 'b' } });
      fireEvent.click(screen.getByRole('button', { name: 'Remove' }));
      fireEvent.click(screen.getByRole('button', { name: 'Move up' }));
      fireEvent.click(screen.getByRole('button', { name: 'Move down' }));
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));

      expect(button.setLabel).toHaveBeenCalledWith('Mine');
      expect(button.setSymbol).toHaveBeenNthCalledWith(1, 'folder');
      expect(button.setSymbol).toHaveBeenNthCalledWith(2, null);
      expect(button.setRuns).toHaveBeenCalledWith('b');
      expect(button.remove).toHaveBeenCalledOnce();
      expect(button.up).toHaveBeenCalledOnce();
      expect(button.down).toHaveBeenCalledOnce();
      expect(button.save).toHaveBeenCalledOnce();
    });

    it('New button asks the model for an empty draft', () => {
      const model = editor();
      show(model);

      fireEvent.click(screen.getByRole('button', { name: 'New button' }));

      expect(model.newButton).toHaveBeenCalledOnce();
    });

    it('lists each command with its buttons', () => {
      const model = editor({ commands: [row({ group: 'Tools' })] });
      show(model);

      const item = screen.getByRole('listitem');

      expect(within(item).getByText('Write args')).toBeInTheDocument();
      expect(within(item).getByText('/bin/echo')).toBeInTheDocument();
      expect(within(item).getByText('Submenu: Tools')).toBeInTheDocument();
      for (const name of ['Edit', 'Move up', 'Move down', 'Remove']) {
        fireEvent.click(within(item).getByRole('button', { name }));
      }
      const [{ edit, moveDown, moveUp, remove }] = model.commands as [UserCommandRowModel];
      expect([edit, moveUp, moveDown, remove].map((call) => vi.mocked(call as () => void).mock.calls.length)).toEqual([
        1, 1, 1, 1,
      ]);
    });

    it('New command opens the draft', () => {
      const model = editor();
      show(model);

      fireEvent.click(screen.getByRole('button', { name: 'New command' }));

      expect(model.create).toHaveBeenCalledOnce();
    });

    it("the draft's fields are labelled", () => {
      show(editor({ draft: draft({ args, group: field('Tools'), name: field('Echo'), program: field('/bin/echo') }) }));

      expect(screen.getByRole('textbox', { name: 'Name' })).toHaveValue('Echo');
      expect(screen.getByRole('textbox', { name: 'Program' })).toHaveValue('/bin/echo');
      expect(screen.getByRole('textbox', { name: 'Submenu' })).toHaveValue('Tools');
      expect(screen.getByRole('radiogroup', { name: 'Run in' })).toBeInTheDocument();
      expect(screen.getByRole('radio', { name: "This panel's folder" })).toBeChecked();
      expect(screen.getByRole('radiogroup', { name: 'Output' })).toBeInTheDocument();
      expect(screen.getByRole('radio', { name: 'Hidden' })).toBeChecked();
      expect(screen.getByRole('textbox', { name: 'Question' })).toHaveValue('Message');
      expect(screen.getByText('The path under the cursor')).toBeInTheDocument();
      expect(screen.getAllByRole('button', { name: 'Remove' })).toHaveLength(4);
    });

    it('a text typed into a field is passed on', () => {
      const name = field('');
      show(editor({ draft: draft({ name }) }));

      fireEvent.change(screen.getByRole('textbox', { name: 'Name' }), { target: { value: 'E' } });

      expect(name.change).toHaveBeenCalledWith('E');
    });

    it('a path field is there for This folder only', () => {
      const model = draft({ folder: { choice: 'fixed', choose: vi.fn(), path: field('/tmp') } });
      show(editor({ draft: model }));

      expect(screen.getByRole('textbox', { name: 'This folder' })).toHaveValue('/tmp');
      fireEvent.click(screen.getByRole('radio', { name: "The other panel's folder" }));
      expect(model.folder.choose).toHaveBeenCalledWith('other-folder');
    });

    it('Save, Cancel, Add text and the output choice are wired', () => {
      const model = draft();
      show(editor({ draft: model }));

      fireEvent.click(screen.getByRole('button', { name: 'Add text' }));
      fireEvent.click(screen.getByRole('radio', { name: 'Shown in a window' }));
      fireEvent.click(screen.getByRole('button', { name: 'Save' }));
      fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

      expect(model.addText).toHaveBeenCalledOnce();
      expect(model.setOutput).toHaveBeenCalledWith('shown');
      expect(model.save).toHaveBeenCalledOnce();
      expect(model.cancel).toHaveBeenCalledOnce();
    });

    it("Add a placeholder lists the placeholders' labels", () => {
      const model = draft();
      show(editor({ draft: model }));

      expect(screen.queryByRole('menuitem')).not.toBeInTheDocument();
      fireEvent.click(screen.getByRole('button', { name: 'Add a placeholder' }));

      expect(screen.getAllByRole('menuitem').map((item) => item.textContent)).toEqual([
        'The path under the cursor',
        'A question asked when it runs',
      ]);
      fireEvent.click(screen.getByRole('menuitem', { name: 'A question asked when it runs' }));
      expect(model.placeholders[1]?.add).toHaveBeenCalledOnce();
      expect(screen.queryByRole('menuitem')).not.toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Add a placeholder' })).toHaveFocus();
    });

    it('Escape closes the placeholder menu and keeps the focus on its button', () => {
      const model = draft();
      show(editor({ draft: model }));
      fireEvent.click(screen.getByRole('button', { name: 'Add a placeholder' }));

      fireEvent.keyDown(screen.getByRole('menuitem', { name: 'The path under the cursor' }), { key: 'Escape' });

      expect(screen.queryByRole('menuitem')).not.toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Add a placeholder' })).toHaveFocus();
      expect(model.cancel).not.toHaveBeenCalled();
    });

    it('Escape in a field cancels the draft and is handled', () => {
      const model = draft();
      show(editor({ draft: model }));

      const notPrevented = fireEvent.keyDown(screen.getByRole('textbox', { name: 'Name' }), { key: 'Escape' });

      expect(notPrevented).toBe(false);
      expect(model.cancel).toHaveBeenCalledOnce();
    });

    // jsdom does not move the focus on Tab: the order is the order of the tabbable elements in the document.
    it('Tab reaches every control in order', () => {
      show(editor({ draft: draft({ args: args.slice(0, 1) }) }));

      const controls = [
        ...screen.getAllByRole('button'),
        ...screen.getAllByRole('radio'),
        ...screen.getAllByRole('textbox'),
      ];
      const tabbable = controls
        .filter((element) => !element.hasAttribute('disabled') && element.tabIndex >= 0)
        .sort((first, second) => (first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1));

      expect(tabbable.map((element) => element.tagName)).toHaveLength(17);
      [
        'Edit',
        'Move up',
        'Move down',
        'Remove',
        'New command',
        'Name',
        'Program',
        'Submenu',
        'Arguments',
        'Remove',
        'Add text',
        'Add a placeholder',
        "This panel's folder",
        'Hidden',
        'Save',
        'Cancel',
        'New button',
      ].forEach((name, index) => {
        expect(tabbable[index]).toHaveAccessibleName(name);
      });
    });

    it('the arguments hint advises a literal -- and the path placeholders', () => {
      show(editor({ draft: draft() }));

      const hint = screen.getByText(/literal --/u);

      expect(hint).toHaveTextContent('path placeholders');
      expect(screen.getByRole('list', { name: 'Arguments' })).toHaveAccessibleDescription(hint.textContent);
    });
  });
});
