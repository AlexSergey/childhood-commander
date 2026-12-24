import { createEvent, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { QuestionView } from '../../ipc/bindings.generated';
import type { Completions } from '../../logic/models';
import type { QuestionActions, QuestionLocal } from '../../logic/question-model';

import { I18nProvider } from '../../i18n';
import { plainKit } from '../../test/plain-kit';
import { modelOf, questionWords, recordedActions } from '../../test/question-models';
import {
  addressQuestion,
  conflictQuestion,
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

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

beforeEach(() => {
  // happy-dom has no modal dialog: showModal opens it and focuses its first control, as a browser does.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
    within(this).getAllByRole('button', { hidden: true })[0]?.focus();
  };
});

/** When the question of a test is drawn, in the time of the events. */
const DRAWN = 1_000;

/** Draws the question of an address at `DRAWN`; what it answers, and `again`, which draws the next one at a time. */
const askAt = (
  Kit: (typeof KITS)[number][1],
): { readonly actions: QuestionActions; readonly again: (time: number) => void } => {
  const now = vi.spyOn(performance, 'now').mockReturnValue(DRAWN);
  const actions = recordedActions();
  const drawnAs = (id: number): React.ReactElement => (
    <I18nProvider core={questionWords} locale="en">
      <Kit question={modelOf(addressQuestion('https://ok.example', null, id), {}, actions)} />
    </I18nProvider>
  );
  const { rerender } = render(drawnAs(1));

  return {
    actions,
    again: (time): void => {
      now.mockReturnValue(time);
      rerender(drawnAs(2));
    },
  };
};

const fireAt = (button: HTMLElement, time: number, event: Event): void => {
  Object.defineProperty(event, 'timeStamp', { value: time });
  fireEvent(button, event);
};

/** A press that begins at `time`; `detail` is which one of a row it is. */
const pressAt = (name: string, time: number, detail = 1): void => {
  const button = screen.getByRole('button', { name });

  fireAt(button, time, createEvent.mouseDown(button, { detail }));
  fireAt(button, time + 90, createEvent.click(button, { detail }));
};

/** Enter on a button, whose click the browser makes unless the key was taken. */
const enterAt = (name: string, time: number, repeat = false): void => {
  const button = screen.getByRole('button', { name });
  const key = createEvent.keyDown(button, { key: 'Enter', repeat });

  fireAt(button, time, key);
  if (!key.defaultPrevented) {
    fireAt(button, time, createEvent.click(button, { detail: 0 }));
  }
};

/** Has what scrolls say that it is `height` high in a place of 100. */
const withHeight = (height: number): void => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      private readonly told: () => void;

      constructor(told: () => void) {
        this.told = told;
      }

      disconnect(): void {
        // Nothing is kept.
      }

      observe(): void {
        this.told();
      }
    },
  );
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(100);
  vi.spyOn(HTMLElement.prototype, 'scrollHeight', 'get').mockReturnValue(height);
};

/** An address with markup, two spaces, a very long path and headers. */
const ADDRESS = `https://xn--e1afmkfd.example/<b>a</b>  b/${'long/'.repeat(300)}?q=<img src=x>&amp;#end`;

const KITS = [
  ['modern', Question],
  ['plain', plainKit.Question],
] as const;

const showIn = (Kit: (typeof KITS)[number][1], view: QuestionView): void => {
  render(
    <I18nProvider core={questionWords} locale="en">
      <Kit question={modelOf(view)} />
    </I18nProvider>,
  );
};

