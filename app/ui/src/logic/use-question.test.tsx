import type { ReactElement, ReactNode } from 'react';

import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { QuestionView } from '../ipc/bindings.generated';
import type { FieldModel, QuestionModel } from './models';

import { I18nProvider } from '../i18n';
import { calls, mockCore, refuse } from '../ipc/mock';
import { send } from '../state/connect';
import { CoreContext, type CoreStore } from '../state/store';
import { storeWith } from '../test/core-wrapper';
import { dictionary, snapshot, viewerView } from '../test/fixtures';
import { conflictQuestion, formQuestion, questionDictionary, trashQuestion } from '../test/questions';
import { useQuestion } from './use-question';

const NAME_TAKEN = { field: 'name', text: { args: {}, key: 'core.field.problem.taken' } };

type Asked = {
  readonly model: () => QuestionModel;
  readonly result: { readonly current: null | QuestionModel };
  readonly store: CoreStore;
};

const asked = (question: null | QuestionView, open: Partial<typeof snapshot> = {}): Asked => {
  const store = storeWith({ ...snapshot, ...open, question });
  // The question's words, so its letters resolve as the core's dictionary writes them.
  const wrapper = ({ children }: { readonly children: ReactNode }): ReactElement => (
    <CoreContext value={store}>
      <I18nProvider core={{ ...dictionary, ...questionDictionary }} locale="en">
        {children}
      </I18nProvider>
    </CoreContext>
  );
  const { result } = renderHook(() => useQuestion(), { wrapper });

  return {
    model: (): QuestionModel => {
      if (result.current === null) {
        throw new Error('no question is shown');
      }

      return result.current;
    },
    result,
    store,
  };
};

const key = (name: string): KeyboardEvent => new KeyboardEvent('keydown', { cancelable: true, key: name });

/** A key goes down where the question's dialog is: whether what lies under hears of it, and whether it was prevented. */
const pressOver = (model: null | QuestionModel, init: KeyboardEventInit): { heard: boolean; prevented: boolean } => {
  const event = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init });
  const dialog = document.createElement('div');
  let heard = false;
  const hear = (): void => {
    heard = true;
  };

  document.body.append(dialog);
  if (model !== null) {
    dialog.addEventListener('keydown', model.onKeyDown);
  }
  window.addEventListener('keydown', hear);
  act(() => {
    dialog.dispatchEvent(event);
  });
  window.removeEventListener('keydown', hear);
  dialog.remove();

  return { heard, prevented: event.defaultPrevented };
};

const R = { code: 'KeyR', key: 'r' };

/** A question answered by R, which closed it and is held on. */
const answeredByR = (open: Partial<typeof snapshot> = {}): Asked => {
  mockCore({ answerQuestion: () => null });
  const shown = asked(conflictQuestion(), open);
  pressOver(shown.model(), R);
  act(() => {
    shown.store.dispatch({ question: 1, type: 'question-closed' });
  });
  expect(shown.result.current).toBeNull();

  return shown;
};

const NOTHING = { heard: false, prevented: true };
const FREE = { heard: true, prevented: false };

const answers = (): readonly unknown[] =>
  calls()
    .filter((call) => call.command === 'answer_question')
    .map((call) => call.args);

const field = (model: QuestionModel, id: string): FieldModel => {
  const found = model.fields.find((candidate) => candidate.id === id);

  if (found === undefined) {
    throw new Error(`no field ${id}`);
  }

  return found;
};

const typeName = (model: QuestionModel, value: string): void => {
  const name = field(model, 'name');

  if (name.kind !== 'text') {
    throw new Error('name is not a text field');
  }
  act(() => {
    name.change(value);
  });
};

// An answer that waits until the test lets it settle.
const held = (): { readonly answer: () => Promise<null>; readonly settle: () => void } => {
  let settle = (): void => undefined;
  const promise = new Promise<null>((resolve) => {
    settle = (): void => {
      resolve(null);
    };
  });

  return { answer: () => promise, settle: () => settle() };
};

// Lets a held answer settle and waits past the hook's handling of it: the store's `command-done`, then one more turn.
const settleAndWait = async (store: CoreStore, settle: () => void): Promise<void> => {
  await act(async () => {
    const done = new Promise<void>((resolve) => {
      const stop = store.subscribe(() => {
        stop();
        resolve();
      });
    });

    settle();
    await done;
    await Promise.resolve();
  });
};

