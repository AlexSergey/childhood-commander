import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import type { QuestionView } from '../../ipc/bindings.generated';
import type { Completions } from '../../logic/models';
import type { QuestionActions, QuestionLocal } from '../../logic/question-model';

import { I18nProvider } from '../../i18n';
import { modelOf, questionWords, recordedActions } from '../../test/question-models';
import {
  conflictVariants,
  copyQuestion,
  copyRefusedQuestion,
  formQuestion,
  goToQuestion,
  maskQuestion,
  permanentQuestion,
  programQuestion,
  protectedQuestion,
  trashQuestion,
} from '../../test/questions';
import { modernKit } from './index';

const { Question } = modernKit;

const show = (
  view: QuestionView,
  over: Partial<QuestionLocal> = {},
  completions?: Completions,
): { readonly actions: QuestionActions; readonly unmount: () => void } => {
  const actions = recordedActions();
  const { unmount } = render(
    <I18nProvider core={questionWords} locale="en">
      <Question question={modelOf(view, over, actions, completions)} />
    </I18nProvider>,
  );

  return { actions, unmount };
};

// Draws `view` again with what the UI keeps changed, as the hook would on each state change.
const drawing =
  (view: QuestionView, actions: QuestionActions = recordedActions()) =>
  (over: Partial<QuestionLocal>): React.ReactElement => (
    <I18nProvider core={questionWords} locale="en">
      <Question question={modelOf(view, over, actions)} />
    </I18nProvider>
  );

const selectedName = (): QuestionView => {
  const view = formQuestion();

  return {
    ...view,
    fields: view.fields.map((field) =>
      field.id === 'name'
        ? {
            ...field,
            kind: {
              completes: false,
              kind: 'text',
              placeholder: null,
              selection: { end: 5, start: 0 },
              suggestions: [],
              value: 'notes.txt',
            },
          }
        : field,
    ),
  };
};

beforeEach(() => {
  // happy-dom has no modal dialog: showModal opens it and focuses its first control, as a browser does.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
    within(this).getAllByRole('button', { hidden: true })[0]?.focus();
  };
});

