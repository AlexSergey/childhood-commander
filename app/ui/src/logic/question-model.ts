import type {
  AnswerKey,
  FieldAnswer,
  FieldProblem,
  FieldView,
  ItemFacts,
  QuestionBody,
  QuestionView,
  Text,
} from '../ipc/bindings.generated';
import type {
  AnswerModel,
  ArgumentModel,
  Completions,
  FieldModel,
  ItemModel,
  QuestionBodyModel,
  QuestionModel,
} from './models';

import { formatDateTime, formatSize } from '../i18n';
import { type I18n } from '../i18n/i18n-context';
import { keyOutcome, keyPressOf, pressesControl, type QuestionKeys } from './question-keys';

export type QuestionActions = {
  readonly answer: (key: AnswerKey) => void;
  readonly setValue: (field: string, value: boolean | string) => void;
  /** Keeps the repeats of a key that the question took from everything, until it is released. */
  readonly take: (event: KeyboardEvent) => void;
  readonly toggleForAll: () => void;
};

/** What the UI keeps of a shown question: the values typed so far, the "for all" box, an answer in flight. */
export type QuestionLocal = {
  readonly forAll: boolean;
  readonly pending: boolean;
  readonly problems: readonly FieldProblem[];
  readonly values: Readonly<Record<string, boolean | string>>;
};

/** No folder completes the field's text. */
export const NO_COMPLETIONS: Completions = { common: null, items: [], pending: false };

type Resolve = Pick<I18n, 'locale' | 't' | 'tText'>;

const initialValue = (field: FieldView): boolean | string => {
  const { kind } = field;

  switch (kind.kind) {
    case 'check': {
      return kind.on;
    }
    case 'choice': {
      return kind.selected;
    }
    case 'secret': {
      return '';
    }
    case 'text': {
      return kind.value;
    }
  }
};

/** Each field's value when the question opens: the core's, a secret empty. */
export const initialValues = (view: QuestionView): Readonly<Record<string, boolean | string>> =>
  Object.fromEntries(view.fields.map((field) => [field.id, initialValue(field)]));

const currentOf = (field: FieldView, local: QuestionLocal): boolean | string =>
  local.values[field.id] ?? initialValue(field);

const asText = (value: boolean | string): string => (typeof value === 'string' ? value : '');

const resolved = (text: null | Text, i18n: Resolve): null | string => (text === null ? null : i18n.tText(text));

const itemOf = (facts: ItemFacts, newer: boolean, i18n: Resolve): ItemModel => ({
  kind: facts.kind,
  modified: facts.modified === null ? i18n.t('ui.question.date-unknown') : formatDateTime(facts.modified, i18n.locale),
  name: facts.name,
  newer,
  size: facts.size === null ? i18n.t('ui.question.size-unknown') : formatSize(facts.size, i18n.locale),
});

/** An argument with each line break shown as a mark, so every argument stays one line in the kits; an empty one is
 * named by the dictionary and marked, so it is never a blank line. */
const argumentOf = (arg: string, i18n: Resolve): ArgumentModel =>
  arg === ''
    ? { empty: true, text: i18n.t('ui.question.empty-argument') }
    : { empty: false, text: arg.replaceAll(/\r\n|\r|\n/gu, '↵') };

const bodyOf = (body: QuestionBody, i18n: Resolve): QuestionBodyModel => {
  switch (body.kind) {
    case 'address': {
      return { by: body.by, kind: 'address' };
    }
    case 'conflict': {
      return {
        existing: itemOf(body.existing, body.newer === 'existing', i18n),
        incoming: itemOf(body.incoming, body.newer === 'incoming', i18n),
        kind: 'conflict',
      };
    }
    case 'delete': {
      return {
        kind: 'delete',
        mode: body.mode,
        more: resolved(body.more, i18n),
        names: body.names,
        notes: body.notes.map((note) => i18n.tText(note)),
      };
    }
    case 'error': {
      return { item: body.item, kind: 'error', reason: i18n.tText(body.reason) };
    }
    case 'form': {
      return { kind: 'form' };
    }
    case 'notes': {
      return { kind: 'notes', notes: body.notes.map((note) => i18n.tText(note)) };
    }
    case 'program': {
      return {
        args: body.args.map((arg) => argumentOf(arg, i18n)),
        folder: body.folder,
        kind: 'program',
        name: body.name,
        note: i18n.tText(body.note),
        program: body.program,
      };
    }
    case 'protected': {
      return { item: body.item, kind: 'protected', why: body.why };
    }
    case 'transfer': {
      return {
        kind: 'transfer',
        more: resolved(body.more, i18n),
        moreRefused: resolved(body.moreRefused, i18n),
        names: body.names,
        notes: body.notes.map((note) => i18n.tText(note)),
        refused: body.refused.map((refused) => ({ name: refused.name, reason: i18n.tText(refused.reason) })),
      };
    }
  }
};

const problemOf = (field: string, local: QuestionLocal, view: QuestionView, i18n: Resolve): null | string => {
  const problem =
    local.problems.find((candidate) => candidate.field === field) ??
    view.problems.find((candidate) => candidate.field === field);

  return problem === undefined ? null : i18n.tText(problem.text);
};

