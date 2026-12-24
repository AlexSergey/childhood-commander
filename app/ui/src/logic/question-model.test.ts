import { describe, expect, it } from 'vitest';

import type { FieldViewKind, QuestionView } from '../ipc/bindings.generated';
import type { QuestionModel } from './models';

import { recordedActions as actionsOf, localOf, modelOf } from '../test/question-models';
import {
  addressQuestion,
  conflictQuestion,
  conflictVariants,
  copyQuestion,
  copyRefusedQuestion,
  errorQuestion,
  formQuestion,
  goToQuestion,
  maskQuestion,
  notedNameQuestion,
  oneFileQuestion,
  permanentQuestion,
  programQuestion,
  protectedQuestion,
  trashQuestion,
} from '../test/questions';
import { fieldAnswers } from './question-model';

const names = (count: number): readonly string[] => Array.from({ length: count }, (_, index) => `item-${index}.txt`);

const withText = (view: QuestionView, kind: FieldViewKind): QuestionView => ({
  ...view,
  fields: view.fields.map((field) => (field.id === 'name' ? { ...field, kind } : field)),
});

/** Presses `key` in an element made by `target`, held when `repeat`; whether the browser was kept from it. */
const pressOn = (
  model: QuestionModel,
  key: string,
  repeat: boolean,
  target: HTMLElement = document.createElement('div'),
): boolean => {
  const event = new KeyboardEvent('keydown', { cancelable: true, key, repeat });
  target.addEventListener('keydown', model.onKeyDown, { once: true });
  target.dispatchEvent(event);

  return event.defaultPrevented;
};

/** The questions of a run and the keys that answer each without a button. */
const HELD: readonly (readonly [string, QuestionView, readonly string[]])[] = [
  ['a conflict', conflictQuestion(), ['r', 'R', 'k', 's', 'Enter', 'Escape']],
  ['an error', errorQuestion(true), ['r', 's', 'Enter', 'Escape']],
  ['a locked item', protectedQuestion('locked'), ['y', 'n', 'Enter', 'Escape']],
  ['the Trash', trashQuestion(['a.txt']), ['t', 'Enter', 'Escape']],
  ['a permanent delete', permanentQuestion(), ['d', 'Enter', 'Escape']],
  ['a program', programQuestion(), ['r', 'Enter', 'Escape']],
];