describe('useQuestion', () => {
  describe('negative cases', () => {
    it('the repeats of the key that answered reach nothing until it is released', () => {
      answeredByR();

      expect(pressOver(null, { ...R, repeat: true })).toEqual(NOTHING);
      expect(pressOver(null, { ...R, metaKey: true, repeat: true })).toEqual(NOTHING);
      window.dispatchEvent(new KeyboardEvent('keyup', R));

      expect(pressOver(null, R)).toEqual(FREE);
      expect(pressOver(null, { ...R, repeat: true })).toEqual(FREE);
    });

    it('nor do they reach the viewer the question lay over', () => {
      answeredByR({ viewer: viewerView });

      expect(pressOver(null, { ...R, repeat: true })).toEqual(NOTHING);
    });

    it('a key whose key-up was lost is free after a blur of the window, and by its next press', () => {
      answeredByR();

      window.dispatchEvent(new Event('blur'));
      expect(pressOver(null, { ...R, repeat: true })).toEqual(FREE);

      answeredByR();

      expect(pressOver(null, R)).toEqual(FREE);
      expect(pressOver(null, { ...R, repeat: true })).toEqual(FREE);
    });

    it('a key that the question does not take goes on by its repeats', () => {
      const { model } = asked(conflictQuestion());

      expect(pressOver(model(), { code: 'ArrowDown', key: 'ArrowDown' })).toEqual(FREE);
      expect(pressOver(model(), { code: 'ArrowDown', key: 'ArrowDown', repeat: true })).toEqual(FREE);
    });

    it('no question is null', () => {
      expect(asked(null).result.current).toBeNull();
    });

    it('a second answer while pending sends nothing', () => {
      const reply = held();
      mockCore({ answerQuestion: reply.answer });
      const { model } = asked(trashQuestion(['a']));

      act(() => {
        model().answers[0]?.choose();
        model().answers[0]?.choose();
        model().onKeyDown(key('Enter'));
      });
      act(() => {
        model().onKeyDown(key('Enter'));
        model().cancel();
      });

      expect(answers()).toHaveLength(1);
    });

    it('a second Enter between a sent answer and its close sends nothing', async () => {
      const reply = held();
      mockCore({ answerQuestion: reply.answer });
      const { model, result, store } = asked(trashQuestion(['a']));

      act(() => {
        model().onKeyDown(key('Enter'));
      });
      await settleAndWait(store, reply.settle);

      expect(model().pending).toBe(true);
      act(() => {
        model().onKeyDown(key('Enter'));
        model().answers[0]?.choose();
      });
      expect(answers()).toHaveLength(1);
      expect(store.getState().notice).toBeNull();
      act(() => {
        store.dispatch({ question: 1, type: 'question-closed' });
      });
      expect(result.current).toBeNull();
    });

    it('an answer refused while another command succeeds leaves the dialog usable', async () => {
      mockCore({ answerQuestion: () => refuse('invalid-fields', undefined, [NAME_TAKEN]) });
      const { model, store } = asked(formQuestion());
      // Another command, sent as the refusal lands, succeeds in the same tick and clears the store's last refusal.
      const stop = store.subscribe(() => {
        if (store.getState().refusal !== null) {
          stop();
          void send(store, () => Promise.resolve());
        }
      });

      act(() => {
        model().answers[0]?.choose();
      });

      await waitFor(() => {
        expect(model().pending).toBe(false);
      });
      expect(field(model(), 'name').problem).toBe('core.field.problem.taken');
      act(() => {
        model().cancel();
      });
      await waitFor(() => {
        expect(answers()).toHaveLength(2);
      });
    });

    it('a refused answer keeps the typed values', async () => {
      mockCore({ answerQuestion: () => refuse('invalid-fields', undefined, [NAME_TAKEN]) });
      const { model } = asked(formQuestion());

      typeName(model(), 'Photos');
      act(() => {
        model().answers[0]?.choose();
      });

      await waitFor(() => {
        expect(field(model(), 'name').problem).toBe('core.field.problem.taken');
      });
      expect(field(model(), 'name')).toMatchObject({ value: 'Photos' });
      expect(model().pending).toBe(false);
      act(() => {
        model().answers[0]?.choose();
      });
      await waitFor(() => {
        expect(answers()).toHaveLength(2);
      });
    });

    it('a new question starts fresh', async () => {
      mockCore({ answerQuestion: () => refuse('invalid-fields', undefined, [NAME_TAKEN]) });
      const { model, store } = asked(formQuestion());

      typeName(model(), 'Photos');
      act(() => {
        model().answers[0]?.choose();
      });
      await waitFor(() => {
        expect(field(model(), 'name').problem).not.toBeNull();
      });
      act(() => {
        store.dispatch({ question: conflictQuestion({}, 2), type: 'question-asked' });
      });
      act(() => {
        model().forAll?.toggle();
      });
      expect(model().forAll?.on).toBe(true);
      act(() => {
        store.dispatch({ question: conflictQuestion({}, 4), type: 'question-asked' });
      });
      expect(model().forAll?.on).toBe(false);
      act(() => {
        store.dispatch({ question: formQuestion(3), type: 'question-asked' });
      });

      expect(model().id).toBe(3);
      expect(field(model(), 'name')).toMatchObject({ problem: null, value: '' });
      expect(model().pending).toBe(false);
    });

    it('a closed or replaced question keeps no typed secret', () => {
      const { model, store } = asked(formQuestion());
      const typeSecret = (value: string): void => {
        const secret = field(model(), 'password');

        if (secret.kind !== 'secret') {
          throw new Error('password is not a secret field');
        }
        act(() => {
          secret.change(value);
        });
      };
      const secretNow = (): unknown => field(model(), 'password');

      typeSecret('canary-1');
      act(() => {
        store.dispatch({ question: 1, type: 'question-closed' });
      });
      act(() => {
        store.dispatch({ question: formQuestion(), type: 'question-asked' });
      });
      expect(secretNow()).toMatchObject({ value: '' });

      typeSecret('canary-2');
      act(() => {
        store.dispatch({ question: formQuestion(2), type: 'question-asked' });
      });
      act(() => {
        store.dispatch({ question: formQuestion(), type: 'question-asked' });
      });
      expect(secretNow()).toMatchObject({ value: '' });
    });

    it('the problems clear on the next answer', async () => {
      const reply = held();
      let first = true;
      mockCore({
        answerQuestion: () => {
          if (first) {
            first = false;

            return refuse('invalid-fields', undefined, [NAME_TAKEN]);
          }

          return reply.answer();
        },
      });
      const { model, store } = asked(formQuestion());

      act(() => {
        model().answers[0]?.choose();
      });
      await waitFor(() => {
        expect(field(model(), 'name').problem).not.toBeNull();
      });
      act(() => {
        model().answers[0]?.choose();
      });

      expect(field(model(), 'name').problem).toBeNull();
      await settleAndWait(store, reply.settle);
      expect(field(model(), 'name').problem).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('an answer sends its key for all and values', async () => {
      mockCore({ answerQuestion: () => null });
      const { model } = asked(formQuestion());

      typeName(model(), 'albums');
      act(() => {
        model().answers[0]?.choose();
      });

      await waitFor(() => {
        expect(answers()).toEqual([
          {
            answer: 'confirm',
            forAll: false,
            id: 1,
            values: [
              { field: 'name', value: { kind: 'text', value: 'albums' } },
              { field: 'kind', value: { kind: 'choice', value: 'folder' } },
              { field: 'password', value: { kind: 'secret', value: '' } },
              { field: 'open', value: { kind: 'check', value: false } },
            ],
          },
        ]);
      });
    });

    it('Escape sends Cancel', async () => {
      mockCore({ answerQuestion: () => null });
      const { model } = asked(formQuestion());
      const escape = key('Escape');

      typeName(model(), 'albums');
      act(() => {
        model().onKeyDown(escape);
      });

      expect(escape.defaultPrevented).toBe(true);
      await waitFor(() => {
        expect(answers()).toEqual([{ answer: 'cancel', forAll: false, id: 1, values: [] }]);
      });
    });

    it('the "for all" letter toggles it and the answer carries it', async () => {
      mockCore({ answerQuestion: () => null });
      const { model } = asked(conflictQuestion());

      act(() => {
        model().onKeyDown(key('a'));
      });
      expect(model().forAll?.on).toBe(true);
      act(() => {
        model().onKeyDown(key('s'));
      });

      await waitFor(() => {
        expect(answers()).toEqual([{ answer: 'skip', forAll: true, id: 1, values: [] }]);
      });
    });

    it('pending is on from the answer until its question closes', async () => {
      const reply = held();
      mockCore({ answerQuestion: reply.answer });
      const { model, store } = asked(trashQuestion(['a']));

      act(() => {
        model().answers[0]?.choose();
      });
      expect(model().pending).toBe(true);
      await settleAndWait(store, reply.settle);
      expect(model().pending).toBe(true);
      act(() => {
        store.dispatch({ question: trashQuestion(['b'], 2), type: 'question-asked' });
      });

      expect(model().id).toBe(2);
      expect(model().pending).toBe(false);
    });
  });
});
