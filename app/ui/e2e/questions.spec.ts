import { expect, type Locator, type Page, test } from '@playwright/test';

import type { QuestionView } from '../src/ipc/bindings.generated';

import {
  addressQuestion,
  conflictQuestion,
  errorQuestion,
  goToQuestion,
  notedNameQuestion,
  oneFileQuestion,
  protectedQuestion,
  trashQuestion,
} from '../src/test/questions';
import { answering, holding, inSequence, pushEvent, refusing } from './core-mock';
import { asked, askingDictionary, closed, nameTaken, openAsking, questions, titles } from './fixtures/questions';
import { outcomeRefused } from './fixtures/screens';
import { argsOf, commandNames, openBrowse, settled } from './open-browse';

const closing = { answerQuestion: answering(null, [closed(1)]) };

const LONG_NAME = `${'long'.repeat(60)}.txt`;
const failedOn = errorQuestion(false);
const LONG_NAMES: Readonly<Record<string, readonly [QuestionView, string]>> = {
  'a Hebrew path': [
    {
      ...failedOn,
      body: {
        item: `/Users/me/${'\u05E9\u05DC\u05D5\u05DD/'.repeat(40)}`,
        kind: 'error',
        reason: { args: {}, key: 'core.source.permission-denied' },
      },
    },
    titles.error,
  ],
  'a name': [trashQuestion([LONG_NAME, 'a.txt']), titles.trash],
  'a name in the title': [
    { ...failedOn, title: { args: { name: { kind: 'text', value: LONG_NAME } }, key: 'core.question.error.title' } },
    `“${LONG_NAME}” could not be done`,
  ],
};

/** Every question that has answers, those of the other files' tests too. */
const EVERY_QUESTION: Readonly<Record<string, QuestionView>> = {
  ...questions,
  address: addressQuestion('https://ok.example/a?b=c#d'),
  addressLong: addressQuestion(`https://\u044F.example/${'a/b'.repeat(560)}`, 'xn--41a.example'),
  addressOfMail: addressQuestion('mailto:a@\u044F.example', 'xn--41a.example'),
  goTo: goToQuestion('/Users/me', 1, ['/Users/me/Documents', '/Users/me/Pictures']),
  nameNoted: notedNameQuestion(),
  oneFile: oneFileQuestion(),
  protectedNotOwner: protectedQuestion('not-owner'),
};

/** What is wrong with the places of the answers of `dialog`, in words. */
const misplacedAnswers = (dialog: Locator): Promise<readonly string[]> =>
  dialog.evaluate((element) => {
    const answers = [...element.querySelectorAll('.mk-question-answers > button')];
    const others = [...element.querySelectorAll('h2, .mk-dialog-close, .mk-question > :not(.mk-question-answers)')].map(
      (part) => [part.className, part.getBoundingClientRect()] as const,
    );
    const wordsOf = (answer: Element): DOMRect => {
      const range = document.createRange();
      range.selectNodeContents(answer);

      return range.getBoundingClientRect();
    };
    const isInside = (inner: DOMRect, outer: DOMRect): boolean =>
      inner.top >= outer.top && inner.bottom <= outer.bottom && inner.left >= outer.left && inner.right <= outer.right;
    const isOver = (one: DOMRect, other: DOMRect): boolean =>
      one.top < other.bottom && other.top < one.bottom && one.left < other.right && other.left < one.right;
    const view = new DOMRect(0, 0, window.innerWidth, window.innerHeight);

    return answers.length === 0
      ? ['no answer is drawn']
      : answers.flatMap((answer, at) => {
          const name = answer.textContent;
          const box = answer.getBoundingClientRect();
          const words = wordsOf(answer);
          const parts = [
            ...others,
            ...answers.slice(at + 1).map((next) => [next.textContent, next.getBoundingClientRect()] as const),
          ];

          return [
            ...(isInside(words, box) ? [] : [`${name}: its words are outside of it`]),
            ...(isInside(box, view) ? [] : [`${name}: it is outside of the window`]),
            ...(isInside(box, element.getBoundingClientRect()) ? [] : [`${name}: it is outside of the dialog`]),
            ...parts
              .filter(([, part]) => isOver(box, part) || isOver(words, part))
              .map(([part]) => `${name}: it is over ${part}`),
          ];
        });
  });

