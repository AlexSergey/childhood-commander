import { vi } from 'vitest';

import type { Dictionary, QuestionView } from '../ipc/bindings.generated';
import type { Completions, QuestionModel } from '../logic/models';

import { type Args, translate, translateText } from '../i18n/translate';
import { initialValues, type QuestionActions, type QuestionLocal, questionModel } from '../logic/question-model';
import { dictionary } from './fixtures';
import { questionDictionary } from './questions';

// The models of the unit tests' questions, for the tests that draw or read one without the store.

/** The fixtures' words with the questions' own. */
export const questionWords: Dictionary = { ...dictionary, ...questionDictionary };

const i18n = {
  locale: 'en',
  t: (key: string, args?: Args): string => translate(questionWords, 'en', key, args),
  tText: (text: Parameters<typeof translateText>[2]): string => translateText(questionWords, 'en', text),
};

/** What the UI keeps of a question just shown, with `over` changed. */
export const localOf = (view: QuestionView, over: Partial<QuestionLocal> = {}): QuestionLocal => ({
  forAll: false,
  pending: false,
  problems: view.problems,
  values: initialValues(view),
  ...over,
});

/** Actions that record their calls. */
export const recordedActions = (): QuestionActions => ({
  answer: vi.fn(),
  setValue: vi.fn(),
  take: vi.fn(),
  toggleForAll: vi.fn(),
});

/** The model of `view` in English, with `over` changed in what the UI keeps. */
export const modelOf = (
  view: QuestionView,
  over: Partial<QuestionLocal> = {},
  actions: QuestionActions = recordedActions(),
  completions?: Completions,
): QuestionModel => questionModel(view, localOf(view, over), actions, i18n, completions);