describe('Question (modern)', () => {
  describe('negative cases', () => {
    it('a permanent delete never makes delete the default', () => {
      show(permanentQuestion());
      const cancel = screen.getByRole('button', { name: 'Cancel' });
      const remove = screen.getByRole('button', { name: 'Delete' });

      expect(cancel).toHaveAttribute('data-default');
      expect(cancel).toHaveFocus();
      expect(remove).not.toHaveAttribute('data-default');
      expect(remove).toHaveAttribute('data-variant', 'danger');
    });

    it('no alertdialog without danger', () => {
      show(trashQuestion(['a']));

      expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
      expect(screen.getByRole('dialog')).toBeInTheDocument();
    });

    it('a locked or read-only item draws no Cancel button', () => {
      for (const why of ['locked', 'read-only'] as const) {
        const { unmount } = show(protectedQuestion(why));

        expect(screen.queryByRole('button', { name: 'Cancel' })).toBeNull();
        expect(screen.getAllByRole('button').map((button) => button.textContent)).toEqual(['', 'Yes, replaceY', 'NoN']);
        unmount();
      }
    });

    it("another user's item keeps its Cancel button", () => {
      show(protectedQuestion('not-owner'));

      expect(screen.getByRole('button', { name: 'Cancel' })).toBeInTheDocument();
      expect(screen.queryByRole('button', { name: /^Yes, replace/u })).toBeNull();
    });

    it('the buttons are disabled while pending', () => {
      show(trashQuestion(['a']), { pending: true });

      expect(screen.getByRole('button', { name: 'Move to the Trash' })).toBeDisabled();
      expect(screen.getByRole('button', { name: 'Cancel' })).toBeDisabled();
      expect(screen.getByRole('dialog')).toHaveAttribute('aria-busy', 'true');
    });

    it('Tab never leaves the dialog', () => {
      show(trashQuestion(['a']));
      const close = screen.getByRole('button', { name: 'Close' });
      const cancel = screen.getByRole('button', { name: 'Cancel' });

      cancel.focus();
      fireEvent.keyDown(cancel, { key: 'Tab' });
      expect(close).toHaveFocus();

      fireEvent.keyDown(close, { key: 'Tab', shiftKey: true });
      expect(cancel).toHaveFocus();
    });

    it("the program question's default is Cancel", () => {
      const { actions } = show(programQuestion());
      const cancel = screen.getByRole('button', { name: 'Cancel' });
      const run = screen.getByRole('button', { name: /^Run/u });

      expect(cancel).toHaveAttribute('data-default');
      expect(cancel).toHaveFocus();
      expect(run).not.toHaveAttribute('data-default');
      expect(run).toHaveAttribute('data-variant', 'danger');

      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Enter' });

      expect(actions.answer).toHaveBeenCalledWith('cancel');
    });

    it('there is one dialog element', () => {
      show(trashQuestion(['a']));

      // eslint-disable-next-line testing-library/no-node-access -- the count of an element has no role query
      expect(document.querySelectorAll('dialog')).toHaveLength(1);
    });

    it('a kind that differs offers no Replace button', () => {
      show(conflictVariants.kindDiffers());

      expect(screen.queryByRole('button', { name: /^Replace/u })).not.toBeInTheDocument();
      expect(screen.getByRole('button', { name: /Keep both/u })).toBeInTheDocument();
    });

    it('draws no refused list when nothing is refused', () => {
      show(copyQuestion());

      // Only the list of names: no list of refused items.
      expect(screen.getAllByRole('list', { hidden: true })).toHaveLength(1);
      expect(screen.queryByText(/cannot be written there/u)).toBeNull();
    });

    it('a secret field shows no value from the core and its typed value is no attribute', () => {
      const view = formQuestion();
      const canary = 'hunter2-canary';
      const actions = recordedActions();
      const model = (values: Record<string, boolean | string>): React.ReactElement => (
        <I18nProvider core={questionWords} locale="en">
          <Question question={modelOf(view, { values }, actions)} />
        </I18nProvider>
      );
      const { rerender } = render(model({}));
      const secret = screen.getByLabelText<HTMLInputElement>('Password');

      expect(secret).toHaveValue('');
      expect(secret).toHaveAttribute('type', 'password');
      expect(secret).toHaveAttribute('autocomplete', 'off');
      fireEvent.change(secret, { target: { value: canary } });
      // The wrapper does what the hook does: it keeps the typed value and draws again.
      rerender(model({ password: canary }));

      expect(screen.getByLabelText('Password')).toHaveValue(canary);
      expect(screen.getByLabelText('Password')).not.toHaveAttribute('value');
      // eslint-disable-next-line testing-library/no-node-access -- every attribute of every element is checked
      for (const element of document.body.querySelectorAll('*')) {
        for (const attribute of element.attributes) {
          expect(attribute.value).not.toContain(canary);
        }
      }
      expect(document.body.innerHTML).not.toContain(canary);

      rerender(model({}));
      expect(screen.getByLabelText('Password')).toHaveValue('');
      expect(modelOf(view).fields.find((field) => field.id === 'password')).toMatchObject({ value: '' });
    });

    it('a choice and a check box are disabled while pending', () => {
      show(formQuestion(), { pending: true });

      expect(screen.getByRole('radio', { name: 'Folder' })).toBeDisabled();
      expect(screen.getByRole('switch', { name: 'Open it after' })).toBeDisabled();
    });
  });

  describe('positive cases', () => {
    it('a trash question focuses its default', () => {
      show(trashQuestion(['notes.txt']));
      const move = screen.getByRole('button', { name: 'Move to the Trash' });

      expect(move).toHaveFocus();
      expect(move).toHaveAttribute('data-variant', 'primary');
      expect(screen.getByText('notes.txt')).toBeInTheDocument();
    });

    it('alertdialog on danger and the danger in words', () => {
      show(permanentQuestion());

      expect(screen.getByRole('alertdialog')).toHaveTextContent('This cannot be undone.');
    });

    it('labelled by the title and described by message and danger', () => {
      show(permanentQuestion());
      const dialog = screen.getByRole('alertdialog', { name: 'Delete 1 item permanently?' });

      expect(dialog).toHaveAccessibleDescription('2.05 MB in all This cannot be undone.');
    });

    it('each letter is a kbd and a keyshortcut', () => {
      show(trashQuestion(['a']));
      const move = screen.getByRole('button', { name: 'Move to the Trash' });
      // eslint-disable-next-line testing-library/no-node-access -- the kbd is hidden from the accessibility tree
      const kbd = move.querySelector('kbd');

      expect(move).toHaveAttribute('aria-keyshortcuts', 'T');
      expect(kbd).toHaveTextContent('T');
      expect(kbd).toHaveAttribute('aria-hidden', 'true');
      expect(kbd).toHaveAttribute('title', 'Press T');
      expect(screen.getByRole('button', { name: 'Cancel' })).not.toHaveAttribute('aria-keyshortcuts');
    });

    it('a form focuses its first field with its selection', () => {
      show(selectedName());
      const name = screen.getByRole<HTMLInputElement>('textbox', { name: 'Name' });

      expect(name).toHaveFocus();
      expect([name.selectionStart, name.selectionEnd]).toEqual([0, 5]);
    });

    it('a field problem is described and invalid', () => {
      show(formQuestion(), { problems: [{ field: 'name', text: { args: {}, key: 'core.answer.skip.label' } }] });
      const name = screen.getByRole('textbox', { name: 'Name' });

      expect(name).toHaveAttribute('aria-invalid', 'true');
      expect(name).toHaveAccessibleDescription('Skip');
    });

    it('a read-only item has no lock before its title', () => {
      show(protectedQuestion('read-only'));
      const title = screen.getByRole('heading', { name: '“notes.txt” is read-only. Replace it anyway?' });

      // eslint-disable-next-line testing-library/no-node-access -- an icon is a hidden svg with no role
      expect(title.querySelector('svg')).toBeNull();
    });

    it('Escape and the close button cancel a question whose Cancel is close-only', () => {
      const { actions } = show(protectedQuestion('locked'));

      fireEvent.keyDown(screen.getByRole('button', { name: /^No/u }), { key: 'Escape' });
      fireEvent.click(screen.getByRole('button', { name: 'Close' }));

      expect(actions.answer).toHaveBeenNthCalledWith(1, 'cancel');
      expect(actions.answer).toHaveBeenNthCalledWith(2, 'cancel');
    });

    it('Escape calls cancel', () => {
      const { actions } = show(trashQuestion(['a']));

      fireEvent.keyDown(screen.getByRole('button', { name: 'Move to the Trash' }), { key: 'Escape' });

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('cancel');
    });

    it('the close button calls cancel', () => {
      const { actions } = show(trashQuestion(['a']));

      fireEvent.click(screen.getByRole('button', { name: 'Close' }));

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('cancel');
    });

    it('the focus comes back when a refusal ends the wait', () => {
      const draw = drawing(trashQuestion(['a']));
      const { rerender } = render(draw({}));
      const move = screen.getByRole('button', { name: 'Move to the Trash' });

      // A browser drops the focus of a control that becomes disabled.
      move.blur();
      rerender(draw({ pending: true }));
      expect(move).not.toHaveFocus();
      rerender(draw({ pending: false }));

      expect(move).toHaveFocus();
    });

    it('the first refused field takes the focus when the wait ends', () => {
      const draw = drawing(formQuestion());
      const { rerender } = render(draw({}));
      const name = screen.getByRole('textbox', { name: 'Name' });
      screen.getByRole('button', { name: 'Show' }).focus();

      screen.getByRole('button', { name: 'Show' }).blur();
      rerender(draw({ pending: true }));
      rerender(
        draw({ pending: false, problems: [{ field: 'name', text: { args: {}, key: 'core.answer.skip.label' } }] }),
      );

      expect(name).toHaveFocus();
    });

    it('the focus returns on close', () => {
      render(<button type="button">opener</button>);
      const opener = screen.getByRole('button', { name: 'opener' });
      opener.focus();
      const { unmount } = show(trashQuestion(['a']));

      expect(opener).not.toHaveFocus();
      unmount();

      expect(opener).toHaveFocus();
    });

    it('the conflict draws Existing and Incoming side by side with Newer in words', () => {
      show(conflictVariants.incomingNewer());
      const existing = screen.getByRole('group', { name: 'Existing' });
      const incoming = screen.getByRole('group', { name: 'Incoming' });

      expect(within(existing).getByText('notes.txt')).toBeInTheDocument();
      expect(within(existing).getByText('120 bytes')).toBeInTheDocument();
      expect(within(existing).queryByText('Newer')).not.toBeInTheDocument();
      expect(within(incoming).getByText('Newer')).toBeInTheDocument();
    });

    it("every answer of a pair is drawn in the core's order with its letter", () => {
      show(conflictVariants.everyAnswer());
      const names = within(screen.getByRole('dialog'))
        .getAllByRole('button', { name: /^[A-Z]/u })
        .filter((button) => button.hasAttribute('aria-keyshortcuts') || button.textContent === 'Cancel')
        .map((button) => button.getAttribute('aria-keyshortcuts') ?? 'Cancel');

      expect(names).toEqual(['R', 'K', 'E', 'O', 'Z', 'U', 'S', 'Cancel']);
    });

    it('a choice is a segmented control and chooses', () => {
      const { actions } = show(formQuestion());

      expect(screen.getByRole('radio', { name: 'Folder' })).toHaveAttribute('aria-checked', 'true');
      fireEvent.click(screen.getByRole('radio', { name: 'File' }));

      expect(actions.setValue).toHaveBeenCalledExactlyOnceWith('kind', 'file');
    });

    it('draws no list without suggestions', () => {
      show(maskQuestion('add', '*.txt'));

      expect(screen.queryByRole('list', { name: 'Recent' })).toBeNull();
    });

    it('Enter on a focused choice segment is left to the segment, not the default answer', () => {
      const { actions } = show(formQuestion());
      const file = screen.getByRole('radio', { name: 'File' });

      file.focus();
      // fireEvent returns false when the key was prevented; the segment's own activation must stay.
      expect(fireEvent.keyDown(file, { key: 'Enter' })).toBe(true);

      expect(actions.answer).not.toHaveBeenCalled();
    });

    it('draws the suggestions under the field', () => {
      show(maskQuestion('add', '*.txt', 1, ['*.md', '*.jpg']));
      const list = screen.getByRole('list', { name: 'Recent' });

      expect(
        within(list)
          .getAllByRole('button')
          .map((button) => button.textContent),
      ).toEqual(['*.md', '*.jpg']);
    });

    it('ArrowDown from the field focuses the first suggestion', () => {
      show(maskQuestion('add', '*.txt', 1, ['*.md', '*.jpg']));
      const mask = screen.getByRole('textbox', { name: 'Mask' });

      mask.focus();
      // fireEvent returns false when the key was prevented.
      expect(fireEvent.keyDown(mask, { key: 'ArrowDown' })).toBe(false);

      expect(screen.getByRole('button', { name: '*.md' })).toHaveFocus();
      fireEvent.keyDown(screen.getByRole('button', { name: '*.md' }), { key: 'ArrowDown' });
      expect(screen.getByRole('button', { name: '*.jpg' })).toHaveFocus();
      fireEvent.keyDown(screen.getByRole('button', { name: '*.jpg' }), { key: 'ArrowUp' });
      fireEvent.keyDown(screen.getByRole('button', { name: '*.md' }), { key: 'ArrowUp' });
      expect(mask).toHaveFocus();
    });

    it('Enter on a suggestion puts it in the field and returns the focus', () => {
      const { actions } = show(maskQuestion('add', '*.txt', 1, ['*.md', '*.jpg']));
      const suggestion = screen.getByRole('button', { name: '*.jpg' });

      suggestion.focus();
      // The button's own Enter is left to it: not prevented, no answer.
      expect(fireEvent.keyDown(suggestion, { key: 'Enter' })).toBe(true);
      expect(actions.answer).not.toHaveBeenCalled();
      fireEvent.click(suggestion);

      expect(actions.setValue).toHaveBeenCalledExactlyOnceWith('mask', '*.jpg');
      expect(screen.getByRole('textbox', { name: 'Mask' })).toHaveFocus();
    });

    it('draws the completions of a completing field under it, apart from the recent folders', () => {
      show(goToQuestion('~/d', 1, ['~/Documents']), {}, { common: null, items: ['~/dev/', '~/Docs/'], pending: false });
      const list = screen.getByRole('list', { name: 'Folders' });

      expect(
        within(list)
          .getAllByRole('button')
          .map((button) => button.textContent),
      ).toEqual(['~/dev/', '~/Docs/']);
      expect(screen.getByRole('list', { name: 'Recent' })).toBeInTheDocument();
    });

    it('Tab waits for the folders still asked for: the focus stays in the field', () => {
      show(goToQuestion('~/d', 1, ['~/Documents']), {}, { common: null, items: [], pending: true });
      const field = screen.getByRole('textbox', { name: 'Folder' });

      field.focus();

      expect(fireEvent.keyDown(field, { key: 'Tab' })).toBe(false);
      expect(field).toHaveFocus();
    });

    it('↓ and Tab of an input method composing are left to it', () => {
      const { actions } = show(
        goToQuestion('~/D', 1, ['~/Documents']),
        {},
        { common: '~/Do', items: ['~/Documents/'], pending: false },
      );
      const field = screen.getByRole('textbox', { name: 'Folder' });

      field.focus();
      fireEvent.keyDown(field, { isComposing: true, key: 'ArrowDown' });
      fireEvent.keyDown(field, { key: 'Tab', keyCode: 229 });

      expect(actions.setValue).not.toHaveBeenCalled();
      expect(field).toHaveFocus();
    });

    it('Tab without a common start still moves the focus', () => {
      const { actions } = show(goToQuestion('~/d'), {}, { common: null, items: ['~/dev/', '~/Docs/'], pending: false });
      const field = screen.getByRole('textbox', { name: 'Folder' });

      field.focus();
      fireEvent.keyDown(field, { key: 'Tab' });

      expect(actions.setValue).not.toHaveBeenCalled();
      expect(field).not.toHaveFocus();
    });

    it('a click on a completion puts it in the field', () => {
      const { actions } = show(goToQuestion('~/d'), {}, { common: null, items: ['~/dev/'], pending: false });

      fireEvent.click(screen.getByRole('button', { name: '~/dev/' }));

      expect(actions.setValue).toHaveBeenCalledExactlyOnceWith('folder', '~/dev/');
    });

    it('Tab takes the common start and keeps the focus in the field', () => {
      const { actions } = show(
        goToQuestion('~/D'),
        {},
        { common: '~/Do', items: ['~/Documents/', '~/Downloads/'], pending: false },
      );
      const field = screen.getByRole('textbox', { name: 'Folder' });

      field.focus();
      // fireEvent returns false when the key was prevented.
      expect(fireEvent.keyDown(field, { key: 'Tab' })).toBe(false);

      expect(actions.setValue).toHaveBeenCalledExactlyOnceWith('folder', '~/Do');
      expect(field).toHaveFocus();
    });

    it('a click on a suggestion puts it in the field', () => {
      const { actions } = show(maskQuestion('add', '*.txt', 1, ['*.md']));

      fireEvent.click(screen.getByRole('button', { name: '*.md' }));

      expect(actions.setValue).toHaveBeenCalledExactlyOnceWith('mask', '*.md');
    });

    it('a check box is a switch and toggles', () => {
      const { actions } = show(formQuestion());

      fireEvent.click(screen.getByRole('switch', { name: 'Open it after' }));

      expect(actions.setValue).toHaveBeenCalledExactlyOnceWith('open', true);
    });

    it('a secret is a password input that types', () => {
      show(formQuestion(), { values: { password: 'abc' } });

      expect(screen.getByLabelText('Password')).toHaveValue('abc');
    });

    it('draws the refused reasons and the notes', () => {
      show(copyRefusedQuestion(12));

      const [, refused] = screen.getAllByRole('list', { hidden: true });

      expect(within(refused as HTMLElement).getAllByRole('listitem', { hidden: true })).toHaveLength(10);
      expect(within(refused as HTMLElement).getAllByText('The name is too long.')).toHaveLength(10);
      expect(screen.getByText('refused-1.txt')).toBeDefined();
      expect(screen.getByText('and 2 more that cannot be written there')).toBeDefined();
      expect(screen.getByText('3 items already exist there; you will be asked about each')).toBeDefined();
      expect(screen.getByText('4 MB needed, 1 MB free')).toBeDefined();
    });

    it('the program question shows each argument on its own line', () => {
      show(programQuestion());
      const lines = within(screen.getByRole('list', { name: 'Arguments' })).getAllByRole('listitem');

      expect(lines.map((line) => line.textContent)).toEqual(['-n', '/Users/me/a b "c"↵d.txt', '(empty)', 'Hello']);
      expect(lines.map((line) => line.dataset.empty !== undefined)).toEqual([false, false, true, false]);
      expect(screen.getByText('/Users/me/bin/write-args.sh')).toBeInTheDocument();
      expect(screen.getByText('In folder')).toBeInTheDocument();
      expect(screen.getByText('/Users/me')).toBeInTheDocument();
      expect(screen.getByText(/asks again whenever the command changes/u)).toBeInTheDocument();
    });

    it('R runs the program', () => {
      const { actions } = show(programQuestion());

      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'r' });

      expect(actions.answer).toHaveBeenCalledWith('confirm');
    });

    it('the protected item shows its path and why', () => {
      show(protectedQuestion('read-only'));

      expect(screen.getByText('/Users/me/notes.txt')).toBeInTheDocument();
      expect(screen.getByRole('dialog')).toHaveAccessibleDescription(
        'The item is read-only. Replacing it removes the old read-only item.',
      );
    });

    it('a locked item asks with Yes and No, No the default, and a lock before its title', () => {
      show(protectedQuestion('locked'));
      const title = screen.getByRole('heading', { name: '“notes.txt” is locked. Replace it anyway?' });
      const yes = screen.getByRole('button', { name: /^Yes, replace/u });
      const no = screen.getByRole('button', { name: /^No/u });

      // eslint-disable-next-line testing-library/no-node-access -- an icon is a hidden svg with no role
      expect(title.querySelector('svg')).not.toBeNull();
      expect(yes).toHaveAttribute('data-variant', 'danger');
      expect(no).toHaveAttribute('data-default');
      expect(no).toHaveFocus();
    });
  });
});