type Sent = { readonly answer: string; readonly forAll: boolean; readonly values: readonly unknown[] };

const answersSent = async (page: Page): Promise<readonly Sent[]> => (await argsOf(page, 'answer_question')) as Sent[];

/** The conflicts of a run, one after another: each answer brings the next one, and the last one ends it. */
const conflicts = (count: number): Parameters<typeof openAsking>[3] => ({
  answerQuestion: inSequence(
    ...Array.from({ length: count - 1 }, (_, at) =>
      answering(null, [closed(at + 1), asked(conflictQuestion({}, at + 2))]),
    ),
    answering(null, [closed(count)]),
  ),
});

/** Waits until `count` answers were sent and the question after them is there, with its default focused. */
const nextAsked = async (page: Page, dialog: Locator, count: number): Promise<void> => {
  await expect.poll(() => answersSent(page)).toHaveLength(count);
  await expect(dialog.getByRole('button', { name: /^Skip/u })).toBeFocused();
  await settled(page);
};

/** The key goes on being held: the repeats the system sends. */
const holdOn = async (page: Page, key: string): Promise<void> => {
  for (let repeat = 0; repeat < 5; repeat += 1) {
    await page.keyboard.down(key);
  }
  await settled(page);
};

const focusedIn = (dialog: Locator): Promise<boolean> =>
  dialog.evaluate((element) => element.contains(document.activeElement));

