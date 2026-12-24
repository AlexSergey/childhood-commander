import type { AnswerKey } from '../ipc/bindings.generated';

import { isComposing } from '../kit/composing';
import { isTextField } from './use-keymap';

/** Where the focus is, as the keys need it. */
export type FocusKind = 'button' | 'check' | 'option' | 'other' | 'text';

export type KeyOutcome =
  | null
  | { readonly key: AnswerKey; readonly kind: 'answer' }
  | { readonly kind: 'toggle-focused' }
  | { readonly kind: 'toggle-for-all' };

export type KeyPress = {
  readonly alt: boolean;
  /** An input method is composing: the key is its own. */
  readonly composing: boolean;
  readonly ctrl: boolean;
  readonly focus: FocusKind;
  readonly key: string;
  readonly meta: boolean;
};

export type QuestionKeys = {
  readonly answers: readonly { readonly key: AnswerKey; readonly letter: null | string }[];
  readonly default: AnswerKey;
  /** The "for all" letter when the check box is offered. */
  readonly forAll: null | string;
};

const sameLetter = (key: string, letter: null | string): boolean =>
  letter !== null && key.toLocaleLowerCase() === letter.toLocaleLowerCase();

const enterOutcome = (focus: FocusKind, question: QuestionKeys): KeyOutcome => {
  switch (focus) {
    case 'button':
    case 'option': {
      return null;
    }
    case 'check': {
      return { kind: 'toggle-focused' };
    }
    case 'other':
    case 'text': {
      return { key: question.default, kind: 'answer' };
    }
  }
};

/**
 * What a key does in a question: a press with ⌘, Control or Option nothing; Escape is Cancel; Enter the default (a
 * focused button's own, a focused check box toggled); a letter in a text field or on a choice option answers nothing;
 * else the "for all" letter or an answer's letter, case ignored. Shift is not a modifier here.
 */
export const keyOutcome = (press: KeyPress, question: QuestionKeys): KeyOutcome => {
  if (press.composing || press.meta || press.ctrl || press.alt) {
    return null;
  }
  if (press.key === 'Escape') {
    return { key: 'cancel', kind: 'answer' };
  }
  if (press.key === 'Enter') {
    return enterOutcome(press.focus, question);
  }
  if (press.key.length !== 1 || press.focus === 'text' || press.focus === 'option') {
    return null;
  }
  if (sameLetter(press.key, question.forAll)) {
    return { kind: 'toggle-for-all' };
  }
  const answer = question.answers.find((candidate) => sameLetter(press.key, candidate.letter));

  return answer === undefined ? null : { key: answer.key, kind: 'answer' };
};

/** Whether the browser presses the focused button, check box or option by the key. */
export const pressesControl = ({ focus, key }: KeyPress): boolean =>
  (key === 'Enter' || key === ' ') && focus !== 'other' && focus !== 'text';

const CHECK_ROLES: ReadonlySet<null | string> = new Set(['checkbox', 'switch']);

const focusOf = (target: EventTarget | null): FocusKind => {
  if (!(target instanceof HTMLElement)) {
    return 'other';
  }
  if (
    (target instanceof HTMLInputElement && target.type === 'checkbox') ||
    CHECK_ROLES.has(target.getAttribute('role'))
  ) {
    return 'check';
  }
  if (target.getAttribute('role') === 'radio') {
    return 'option';
  }
  if (isTextField(target)) {
    return 'text';
  }

  return target instanceof HTMLButtonElement ? 'button' : 'other';
};

/**
 * `input[type=checkbox]` and `role=switch|checkbox` → 'check'; another input, a textarea, a select, an editable text
 * → 'text'; a segmented choice's `role=radio` → 'option'; a press during an input method's composition is `composing`.
 */
export const keyPressOf = (event: KeyboardEvent): KeyPress => ({
  alt: event.altKey,
  composing: isComposing(event),
  ctrl: event.ctrlKey,
  focus: focusOf(event.target),
  key: event.key,
  meta: event.metaKey,
});
