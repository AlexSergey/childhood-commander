import { useRef, useState } from 'react';

import type { AnswerKey, QuestionView } from '../ipc/bindings.generated';
import type { QuestionModel } from './models';

import { useI18n } from '../i18n';
import { answerQuestion } from '../ipc';
import { send } from '../state/connect';
import { useCore } from '../state/store';
import { completingField, fieldAnswers, initialValues, type QuestionLocal, questionModel } from './question-model';
import { useCompletions } from './use-completions';
import { useCoreStore } from './use-send';
import { useTakenKeys } from './use-taken-keys';

/** The state of one question: dropped when it closes, started again whenever the shown question's id changes. */
type Held = QuestionLocal & { readonly id: number };

const freshFor = (view: QuestionView): Held => ({
  forAll: false,
  id: view.id,
  pending: false,
  problems: view.problems,
  values: initialValues(view),
});

/** The shown question with its texts resolved; the values typed so far and the core's refusals under the fields. */
export const useQuestion = (): null | QuestionModel => {
  const view = useCore((state) => state.question);
  const store = useCoreStore();
  const i18n = useI18n();
  const take = useTakenKeys();
  const [held, setHeld] = useState<Held | null>(null);
  // The question whose answer is in flight: a second answer sends nothing until the core refuses the first, and an
  // accepted answer keeps its question in flight until the question closes, so the dialog stays disabled till then.
  const inFlightRef = useRef<null | number>(null);

  // What was typed (a secret included) is dropped as soon as its question is no longer the one shown.
  if (held !== null && held.id !== view?.id) {
    setHeld(null);
  }
  const local = view === null ? null : held?.id === view.id ? held : freshFor(view);
  const completions = useCompletions(completingField(view, local), view?.id ?? null);

  if (view === null || local === null) {
    return null;
  }
  const update = (change: (current: Held) => Held): void => {
    setHeld((before) => change(before?.id === view.id ? before : freshFor(view)));
  };

  const answer = (key: AnswerKey): void => {
    if (inFlightRef.current === view.id) {
      return;
    }
    inFlightRef.current = view.id;
    const forAll = local.forAll && view.forAll !== null;
    const values = fieldAnswers(view, local, key);

    update((current) => ({ ...current, pending: true, problems: [] }));
    void send(store, () => answerQuestion(view.id, key, forAll, values)).then((refusal) => {
      if (refusal === null) {
        return;
      }
      if (inFlightRef.current === view.id) {
        inFlightRef.current = null;
      }
      setHeld((current) =>
        current?.id === view.id
          ? {
              ...current,
              pending: false,
              problems: refusal.code === 'invalid-fields' ? refusal.fields : current.problems,
            }
          : current,
      );
    });
  };

  return questionModel(
    view,
    local,
    {
      answer,
      setValue: (field, value) => {
        update((current) => ({ ...current, values: { ...current.values, [field]: value } }));
      },
      take,
      toggleForAll: () => {
        update((current) => ({ ...current, forAll: !current.forAll }));
      },
    },
    i18n,
    completions,
  );
};