test.describe('negative cases', () => {
  test('a held R replaces one item, and each next conflict waits for a fresh press', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, conflicts(4));

    for (const count of [1, 2, 3]) {
      await page.keyboard.down('r');
      await nextAsked(page, dialog, count);
      await holdOn(page, 'r');
      expect(await answersSent(page)).toHaveLength(count);
      await page.keyboard.up('r');
    }
    // At once, with nothing waited for.
    await page.keyboard.press('r');

    await expect(dialog).toBeHidden();
    expect((await answersSent(page)).map(({ answer }) => answer)).toEqual(['replace', 'replace', 'replace', 'replace']);
  });

  test('a held R that tries again never replaces in the conflict after it', async ({ page }) => {
    await openAsking(page, errorQuestion(false), titles.error, {
      answerQuestion: answering(null, [closed(1), asked(conflictQuestion({}, 2))]),
    });
    const dialog = page.getByRole('dialog', { name: titles.conflict });

    await page.keyboard.down('r');
    await nextAsked(page, dialog, 1);
    await holdOn(page, 'r');

    expect(await answersSent(page)).toMatchObject([{ answer: 'retry' }]);
  });

  test('a held Enter on Replace answers one conflict', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, conflicts(3));
    const replace = dialog.getByRole('button', { exact: true, name: 'Replace' });

    await replace.focus();
    await page.keyboard.down('Enter');
    await holdOn(page, 'Enter');
    await nextAsked(page, dialog, 1);
    // The default of the next one, and its Replace.
    await holdOn(page, 'Enter');
    await replace.focus();
    await holdOn(page, 'Enter');
    await page.keyboard.up('Enter');
    await settled(page);
    expect(await answersSent(page)).toHaveLength(1);
    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(2);
    expect((await answersSent(page)).map(({ answer }) => answer)).toEqual(['replace', 'replace']);
  });

  test('a held Space on Replace answers one conflict, as it comes up', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, conflicts(3));
    const replace = dialog.getByRole('button', { exact: true, name: 'Replace' });

    await replace.focus();
    await page.keyboard.down('Space');
    await holdOn(page, 'Space');
    expect(await answersSent(page)).toEqual([]);
    await page.keyboard.up('Space');
    await nextAsked(page, dialog, 1);
    await replace.focus();
    await page.keyboard.press('Space');

    await expect.poll(() => answersSent(page)).toHaveLength(2);
    expect((await answersSent(page)).map(({ answer }) => answer)).toEqual(['replace', 'replace']);
  });

  test('a held Escape cancels one question', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, conflicts(3));

    await page.keyboard.down('Escape');
    await nextAsked(page, dialog, 1);
    await holdOn(page, 'Escape');
    await page.keyboard.up('Escape');
    await expect(dialog).toBeVisible();
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel' }]);
    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(2);
  });

  for (const key of ['Enter', 'Space']) {
    test(`${key} held since before a question answers nothing of it`, async ({ page }) => {
      await openBrowse(page, { getDictionary: askingDictionary(), openEntry: null, select: null, ...closing });
      await page.keyboard.down(key);
      await pushEvent(page, asked(questions.trash));
      const confirm = page.getByRole('button', { name: 'Move to the Trash' });
      await expect(confirm).toBeFocused();

      await holdOn(page, key);
      await page.keyboard.up(key);
      await settled(page);
      expect(await answersSent(page)).toEqual([]);
      await page.keyboard.press(key);

      await expect.poll(() => answersSent(page)).toMatchObject([{ answer: 'confirm' }]);
    });
  }

  test('a key whose key-up was lost with the window answers by its next press', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, conflicts(3));

    await page.keyboard.down('r');
    await nextAsked(page, dialog, 1);
    await holdOn(page, 'r');
    await page.evaluate(() => {
      window.dispatchEvent(new FocusEvent('blur'));
      window.dispatchEvent(new FocusEvent('focus'));
      // The first press after it, which the browser has seen no key-up before.
      document.activeElement?.dispatchEvent(
        new KeyboardEvent('keydown', { bubbles: true, cancelable: true, code: 'KeyR', key: 'r' }),
      );
    });

    await expect.poll(() => answersSent(page)).toHaveLength(2);
  });

  test('a held Enter that confirms a run leaves the dialog of its outcome open', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, {
      answerQuestion: answering(null, [closed(1), ...outcomeRefused]),
    });
    const outcome = page.getByRole('alertdialog', { name: 'Nothing was copied.' });

    await page.keyboard.down('Enter');
    await expect(outcome.getByRole('button', { name: 'OK' })).toBeFocused();
    await holdOn(page, 'Enter');
    await expect(outcome).toBeVisible();
    await page.keyboard.up('Enter');
    await page.keyboard.press('Enter');

    await expect(outcome).toBeHidden();
  });

  test('a held Enter that answers the last question opens nothing in the panel', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, { ...closing, openEntry: null });

    await page.keyboard.down('Enter');
    await expect(dialog).toBeHidden();
    await holdOn(page, 'Enter');
    expect(await argsOf(page, 'open_entry')).toEqual([]);
    await page.keyboard.up('Enter');
    await page.keyboard.press('Enter');

    await expect.poll(() => argsOf(page, 'open_entry')).toHaveLength(1);
  });

  test('a held letter that answers the last question types nothing into the quick search', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, { ...closing, quickSearch: true });
    const search = page.getByRole('status', { name: 'Quick search' });

    await page.keyboard.down('r');
    await expect(dialog).toBeHidden();
    await holdOn(page, 'r');
    expect(await argsOf(page, 'quick_search')).toEqual([]);
    await expect(search).toHaveCount(0);
    await page.keyboard.up('r');
    await page.keyboard.press('r');

    await expect(search).toContainText('r');
  });

  test('the second click of a double one never replaces in the next conflict', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, conflicts(3));
    const replace = dialog.getByRole('button', { exact: true, name: 'Replace' });
    const box = await replace.boundingBox();
    const at = [(box?.x ?? 0) + (box?.width ?? 0) / 2, (box?.y ?? 0) + (box?.height ?? 0) / 2] as const;

    await page.mouse.click(...at);
    await nextAsked(page, dialog, 1);
    for (const clickCount of [2, 3]) {
      await page.mouse.down({ clickCount });
      await page.mouse.up({ clickCount });
    }
    await settled(page);
    expect(await answersSent(page)).toHaveLength(1);
    await page.mouse.click(...at);

    await expect.poll(() => answersSent(page)).toHaveLength(2);
    expect((await answersSent(page)).map(({ answer }) => answer)).toEqual(['replace', 'replace']);
  });

  test('Enter on a permanent delete sends Cancel', async ({ page }) => {
    await openAsking(page, questions.deletePermanent, titles.deletePermanent, closing);

    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test('a letter typed in the name field types and answers nothing', async ({ page }) => {
    const dialog = await openAsking(page, questions.form, titles.form, closing);
    const name = dialog.getByRole('textbox', { name: 'Name' });
    await expect(name).toBeFocused();

    await page.keyboard.type('k');

    await expect(name).toHaveValue('k');
    expect(await answersSent(page)).toEqual([]);
  });

  for (const [what, [question, title]] of Object.entries(LONG_NAMES)) {
    test(`no part of ${what} is beside the view`, async ({ page }) => {
      const dialog = await openAsking(page, question, title, closing);

      const beside = await dialog.evaluate((element) =>
        [element, ...element.querySelectorAll('h2, .mk-question-content')].map(
          (part) => part.scrollWidth - part.clientWidth,
        ),
      );

      expect(beside).toEqual([0, 0, 0]);
    });
  }

  for (const [what, name] of [
    ['a Hebrew name', '\u05E9\u05DC\u05D5\u05DD:'.repeat(50)],
    ['an ordinary name', 'some ordinary words of a long name '.repeat(6)],
  ] as const) {
    test(`a title with ${what} keeps the dialog in the least window and its words whole`, async ({ page }) => {
      await page.setViewportSize({ height: 600, width: 900 });
      const title = { args: { name: { kind: 'text', value: name } }, key: 'core.question.error.title' } as const;
      const dialog = await openAsking(page, { ...failedOn, title }, `“${name}” could not be done`);

      const box = await dialog.boundingBox();
      expect(box?.x).toBeGreaterThan(0);
      expect((box?.x ?? 0) + (box?.width ?? Infinity)).toBeLessThan(900);
      const cut = await dialog.getByRole('heading').evaluate((element) => {
        const text = [...element.childNodes].find((node) => node instanceof Text) as Text;
        const topAt = (at: number): number => {
          const range = document.createRange();
          range.setStart(text, at);
          range.setEnd(text, at + 1);

          return range.getClientRects()[0]?.top ?? 0;
        };

        // The pairs of Latin letters that a line ends between.
        return Array.from({ length: text.length - 1 }, (_, at) => at)
          .filter((at) => /^[a-z]{2}$/u.test(text.data.slice(at, at + 2)) && topAt(at + 1) - topAt(at) > 4)
          .map((at) => text.data.slice(at, at + 2));
      });
      expect(cut).toEqual([]);
    });
  }

  for (const [what, question] of Object.entries(EVERY_QUESTION)) {
    test(`no answer is drawn over anything in the least window: ${what}`, async ({ page }) => {
      await page.setViewportSize({ height: 600, width: 900 });
      await openBrowse(page, { getDictionary: askingDictionary() });
      await pushEvent(page, asked(question));
      const dialog = page.locator('dialog[open]');
      await expect(dialog).toBeVisible();
      await dialog.evaluate((element) =>
        Promise.all(element.getAnimations({ subtree: true }).map((each) => each.finished)),
      );

      expect(await misplacedAnswers(dialog)).toEqual([]);
    });
  }

  test('an arrow key moves nothing among answers of two rows', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    const dialog = await openAsking(page, questions.conflictEveryAnswer, titles.conflict, closing);
    const skip = dialog.getByRole('button', { name: /^Skip/u });
    await expect(skip).toBeFocused();

    for (const key of ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight']) {
      await page.keyboard.press(key);
      await expect(skip).toBeFocused();
    }

    expect(await answersSent(page)).toEqual([]);
  });

  test('a letter with ⌘ answers nothing', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, closing);

    await page.keyboard.press('Meta+T');
    // The barrier: Escape is answered after the letter, so a letter that answered would be the first answer sent.
    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test('a second Enter while an answer is in flight sends nothing', async ({ page }) => {
    const dialog = await openAsking(page, questions.trash, titles.trash, { answerQuestion: holding() });

    await page.keyboard.press('Enter');
    await expect(dialog.getByRole('button', { name: 'Move to the Trash' })).toBeDisabled();
    await page.keyboard.press('Enter');
    // The guard is synchronous: a second answer is refused before the page calls the core, so the call is recorded
    // (or not) within the key press.

    expect(await answersSent(page)).toMatchObject([{ answer: 'confirm' }]);
  });

  test('Tab never leaves the dialog', async ({ page }) => {
    const dialog = await openAsking(page, questions.form, titles.form, closing);
    const controls = await dialog.locator('button, input, select, [tabindex="0"], [role="radio"]').count();

    for (let press = 0; press <= controls + 1; press += 1) {
      await page.keyboard.press('Tab');
      expect(await focusedIn(dialog)).toBe(true);
    }
    for (let press = 0; press <= controls + 1; press += 1) {
      await page.keyboard.press('Shift+Tab');
      expect(await focusedIn(dialog)).toBe(true);
    }
  });

  test('a locked item draws no Cancel button, and Escape still sends Cancel', async ({ page }) => {
    const dialog = await openAsking(page, questions.protectedLocked, titles.protectedLocked, closing);

    await expect(dialog.getByRole('button', { name: /^No/u })).toBeFocused();
    await expect(dialog.getByRole('button', { name: 'Cancel' })).toHaveCount(0);
    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test("a locked item's close button sends Cancel", async ({ page }) => {
    const dialog = await openAsking(page, questions.protectedLocked, titles.protectedLocked, closing);

    await dialog.getByRole('button', { name: 'Close' }).click();

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  test('no panel key reaches the core while a question is shown', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, closing);
    const before = await commandNames(page);

    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Tab');
    await page.keyboard.press('F2');
    // The barrier: Escape answers Cancel, so once that answer is recorded every key before it has been handled.
    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect((await commandNames(page)).slice(before.length)).toEqual(['answer_question']);
  });
});

test.describe('positive cases', () => {
  test('Space held a while on "for all" turns it once, as it comes up', async ({ page }) => {
    const dialog = await openAsking(page, conflictQuestion(), titles.conflict, conflicts(2));
    const forAll = dialog.getByRole('checkbox', { name: 'Do the same for the remaining items' });
    await forAll.focus();

    await page.keyboard.down('Space');
    await holdOn(page, 'Space');
    await page.keyboard.up('Space');

    await expect(forAll).toBeChecked();
    expect(await answersSent(page)).toEqual([]);
  });

  test('Enter sends the default', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, closing);

    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'confirm', forAll: false, values: [] }]);
  });

  test('Escape sends Cancel', async ({ page }) => {
    await openAsking(page, questions.trash, titles.trash, closing);

    await page.keyboard.press('Escape');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'cancel', values: [] }]);
  });

  for (const [letter, answer] of [
    ['R', 'replace'],
    ['K', 'keep-both'],
    ['E', 'rename-existing'],
    ['O', 'replace-if-older'],
    ['Z', 'replace-if-size-differs'],
    ['U', 'resume'],
    ['S', 'skip'],
  ] as const) {
    test(`the letter ${letter} sends ${answer}`, async ({ page }) => {
      await openAsking(page, questions.conflictEveryAnswer, titles.conflict, closing);

      await page.keyboard.press(letter);

      await expect.poll(() => answersSent(page)).toHaveLength(1);
      expect(await answersSent(page)).toMatchObject([{ answer, forAll: false }]);
    });
  }

  for (const [letter, answer] of [
    ['Y', 'replace'],
    ['N', 'skip'],
  ] as const) {
    test(`on a locked item the letter ${letter} sends ${answer}`, async ({ page }) => {
      await openAsking(page, questions.protectedLocked, titles.protectedLocked, closing);

      await page.keyboard.press(letter);

      await expect.poll(() => answersSent(page)).toHaveLength(1);
      expect(await answersSent(page)).toMatchObject([{ answer, forAll: false }]);
    });
  }

  test('Enter on a locked item sends No', async ({ page }) => {
    await openAsking(page, questions.protectedLocked, titles.protectedLocked, closing);

    await page.keyboard.press('Enter');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'skip' }]);
  });

  test('Tab goes through answers of two rows as they are read', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    const dialog = await openAsking(page, questions.conflictEveryAnswer, titles.conflict, closing);
    const answers = dialog.locator('.mk-question-answers > button');
    // Where they are laid out: the question still moves as it enters, which a rectangle of the screen would show.
    const places = await answers.evaluateAll((all) =>
      all.filter((each) => each instanceof HTMLElement).map((each) => ({ left: each.offsetLeft, top: each.offsetTop })),
    );
    const read = places
      .map(({ left, top }, at) => ({ at, left, top }))
      .sort((one, other) => one.top - other.top || one.left - other.left)
      .map(({ at }) => at);
    expect(new Set(places.map(({ top }) => top)).size).toBe(2);
    await answers.nth(read[0] ?? -1).focus();

    for (const at of read.slice(1)) {
      await page.keyboard.press('Tab');
      await expect(answers.nth(at)).toBeFocused();
    }
  });

  test('A toggles "for all" and the answer carries it', async ({ page }) => {
    const dialog = await openAsking(page, questions.conflict, titles.conflict, closing);
    const forAll = dialog.getByRole('checkbox', { name: 'Do the same for the remaining items' });

    await page.keyboard.press('A');
    await expect(forAll).toBeChecked();
    await page.keyboard.press('K');

    await expect.poll(() => answersSent(page)).toHaveLength(1);
    expect(await answersSent(page)).toMatchObject([{ answer: 'keep-both', forAll: true }]);
  });

  test('a refused field shows its text and keeps the typed values', async ({ page }) => {
    const dialog = await openAsking(page, questions.form, titles.form, { answerQuestion: refusing(nameTaken) });
    const name = dialog.getByRole('textbox', { name: 'Name' });

    await expect(name).toBeFocused();
    await page.keyboard.type('Photos');
    await page.keyboard.press('Enter');

    await expect(dialog.getByText('“Photos” is already taken here.')).toBeVisible();
    await expect(name).toHaveAttribute('aria-invalid', 'true');
    await expect(name).toHaveValue('Photos');
    await expect(dialog).toBeVisible();
    await expect(page.locator('.mk-notice')).toHaveCount(0);
    expect(await answersSent(page)).toHaveLength(1);
  });

  // The panels hold no focusable list (the keys go to the page), so the focus returns to what had it before the dialog.
  test('the focus returns to what had it after the dialog closes', async ({ page }) => {
    await openBrowse(page, { getDictionary: askingDictionary(), ...closing });
    const gear = page.getByRole('button', { exact: true, name: 'Settings' });
    await gear.focus();
    await pushEvent(page, asked(questions.trash));
    const dialog = page.getByRole('dialog', { name: titles.trash });
    await expect(dialog.getByRole('button', { name: 'Move to the Trash' })).toBeFocused();

    await page.keyboard.press('Escape');

    await expect(dialog).toBeHidden();
    await expect(gear).toBeFocused();
  });
});
