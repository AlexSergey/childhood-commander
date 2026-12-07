import { describe, expect, it } from 'vitest';

import { keyOutcome, type KeyPress, keyPressOf, type QuestionKeys } from './question-keys';

const press = (key: string, over: Partial<KeyPress> = {}): KeyPress => ({
  alt: false,
  composing: false,
  ctrl: false,
  focus: 'other',
  key,
  meta: false,
  ...over,
});

// The trash question's keys: Move to the Trash (T), Cancel; the default to move.
const trash: QuestionKeys = {
  answers: [
    { key: 'confirm', letter: 'T' },
    { key: 'cancel', letter: null },
  ],
  default: 'confirm',
  forAll: null,
};

// The permanent delete's keys: Delete (D), Cancel; the default Cancel.
const permanent: QuestionKeys = {
  answers: [
    { key: 'confirm', letter: 'D' },
    { key: 'cancel', letter: null },
  ],
  default: 'cancel',
  forAll: null,
};

// A conflict's keys with the "for all" box (A).
const conflict: QuestionKeys = {
  answers: [
    { key: 'replace', letter: 'R' },
    { key: 'skip', letter: 'S' },
    { key: 'cancel', letter: null },
  ],
  default: 'skip',
  forAll: 'A',
};

// A form's keys: its confirm and Cancel have no letter.
const form: QuestionKeys = {
  answers: [
    { key: 'confirm', letter: null },
    { key: 'cancel', letter: null },
  ],
  default: 'confirm',
  forAll: null,
};

// The event keeps its target once dispatched, as the dialog's handler reads it.
const keyDownOn = (target: HTMLElement, init: KeyboardEventInit = {}): KeyboardEvent => {
  const event = new KeyboardEvent('keydown', { bubbles: true, key: 'x', ...init });
  const placed = target !== document.body;

  if (placed) {
    document.body.append(target);
  }
  target.dispatchEvent(event);
  if (placed) {
    target.remove();
  }

  return event;
};

const element = (html: string): HTMLElement => {
  const holder = document.createElement('div');
  holder.innerHTML = html;
  const first = holder.firstElementChild;

  if (!(first instanceof HTMLElement)) {
    throw new TypeError('no element');
  }

  return first;
};