describe('questionModel', () => {
  describe('negative cases', () => {
    it.each(HELD)('a held key answers nothing of %s, and a fresh press of it answers once', (_, view, keys) => {
      for (const key of keys) {
        const actions = actionsOf();
        const model = modelOf(view, {}, actions);

        expect(pressOn(model, key, true)).toBe(true);
        expect(pressOn(model, key, true)).toBe(true);
        expect(actions.answer).not.toHaveBeenCalled();
        // No key-up came between: nothing is kept of the held key.
        expect(pressOn(model, key, false)).toBe(true);
        expect(actions.answer).toHaveBeenCalledTimes(1);
      }
    });

    it('a held Enter or Space never presses the focused button of any question', () => {
      for (const [, view] of HELD) {
        const actions = actionsOf();
        const model = modelOf(view, {}, actions);

        for (const key of ['Enter', ' ']) {
          expect(pressOn(model, key, true, document.createElement('button'))).toBe(true);
          // A fresh one is the button's own.
          expect(pressOn(model, key, false, document.createElement('button'))).toBe(false);
        }
        expect(actions.answer).not.toHaveBeenCalled();
      }
    });

    it('a held letter turns no "for all", and a held Enter or Space no check box', () => {
      const actions = actionsOf();
      const model = modelOf(conflictQuestion(), {}, actions);
      const box = Object.assign(document.createElement('input'), { type: 'checkbox' });

      expect(pressOn(model, 'a', true)).toBe(true);
      expect(pressOn(model, 'Enter', true, box)).toBe(true);
      expect(pressOn(model, ' ', true, box)).toBe(true);

      expect(box.checked).toBe(false);
      expect(actions.toggleForAll).not.toHaveBeenCalled();
    });

    it('a held Enter in a text field answers nothing', () => {
      const actions = actionsOf();

      expect(pressOn(modelOf(formQuestion(), {}, actions), 'Enter', true, document.createElement('input'))).toBe(true);
      expect(actions.answer).not.toHaveBeenCalled();
    });

    it('a key held since before the question of an address answers nothing', () => {
      const actions = actionsOf();
      const model = modelOf(addressQuestion('https://ok.example'), {}, actions);

      for (const key of ['Enter', ' ', 'Escape']) {
        expect(pressOn(model, key, true, document.createElement('button'))).toBe(true);
      }
      expect(actions.answer).not.toHaveBeenCalled();

      pressOn(model, 'Enter', false);
      expect(actions.answer).toHaveBeenCalledExactlyOnceWith('cancel');
    });

    it('a secret field starts empty and its value is never in the view', () => {
      const view = formQuestion();
      const model = modelOf(view);
      const secret = model.fields.find((field) => field.id === 'password');

      expect(secret).toMatchObject({ kind: 'secret', value: '' });
      expect(view.fields.find((field) => field.id === 'password')?.kind).toEqual({ kind: 'secret' });
    });

    it('an empty argument is marked and named by the dictionary, never a blank line', () => {
      const body = modelOf(programQuestion()).body;

      expect(body.kind === 'program' ? body.args[2] : null).toEqual({ empty: true, text: '(empty)' });
    });

    it('Cancel sends no value', () => {
      const view = formQuestion();

      expect(fieldAnswers(view, localOf(view, { values: { name: 'albums', password: 'hunter2' } }), 'cancel')).toEqual(
        [],
      );
    });

    it('no more line when the core sends none', () => {
      const model = modelOf(trashQuestion(names(10)));

      expect(model.body).toMatchObject({ kind: 'delete', more: null });
      expect(model.body.kind === 'delete' ? model.body.names : []).toHaveLength(10);
    });

    it('a transfer without refusals has none', () => {
      expect(modelOf(copyQuestion()).body).toMatchObject({ moreRefused: null, notes: [], refused: [] });
    });

    it('no "for all" when the core offers none', () => {
      expect(modelOf(trashQuestion(['a'])).forAll).toBeNull();
      expect(modelOf(errorQuestion(true)).forAll).toBeNull();
    });

    it('an unknown size and date say so in words', () => {
      const { body } = modelOf(conflictVariants.dateUnknown());

      expect(body).toMatchObject({
        existing: { modified: 'Date unknown', size: 'Size unknown' },
        incoming: { modified: 'Date unknown' },
      });
    });

    it('the same date marks neither item newer', () => {
      const { body } = modelOf(conflictQuestion({ newer: 'same' }));

      expect(body).toMatchObject({ existing: { newer: false }, incoming: { newer: false } });
    });

    it('no date marks neither item newer', () => {
      const { body } = modelOf(conflictQuestion({ newer: null }));

      expect(body).toMatchObject({ existing: { newer: false }, incoming: { newer: false } });
    });
  });

  describe('positive cases', () => {
    it('a held key types in a text field, and scrolls and moves as before', () => {
      const actions = actionsOf();
      const model = modelOf(formQuestion(), {}, actions);

      for (const key of ['r', ' ', 'Backspace', 'ArrowLeft']) {
        expect(pressOn(model, key, true, document.createElement('input'))).toBe(false);
      }
      for (const key of [' ', 'ArrowDown', 'PageDown']) {
        expect(pressOn(model, key, true)).toBe(false);
      }
      expect(actions.answer).not.toHaveBeenCalled();
    });

    it('only the question of an address is guarded', () => {
      expect(modelOf(addressQuestion('https://ok.example')).guarded).toBe(true);
      for (const view of [trashQuestion(['a.txt']), permanentQuestion(), programQuestion(), formQuestion()]) {
        expect(modelOf(view).guarded).toBe(false);
      }
    });

    it('the incoming newer item is marked', () => {
      const { body } = modelOf(conflictVariants.incomingNewer());

      expect(body).toMatchObject({ existing: { newer: false }, incoming: { newer: true } });
    });

    it("a folder against a file keeps each item's kind", () => {
      const { body } = modelOf(conflictVariants.kindDiffers());

      expect(body).toMatchObject({ existing: { kind: 'folder' }, incoming: { kind: 'file' } });
    });

    it("a protected item's reason is its message", () => {
      for (const [why, words] of [
        ['locked', 'The item is locked against changes. Replacing it removes the old item with its lock.'],
        ['not-owner', "Another user's item is never changed; it can only be skipped."],
        ['read-only', 'The item is read-only. Replacing it removes the old read-only item.'],
      ] as const) {
        const model = modelOf(protectedQuestion(why));

        expect(model.message).toBe(words);
        expect(model.body).toEqual({ item: '/Users/me/notes.txt', kind: 'protected', why });
      }
    });

    it('a Cancel shown close-only is no answer button', () => {
      for (const why of ['locked', 'read-only'] as const) {
        expect(modelOf(protectedQuestion(why)).answers.map((answer) => answer.key)).toEqual(['replace', 'skip']);
      }
    });

    it("another user's item keeps its Cancel button and offers no Replace", () => {
      expect(modelOf(protectedQuestion('not-owner')).answers.map((answer) => answer.key)).toEqual(['skip', 'cancel']);
    });

    it('Escape still cancels when Cancel is close-only', () => {
      const actions = actionsOf();
      const model = modelOf(protectedQuestion('locked'), {}, actions);

      model.onKeyDown(new KeyboardEvent('keydown', { key: 'Escape' }));
      model.cancel();

      expect(actions.answer).toHaveBeenNthCalledWith(1, 'cancel');
      expect(actions.answer).toHaveBeenNthCalledWith(2, 'cancel');
    });

    it('texts and letters are resolved', () => {
      const model = modelOf(trashQuestion(['notes.txt', 'photo.png']));

      expect(model.title).toBe('Move 2 items to the Trash?');
      expect(model.danger).toBeNull();
      expect(
        model.answers.map(({ default: isDefault, key, label, letter, tone }) => ({
          isDefault,
          key,
          label,
          letter,
          tone,
        })),
      ).toEqual([
        { isDefault: true, key: 'confirm', label: 'Move to the Trash', letter: 'T', tone: 'normal' },
        { isDefault: false, key: 'cancel', label: 'Cancel', letter: null, tone: 'normal' },
      ]);
    });

    it('the permanent delete has its danger and Cancel as its default', () => {
      const model = modelOf(permanentQuestion());

      expect(model.danger).toBe('This cannot be undone.');
      expect(model.answers.filter((answer) => answer.default).map((answer) => answer.key)).toEqual(['cancel']);
      expect(model.answers.find((answer) => answer.key === 'confirm')).toMatchObject({ letter: 'D', tone: 'danger' });
    });

    it("the more line is the core's text", () => {
      const view = trashQuestion(names(42));
      const model = modelOf({
        ...view,
        body: view.body.kind === 'delete' ? { ...view.body, count: 7, names: ['only.txt'] } : view.body,
      });

      expect(model.body).toEqual({
        kind: 'delete',
        mode: 'trash',
        more: 'and 32 more',
        names: ['only.txt'],
        notes: [],
      });
      expect(modelOf(copyQuestion()).body).toEqual({
        kind: 'transfer',
        more: null,
        moreRefused: null,
        names: ['notes.txt', 'photo.png'],
        notes: [],
        refused: [],
      });
    });

    it('resolves the notes of a delete', () => {
      expect(modelOf(oneFileQuestion()).body).toMatchObject({
        kind: 'delete',
        notes: ['“a.jpg” and “A.JPG” may be one file on My phone: deleting or moving one may take both.'],
      });
    });

    it('resolves the notes above the fields', () => {
      expect(modelOf(notedNameQuestion()).body).toEqual({
        kind: 'notes',
        notes: ['My phone keeps the name and the content of files, not their dates or other marks.'],
      });
    });

    it('resolves the refused reasons, the rest and the notes', () => {
      const { body } = modelOf(copyRefusedQuestion(12));

      expect(body).toMatchObject({
        moreRefused: 'and 2 more that cannot be written there',
        notes: ['3 items already exist there; you will be asked about each', '4 MB needed, 1 MB free'],
      });
      expect(body.kind === 'transfer' ? body.refused : []).toHaveLength(10);
      expect(body.kind === 'transfer' ? body.refused[0] : null).toEqual({
        name: 'refused-1.txt',
        reason: 'The name is too long.',
      });
    });

    it('the size line is the message', () => {
      expect(modelOf(trashQuestion(['a'])).message).toBe('2.05 MB in all');
      expect(modelOf(protectedQuestion('locked')).message).toBe(
        'The item is locked against changes. Replacing it removes the old item with its lock.',
      );
      expect(modelOf(conflictQuestion()).message).toBeNull();
    });

    it("copies a text field's suggestions", () => {
      const view = maskQuestion('add', '*.txt', 1, ['*.md', '*.jpg']);

      expect(modelOf(view).fields[0]).toMatchObject({ kind: 'text', suggestions: ['*.md', '*.jpg'] });
    });

    it('a text field that does not complete has no completions and no Tab', () => {
      expect(modelOf(maskQuestion('add', '*.txt')).fields[0]).toMatchObject({ complete: null, completions: [] });
    });

    it('a completing field without a common start has no Tab', () => {
      const model = modelOf(goToQuestion('~/d'), {}, actionsOf(), {
        common: null,
        items: ['~/dev/', '~/Docs/'],
        pending: false,
      });

      expect(model.fields[0]).toMatchObject({ complete: null, completions: ['~/dev/', '~/Docs/'] });
    });

    it('Tab sets the field to the common start', () => {
      const actions = actionsOf();
      const model = modelOf(goToQuestion('~/D'), {}, actions, {
        common: '~/Do',
        items: ['~/Documents/'],
        pending: false,
      });
      const field = model.fields[0];

      if (field?.kind !== 'text') {
        throw new Error('a text field');
      }
      field.complete?.();

      expect(actions.setValue).toHaveBeenCalledExactlyOnceWith('folder', '~/Do');
    });

    it("a text field takes the core's selection", () => {
      const view = withText(formQuestion(), {
        completes: false,
        kind: 'text',
        placeholder: null,
        selection: { end: 5, start: 0 },
        suggestions: [],
        value: 'notes.txt',
      });
      const text = modelOf(view).fields[0];

      expect(text).toMatchObject({ kind: 'text', selection: [0, 5], value: 'notes.txt' });
    });

    it('the "for all" box takes the core\'s label and letter', () => {
      const actions = actionsOf();
      const model = modelOf(conflictQuestion(), { forAll: true }, actions);

      expect(model.forAll).toMatchObject({ label: 'Do the same for the remaining items', letter: 'A', on: true });
      model.forAll?.toggle();

      expect(actions.toggleForAll).toHaveBeenCalledOnce();
    });

    it('field answers carry every field', () => {
      const view = formQuestion();

      expect(
        fieldAnswers(
          view,
          localOf(view, { values: { kind: 'file', name: 'albums', open: true, password: 'x' } }),
          'confirm',
        ),
      ).toEqual([
        { field: 'name', value: { kind: 'text', value: 'albums' } },
        { field: 'kind', value: { kind: 'choice', value: 'file' } },
        { field: 'password', value: { kind: 'secret', value: 'x' } },
        { field: 'open', value: { kind: 'check', value: true } },
      ]);
    });

    it("a local problem wins over the view's", () => {
      const view: QuestionView = {
        ...formQuestion(),
        problems: [
          { field: 'name', text: { args: {}, key: 'core.question.delete.danger' } },
          { field: 'kind', text: { args: {}, key: 'core.answer.skip.label' } },
        ],
      };
      const model = modelOf(view, {
        problems: [{ field: 'name', text: { args: {}, key: 'core.answer.retry.label' } }],
      });

      expect(model.fields.map((field) => field.problem)).toEqual(['Retry', 'Skip', null, null]);
    });

    it('an error and a protected item carry their item and reason', () => {
      expect(modelOf(errorQuestion(false)).body).toEqual({
        item: '/Users/me/notes.txt',
        kind: 'error',
        reason: 'You may not open that folder.',
      });
      expect(modelOf(protectedQuestion('read-only')).body).toEqual({
        item: '/Users/me/notes.txt',
        kind: 'protected',
        why: 'read-only',
      });
    });

    it('the program body lists the program, its arguments and the folder', () => {
      expect(modelOf(programQuestion()).body).toEqual({
        args: [
          { empty: false, text: '-n' },
          { empty: false, text: '/Users/me/a b "c"↵d.txt' },
          { empty: true, text: '(empty)' },
          { empty: false, text: 'Hello' },
        ],
        folder: '/Users/me',
        kind: 'program',
        name: 'Write args',
        note: 'The app cannot see what the program changes. It asks again whenever the command changes.',
        program: '/Users/me/bin/write-args.sh',
      });
    });

    it('an answer and cancel go through the actions', () => {
      const actions = actionsOf();
      const model = modelOf(trashQuestion(['a']), {}, actions);

      model.answers[0]?.choose();
      model.cancel();

      expect(actions.answer).toHaveBeenNthCalledWith(1, 'confirm');
      expect(actions.answer).toHaveBeenNthCalledWith(2, 'cancel');
    });
  });
});