describe('Question (modern)', () => {
  describe('negative cases', () => {
    it.each(KITS)('%s: an address is drawn whole, once and as text', (_, Kit) => {
      showIn(Kit, addressQuestion(ADDRESS));
      const dialog = screen.getByRole('dialog', { name: 'Open in your browser?' });
      // Its own text and no part of it an element's, with every space of it.
      const drawn = within(dialog).getByText(ADDRESS, { normalizer: (words) => words });

      expect(drawn).toHaveAttribute('dir', 'ltr');
      expect(within(dialog).queryByRole('link')).toBeNull();
      expect(within(dialog).queryByRole('img')).toBeNull();
      expect(within(dialog).getAllByText(/xn--e1afmkfd/u)).toHaveLength(1);
      expect(dialog).toHaveAccessibleDescription(expect.stringContaining('xn--e1afmkfd.example'));
    });

    it.each(KITS)('%s: Open takes no press that comes just after the question', (_, Kit) => {
      const { actions } = askAt(Kit);

      pressAt('Open', DRAWN + 80);
      pressAt('Open', DRAWN + 499);
      enterAt('Open', DRAWN + 499);

      expect(actions.answer).not.toHaveBeenCalled();
    });

    it.each(KITS)('%s: Open takes no second press of a double one, however late', (_, Kit) => {
      const { actions } = askAt(Kit);

      pressAt('Open', DRAWN + 5_000, 2);

      expect(actions.answer).not.toHaveBeenCalled();
    });

    it.each(KITS)('%s: Open takes no press that began elsewhere, and no held key', (_, Kit) => {
      const { actions } = askAt(Kit);
      const open = screen.getByRole('button', { name: 'Open' });

      fireAt(open, DRAWN + 5_000, createEvent.click(open, { detail: 1 }));
      enterAt('Open', DRAWN + 5_000, true);

      expect(actions.answer).not.toHaveBeenCalled();
    });

    it.each(KITS)('%s: the next question has a time of its own', (_, Kit) => {
      const { actions, again } = askAt(Kit);
      again(DRAWN + 5_000);

      pressAt('Open', DRAWN + 5_100);
      expect(actions.answer).not.toHaveBeenCalled();
      pressAt('Open', DRAWN + 5_500);

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('confirm');
    });

    it.each(
      KITS.flatMap(([kit, Kit]) =>
        (
          [
            ['Replace', conflictQuestion()],
            ['Yes, replace', protectedQuestion('locked')],
            ['Delete', permanentQuestion()],
            ['Run', programQuestion()],
          ] as const
        ).map(([name, view]) => [kit, name, Kit, view] as const),
      ),
    )('%s: %s takes no second press of a double one, and the next press at once', (_, name, Kit, view) => {
      const actions = recordedActions();
      render(
        <I18nProvider core={questionWords} locale="en">
          <Kit question={modelOf(view, {}, actions)} />
        </I18nProvider>,
      );
      // The letter of an answer is drawn after its words.
      const button = screen.getByRole('button', { name: new RegExp(`^${name}[A-Z]?$`, 'u') });

      fireEvent.click(button, { detail: 2 });
      fireEvent.click(button, { detail: 3 });
      expect(actions.answer).not.toHaveBeenCalled();
      fireEvent.click(button, { detail: 1 });
      expect(actions.answer).toHaveBeenCalledTimes(1);
      // A key's click, and VoiceOver's.
      fireEvent.click(button, { detail: 0 });

      expect(actions.answer).toHaveBeenCalledTimes(2);
    });

    it.each(KITS)('%s: a key held as the window lost the focus stops no later press of Open', (_, Kit) => {
      const { actions } = askAt(Kit);
      const open = screen.getByRole('button', { name: 'Open' });

      enterAt('Open', DRAWN + 1_000, true);
      // Its key-up went to another window.
      fireEvent.blur(open);
      fireAt(open, DRAWN + 2_000, createEvent.click(open, { detail: 0 }));

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('confirm');
    });

    it('an address that fits is no stop of Tab, and no other question is one', () => {
      withHeight(100);
      show(addressQuestion('https://ok.example'));
      expect(screen.queryByRole('group', { name: 'Address' })).toBeNull();
      expect(screen.queryByText('The address goes on below.')).toBeNull();
      withHeight(900);
      show(trashQuestion(['notes.txt'], 2));

      expect(screen.queryByRole('group', { name: 'Address' })).toBeNull();
    });

    it('a scroll that stops a pixel short of the end says nothing of what is below', () => {
      withHeight(900);
      show(addressQuestion('https://ok.example'));
      const part = screen.getByRole('group', { name: 'Address' });
      const below = screen.getByText('The address goes on below.');

      part.scrollTop = 798;
      fireEvent.scroll(part);
      expect(below).not.toHaveAttribute('data-end');
      part.scrollTop = 799;
      fireEvent.scroll(part);

      expect(below).toHaveAttribute('data-end');
    });

    it('Open is not the default and has no letter, and Enter cancels', () => {
      const { actions } = show(addressQuestion('https://ok.example'));

      expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
      expect(screen.getByRole('button', { name: 'Open' })).not.toHaveAttribute('data-default');
      expect(screen.getByRole('button', { name: 'Open' })).not.toHaveAttribute('aria-keyshortcuts');
      for (const key of ['o', 'O', 'y', 'Y']) {
        fireEvent.keyDown(screen.getByRole('dialog'), { key });
      }
      expect(actions.answer).not.toHaveBeenCalled();
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Enter' });

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('cancel');
    });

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
    it.each(KITS)('%s: a second press of a double one answers what destroys nothing', (_, Kit) => {
      const actions = recordedActions();
      render(
        <I18nProvider core={questionWords} locale="en">
          <Kit question={modelOf(conflictQuestion(), {}, actions)} />
        </I18nProvider>,
      );

      fireEvent.click(screen.getByRole('button', { name: /^SkipS?$/u }), { detail: 2 });

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('skip');
    });

    it.each(KITS)('%s: Open answers to a press once the question was there for a while', (_, Kit) => {
      const { actions } = askAt(Kit);

      pressAt('Open', DRAWN + 500);

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('confirm');
    });

    it.each(KITS)('%s: Open answers to a key, and to a press that is no pointer', (_, Kit) => {
      const { actions } = askAt(Kit);
      const open = screen.getByRole('button', { name: 'Open' });

      enterAt('Open', DRAWN + 500);
      expect(actions.answer).toHaveBeenCalledTimes(1);
      // As VoiceOver presses.
      fireAt(open, DRAWN + 900, createEvent.click(open, { detail: 0 }));

      expect(actions.answer).toHaveBeenCalledTimes(2);
    });

    it.each(KITS)('%s: a press or a held Enter that came to nothing stops no later one', (_, Kit) => {
      const { actions } = askAt(Kit);
      const open = screen.getByRole('button', { name: 'Open' });

      fireAt(open, DRAWN + 100, createEvent.mouseDown(open, { detail: 1 }));
      fireAt(open, DRAWN + 900, createEvent.click(open, { detail: 0 }));
      expect(actions.answer).toHaveBeenCalledTimes(1);
      enterAt('Open', DRAWN + 1_000, true);
      fireAt(open, DRAWN + 1_100, createEvent.keyUp(open, { key: 'Enter' }));
      fireAt(open, DRAWN + 1_200, createEvent.click(open, { detail: 0 }));

      expect(actions.answer).toHaveBeenCalledTimes(2);
    });

    it('a long address is a stop of Tab: its host stays beside it, and Enter there cancels', () => {
      withHeight(900);
      const { actions } = show(addressQuestion('https://\u0430pple.example/', 'xn--pple-43d.example'));
      const part = screen.getByRole('group', { name: 'Address' });

      expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
      expect(part).toHaveAttribute('tabindex', '0');
      expect(within(part).getByText('https://\u0430pple.example/')).toBeInTheDocument();
      expect(within(part).queryByText(/xn--pple/u)).toBeNull();
      expect(fireEvent.keyDown(part, { key: 'PageDown' })).toBe(true);
      expect(fireEvent.keyDown(part, { key: ' ' })).toBe(true);
      expect(actions.answer).not.toHaveBeenCalled();
      fireEvent.keyDown(part, { key: 'Enter' });

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('cancel');
    });

    it('a long address says that it goes on below until its end is in view, and is not announced', () => {
      withHeight(900);
      show(addressQuestion('https://ok.example'));
      const part = screen.getByRole('group', { name: 'Address' });
      const below = screen.getByText('The address goes on below.');

      expect(part).toHaveAccessibleDescription('The address goes on below.');
      expect(part).not.toContainElement(below);
      expect(below).not.toHaveAttribute('aria-live');
      expect(below).not.toHaveAttribute('role');

      part.scrollTop = 800;
      fireEvent.scroll(part);
      expect(part).not.toHaveAttribute('aria-describedby');
      expect(below).toHaveAttribute('data-end');

      part.scrollTop = 700;
      fireEvent.scroll(part);
      expect(below).not.toHaveAttribute('data-end');
    });

    it('Tab goes to a long address and on to the answers', () => {
      withHeight(900);
      show(addressQuestion('https://ok.example'));
      const [close, part, open, cancel] = [
        screen.getByRole('button', { name: 'Close' }),
        screen.getByRole('group', { name: 'Address' }),
        screen.getByRole('button', { name: 'Open' }),
        screen.getByRole('button', { name: 'Cancel' }),
      ];

      for (const next of [close, part, open, cancel]) {
        fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Tab' });
        expect(next).toHaveFocus();
      }
    });

    it('the hosts of a mail are in what scrolls', () => {
      withHeight(900);
      show(addressQuestion('mailto:a@\u044F.\u0440\u0444', 'xn--41a.xn--p1ai'));

      const part = screen.getByRole('group', { name: 'Address' });

      expect(within(part).getByText(/xn--41a/u)).toBeInTheDocument();
    });

    it.each(KITS)('%s: Cancel always answers', (_, Kit) => {
      const { actions } = askAt(Kit);

      pressAt('Cancel', DRAWN, 2);

      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('cancel');
    });

    it.each(KITS)('%s: a host that is not ASCII is said in ASCII too', (_, Kit) => {
      showIn(Kit, addressQuestion('https://\u0430pple.example/', 'xn--pple-43d.example'));
      const dialog = screen.getByRole('alertdialog', { name: 'Open in your browser?' });

      expect(within(dialog).getByText('https://\u0430pple.example/')).toBeInTheDocument();
      expect(within(dialog).getByText(/In ASCII letters it goes to: xn--pple-43d\.example/u)).toBeInTheDocument();
      expect(dialog).toHaveAccessibleDescription(expect.stringContaining('xn--pple-43d.example'));
    });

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