describe('keyOutcome', () => {
  describe('negative cases', () => {
    it("Enter on a button is the button's own", () => {
      expect(keyOutcome(press('Enter', { focus: 'button' }), trash)).toBeNull();
    });

    it('a letter in a text field types', () => {
      expect(keyOutcome(press('t', { focus: 'text' }), trash)).toBeNull();
      expect(keyOutcome(press('A', { focus: 'text' }), conflict)).toBeNull();
    });

    it('a letter in a secret field types', () => {
      expect(keyOutcome(press('r', { focus: 'text' }), conflict)).toBeNull();
    });

    it('a letter with ⌘ answers nothing', () => {
      expect(keyOutcome(press('t', { meta: true }), trash)).toBeNull();
      expect(keyOutcome(press('Escape', { meta: true }), trash)).toBeNull();
    });

    it('a letter with Control or Option answers nothing', () => {
      expect(keyOutcome(press('t', { ctrl: true }), trash)).toBeNull();
      expect(keyOutcome(press('t', { alt: true }), trash)).toBeNull();
    });

    it('a letter no answer has is nothing', () => {
      expect(keyOutcome(press('q'), trash)).toBeNull();
      expect(keyOutcome(press('a'), trash)).toBeNull();
    });

    it('a press while an input method composes answers nothing', () => {
      expect(keyOutcome(press('Enter', { composing: true }), trash)).toBeNull();
      expect(keyOutcome(press('Escape', { composing: true }), trash)).toBeNull();
      expect(keyOutcome(press('t', { composing: true }), trash)).toBeNull();
      expect(keyPressOf(keyDownOn(element('<input type="text">'), { isComposing: true, key: 'Enter' })).composing).toBe(
        true,
      );
      expect(keyPressOf(keyDownOn(element('<input type="text">'), { key: 'Enter', keyCode: 229 })).composing).toBe(
        true,
      );
    });

    it('a letter in a select or an editable text types', () => {
      const focusOf = (html: string): KeyPress['focus'] => keyPressOf(keyDownOn(element(html))).focus;

      expect(focusOf('<select><option>a</option></select>')).toBe('text');
      expect(focusOf('<div contenteditable="true">x</div>')).toBe('text');
      expect(keyOutcome(press('t', { focus: focusOf('<select><option>a</option></select>') }), trash)).toBeNull();
    });

    it("Cancel and a form's confirm have no letter", () => {
      expect(['c', 's', 'k', 'x'].map((key) => keyOutcome(press(key), form))).toEqual([null, null, null, null]);
    });

    it('Enter and a letter on a focused choice option answer nothing', () => {
      const option = keyPressOf(keyDownOn(element('<button role="radio" type="button">x</button>')));

      expect(option.focus).toBe('option');
      expect(keyOutcome({ ...option, key: 'Enter' }, trash)).toBeNull();
      expect(keyOutcome({ ...option, key: 't' }, trash)).toBeNull();
      expect(keyOutcome({ ...option, key: 'a' }, conflict)).toBeNull();
      expect(keyOutcome({ ...option, key: 'Escape' }, trash)).toEqual({ key: 'cancel', kind: 'answer' });
    });

    it('Tab is left to the kit', () => {
      expect(keyOutcome(press('Tab'), conflict)).toBeNull();
      expect(keyOutcome(press('Tab', { focus: 'button' }), conflict)).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('Escape is Cancel', () => {
      expect(keyOutcome(press('Escape'), trash)).toEqual({ key: 'cancel', kind: 'answer' });
      expect(keyOutcome(press('Escape', { focus: 'text' }), form)).toEqual({ key: 'cancel', kind: 'answer' });
    });

    it('Enter chooses the default', () => {
      expect(keyOutcome(press('Enter'), trash)).toEqual({ key: 'confirm', kind: 'answer' });
      expect(keyOutcome(press('Enter'), permanent)).toEqual({ key: 'cancel', kind: 'answer' });
      expect(keyOutcome(press('Enter', { focus: 'text' }), form)).toEqual({ key: 'confirm', kind: 'answer' });
    });

    it('Enter on a check box toggles it', () => {
      expect(keyOutcome(press('Enter', { focus: 'check' }), conflict)).toEqual({ kind: 'toggle-focused' });
    });

    it('a letter chooses its answer, case ignored', () => {
      expect(keyOutcome(press('t'), trash)).toEqual({ key: 'confirm', kind: 'answer' });
      expect(keyOutcome(press('d', { focus: 'button' }), permanent)).toEqual({ key: 'confirm', kind: 'answer' });
      expect(keyOutcome(press('s', { focus: 'check' }), conflict)).toEqual({ key: 'skip', kind: 'answer' });
    });

    it('Shift with a letter is the letter', () => {
      expect(keyOutcome(press('R'), conflict)).toEqual({ key: 'replace', kind: 'answer' });
    });

    it('the "for all" letter toggles the check box', () => {
      expect(keyOutcome(press('a'), conflict)).toEqual({ kind: 'toggle-for-all' });
      expect(keyOutcome(press('A', { focus: 'check' }), conflict)).toEqual({ kind: 'toggle-for-all' });
    });
  });
});

describe('keyPressOf', () => {
  describe('positive cases', () => {
    it('key press of reads the focus', () => {
      const focusOf = (html: string): KeyPress['focus'] => keyPressOf(keyDownOn(element(html))).focus;

      expect(focusOf('<input type="checkbox">')).toBe('check');
      expect(focusOf('<button role="switch" type="button">x</button>')).toBe('check');
      expect(focusOf('<span role="checkbox" tabindex="0">x</span>')).toBe('check');
      expect(focusOf('<input type="text">')).toBe('text');
      expect(focusOf('<input type="password">')).toBe('text');
      expect(focusOf('<textarea></textarea>')).toBe('text');
      expect(focusOf('<button type="button">x</button>')).toBe('button');
      expect(keyPressOf(keyDownOn(document.body)).focus).toBe('other');
    });

    it('key press of reads the key and the modifiers', () => {
      expect(
        keyPressOf(
          keyDownOn(element('<div></div>'), { altKey: true, ctrlKey: true, key: 'R', metaKey: true, shiftKey: true }),
        ),
      ).toEqual({ alt: true, composing: false, ctrl: true, focus: 'other', key: 'R', meta: true });
    });
  });
});