const fieldOf = (
  field: FieldView,
  view: QuestionView,
  local: QuestionLocal,
  actions: QuestionActions,
  i18n: Resolve,
  completions: Completions,
): FieldModel => {
  const core = {
    hint: resolved(field.hint, i18n),
    id: field.id,
    label: i18n.tText(field.label),
    problem: problemOf(field.id, local, view, i18n),
  };
  const value = currentOf(field, local);
  const set = (next: boolean | string): void => {
    actions.setValue(field.id, next);
  };
  const { kind } = field;

  switch (kind.kind) {
    case 'check': {
      const on = value === true;

      return { ...core, kind: 'check', on, toggle: () => set(!on) };
    }
    case 'choice': {
      return {
        ...core,
        choose: set,
        kind: 'choice',
        options: kind.options.map((option) => ({ label: i18n.tText(option.label), value: option.value })),
        selected: asText(value),
      };
    }
    case 'secret': {
      return { ...core, change: set, kind: 'secret', value: asText(value) };
    }
    case 'text': {
      // Only a field that completes takes what the core answered; Tab needs a start longer than the text.
      const folders = kind.completes ? completions : NO_COMPLETIONS;
      const { common } = folders;

      return {
        ...core,
        change: set,
        complete:
          common === null
            ? null
            : (): void => {
                set(common);
              },
        completing: folders.pending,
        completions: folders.items,
        kind: 'text',
        placeholder: resolved(kind.placeholder, i18n),
        selection: [kind.selection.start, kind.selection.end],
        suggestions: kind.suggestions,
        value: asText(value),
      };
    }
  }
};

const keysOf = (answers: readonly AnswerModel[], view: QuestionView, forAll: null | string): QuestionKeys => ({
  answers: answers.map(({ key, letter }) => ({ key, letter })),
  default: view.default,
  forAll,
});

/** The text field of the question that completes, with the text typed in it; null when no field completes. */
export const completingField = (
  view: null | QuestionView,
  local: null | QuestionLocal,
): null | { readonly completes: true; readonly text: string } => {
  const field = view?.fields.find((candidate) => candidate.kind.kind === 'text' && candidate.kind.completes);

  return field === undefined || local === null ? null : { completes: true, text: asText(currentOf(field, local)) };
};

/** Every field's current value as the core takes it; `[]` for Cancel. */
export const fieldAnswers = (view: QuestionView, local: QuestionLocal, answer: AnswerKey): readonly FieldAnswer[] =>
  answer === 'cancel'
    ? []
    : view.fields.map((field): FieldAnswer => {
        const value = currentOf(field, local);
        const { kind } = field.kind;

        return {
          field: field.id,
          value: kind === 'check' ? { kind, value: value === true } : { kind, value: asText(value) },
        };
      });

/** The shown question with its texts resolved; it computes nothing from counts, sizes or names. */
export const questionModel = (
  view: QuestionView,
  local: QuestionLocal,
  actions: QuestionActions,
  i18n: Resolve,
  completions: Completions = NO_COMPLETIONS,
): QuestionModel => {
  const drawn = view.answers.filter((answer) => answer.key !== 'cancel' || view.cancel === 'button');
  const answers = drawn.map((answer): AnswerModel => ({
    choose: (): void => {
      actions.answer(answer.key);
    },
    default: answer.key === view.default,
    key: answer.key,
    label: i18n.tText(answer.label),
    letter: resolved(answer.letter, i18n),
    tone: answer.tone,
  }));
  const forAll =
    view.forAll === null
      ? null
      : {
          label: i18n.tText(view.forAll.label),
          letter: i18n.tText(view.forAll.letter),
          on: local.forAll,
          toggle: actions.toggleForAll,
        };
  const keys = keysOf(answers, view, forAll?.letter ?? null);
  // What it opens is named by a file, which also says where the press before it was.
  const guarded = view.body.kind === 'address';

  return {
    answers,
    body: bodyOf(view.body, i18n),
    cancel: (): void => {
      actions.answer('cancel');
    },
    danger: resolved(view.danger, i18n),
    fields: view.fields.map((field) => fieldOf(field, view, local, actions, i18n, completions)),
    forAll,
    guarded,
    id: view.id,
    message: resolved(view.message, i18n),
    onKeyDown: (event): void => {
      const press = keyPressOf(event);
      const outcome = keyOutcome(press, keys);

      if (outcome !== null || pressesControl(press)) {
        // Held since before any question: each is answered by a press of its own. The browser tells a repeat by itself,
        // so a key-up that is lost leaves nothing held here.
        if (event.repeat) {
          event.preventDefault();

          return;
        }
        actions.take(event);
      }
      if (outcome === null) {
        return;
      }
      event.preventDefault();
      switch (outcome.kind) {
        case 'answer': {
          if (!local.pending) {
            actions.answer(outcome.key);
          }
          break;
        }
        case 'toggle-focused': {
          if (event.target instanceof HTMLElement) {
            event.target.click();
          }
          break;
        }
        case 'toggle-for-all': {
          // The box is disabled while an answer is in flight, as its letter is.
          if (!local.pending) {
            actions.toggleForAll();
          }
          break;
        }
      }
    },
    pending: local.pending,
    title: i18n.tText(view.title),
  };
};
