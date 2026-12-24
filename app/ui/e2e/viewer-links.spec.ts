import { expect, type Locator, type Page, test } from '@playwright/test';

import type { Block, Inline, QuestionView, ViewerRequest, ViewerView } from '../src/ipc/bindings.generated';

import { addressQuestion } from '../src/test/questions';
import { answering, pushEvent, viewing } from './core-mock';
import { browseSnapshot, NOTES } from './fixtures/browse';
import { linked, linking } from './fixtures/documents';
import { asked, askingDictionary, closed } from './fixtures/questions';
import { argsOf, openBrowse, pressTab, settled } from './open-browse';

const TITLE = 'Open in your browser?';
const BELOW = 'The address goes on below.';
const titleOf = (address: string): string => (address.startsWith('mailto:') ? 'Write a mail?' : TITLE);
/** A word of four Hebrew letters and a slash. */
const HEBREW = '\u05E9\u05DC\u05D5\u05DD/';
const ADDRESS = 'https://ok.example/a?b=c#d';

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const sheet = (page: Page, name = 'notes.txt'): Locator => viewer(page).getByRole('document', { name });
const link = (page: Page, name: string): Locator => sheet(page).getByRole('link', { name });

/** What the window asked of the core about the viewer, but for the opening. */
const requests = async (page: Page): Promise<readonly ViewerRequest[]> =>
  (await argsOf(page, 'viewer'))
    .map((args) => (args as { readonly request: ViewerRequest }).request)
    .filter(({ kind }) => kind !== 'open');

const show = (page: Page, view: ViewerView): Promise<void> => pushEvent(page, { type: 'viewer-changed', viewer: view });

const open = async (page: Page, view: ViewerView = linking): Promise<void> => {
  await openBrowse(
    page,
    {
      answerQuestion: answering(null, [closed(1)]),
      getDictionary: askingDictionary(),
      moveCursor: null,
      updateSetting: null,
      viewer: viewing(view),
    },
    { snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(sheet(page)).toBeFocused();
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

/** Shows the question of an address, once it stands still; `name` is its title. */
const ask = async (page: Page, view: QuestionView, name = TITLE): Promise<Locator> => {
  await pushEvent(page, asked(view));
  const dialog = page.getByRole(view.danger === null ? 'dialog' : 'alertdialog', { name });
  await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await dialog.evaluate((element) =>
    Promise.all(element.getAnimations({ subtree: true }).map((each) => each.finished)),
  );

  return dialog;
};

/** How many lines' height of `text` is seen from its first one on, in px. */
const seenFromItsStart = (text: Locator): Promise<number> =>
  text.evaluate((element) => {
    const part = element.parentElement?.getBoundingClientRect();
    const box = element.getBoundingClientRect();

    return part === undefined || box.top < part.top ? 0 : Math.min(box.bottom, part.bottom) - box.top;
  });

/** How much of `text` is beside what scrolls, in px. */
const beside = (text: Locator): Promise<number> =>
  text.evaluate(({ parentElement: part }) => (part === null ? -1 : part.scrollWidth - part.clientWidth));

/** A link that lies where the middle of `at` was. */
const putLinkUnder = async (page: Page, at: { readonly x: number; readonly y: number }): Promise<void> => {
  await sheet(page).evaluate((element, { y }) => {
    // One of its lines that goes over the whole width.
    const rect = element.querySelectorAll('[role=link]')[2]?.getClientRects()[2];

    element.scrollTop += (rect?.top ?? 0) + (rect?.height ?? 0) / 2 - y;
  }, at);
  const isLink = await page.evaluate(
    ({ x, y }) => document.elementFromPoint(x, y)?.closest('[role=link]') !== null,
    at,
  );
  expect(isLink).toBe(true);
};

/** The document with `blocks` alone. */
const documentOf = (blocks: (before: readonly Block[]) => readonly Block[]): ViewerView => {
  if (linking.body.kind !== 'markdown') {
    throw new Error('the fixture is a document');
  }
  const { document } = linking.body;

  return { ...linking, body: { ...linking.body, document: { ...document, blocks: [...blocks(document.blocks)] } } };
};

const linkOf = (number: number, words: string): Inline => ({
  here: null,
  inlines: [{ kind: 'text', text: words }],
  kind: 'link',
  link: number,
});

/** Its links are far enough down to be scrolled to any place, and go over the whole width. */
const LINKS_BELOW = documentOf((blocks) => {
  const words = 'the page of the ferry, which goes on over the whole of the line and further '.repeat(6);
  const wide: Block = { inlines: [0, 1, 2].map((number) => linkOf(number, words)), kind: 'paragraph' };

  return [...blocks.slice(2, 30), wide, ...blocks.slice(30)];
});

const IN_A_SUMMARY = documentOf(() => [{ blocks: [], kind: 'details', summary: [linkOf(5, 'the timetable')] }]);

/** Waits until the question on screen was there for longer than a press has to wait. */
const waitUntilSeen = async (page: Page): Promise<void> => {
  const end = await page.evaluate(() => performance.now() + 600);
  await page.waitForFunction((time) => performance.now() > time, end);
};

/** The second press of a double one, as the system counts it. */
const pressSecond = async (page: Page): Promise<void> => {
  await page.mouse.down({ clickCount: 2 });
  await page.mouse.up({ clickCount: 2 });
};

const topOf = (page: Page): Promise<number> => sheet(page).evaluate((element) => element.scrollTop);

test.describe('negative cases', () => {
  test('a press on a web link asks the core alone, and nothing outside', async ({ context, page }) => {
    await open(page);
    const [outside, pages]: [string[], string[]] = [[], []];
    const address = page.url();
    context.on('page', (opened) => pages.push(opened.url()));
    page.on('request', (request) => outside.push(request.url()));
    const ferry = link(page, 'the page of the ferry');

    await ferry.click();
    await ferry.click({ button: 'middle' });
    await ferry.click({ modifiers: ['Meta'] });
    await ferry.click({ button: 'right' });
    await settled(page);

    const follow = { kind: 'follow', link: 2, viewer: 1 };
    expect(await requests(page)).toEqual([follow, follow]);
    expect([outside, pages, page.url()]).toEqual([[], [], address]);
    await expect(page.locator('[href]:not(link)')).toHaveCount(0);
  });

  test('Enter cancels the question over the viewer, and the document is still there', async ({ page }) => {
    await open(page);
    await link(page, 'the page of the ferry').click();
    await pushEvent(page, asked(addressQuestion(ADDRESS)));
    const dialog = page.getByRole('dialog', { name: TITLE });
    await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeFocused();
    await expect(dialog.getByText(ADDRESS, { exact: true })).toBeVisible();

    await page.keyboard.press('Enter');

    await expect(dialog).toBeHidden();
    expect(await argsOf(page, 'answer_question')).toMatchObject([{ answer: 'cancel' }]);
    await expect(sheet(page)).toBeFocused();
    expect((await requests(page)).map(({ kind }) => kind)).toEqual(['follow']);
  });

  test('a very long address is all there, on the lines it takes', async ({ page }) => {
    await open(page);
    const address = `https://ok.example/${'a-long-part-without-an-end'.repeat(76)}`;
    await pushEvent(page, asked(addressQuestion(address)));
    const drawn = page.getByRole('dialog', { name: TITLE }).getByText(address, { exact: true });
    await expect(drawn).toBeVisible();

    const isWhole = await drawn.evaluate(
      (element) => element.scrollWidth <= element.clientWidth && element.scrollHeight <= element.clientHeight,
    );

    expect(isWhole).toBe(true);
    await drawn.evaluate((element) => {
      element.scrollIntoView({ block: 'end' });
    });
    // The answers never leave the window for it.
    await expect(page.getByRole('button', { name: 'Open' })).toBeInViewport({ ratio: 1 });
  });

  for (const [what, address, host, title] of [
    ['one address of 2 048 characters', `https://ok.example/${'a'.repeat(2_048 - 19)}`, null, TITLE],
    [
      'the same host 204 times',
      `mailto:${Array.from({ length: 204 }, () => 'a@\u044F.\u0440\u0444').join(',')}`,
      'xn--41a.xn--p1ai',
      'Write a mail?',
    ],
    [
      'as many hosts as an address holds',
      `mailto:${Array.from({ length: 145 }, (_, at) => `a@\u044F${String(at)}.\u0440\u0444`).join(',')}`,
      Array.from({ length: 145 }, (_, at) => `xn--${String(at)}-8kc.xn--p1ai`).join(', '),
      'Write a mail?',
    ],
  ] as const) {
    test(`the question is in view in the least window, whatever it names: ${what}`, async ({ page }) => {
      await page.setViewportSize({ height: 600, width: 900 });
      await open(page);

      const dialog = await ask(page, addressQuestion(address, host), title);

      for (const each of [
        dialog.getByRole('heading', { name: title }),
        dialog.getByRole('button', { exact: true, name: 'Open' }),
        dialog.getByRole('button', { name: 'Cancel' }),
      ]) {
        await expect(each).toBeInViewport({ ratio: 1 });
      }
      // Five lines of it at least.
      expect(await seenFromItsStart(dialog.getByText(address, { exact: true }))).toBeGreaterThan(100);
      const last = dialog.getByText(host ?? address);
      await last.evaluate((element) => {
        element.scrollIntoView({ block: 'end' });
      });
      const isEndReached = await last.evaluate(
        (element) =>
          element.getBoundingClientRect().bottom <= (element.parentElement?.getBoundingClientRect().bottom ?? 0),
      );
      expect(isEndReached).toBe(true);
    });
  }

  test('a short address says nothing of what is below it', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await open(page);

    const dialog = await ask(page, addressQuestion(ADDRESS));
    await settled(page);

    await expect(dialog.getByText(BELOW)).toHaveCount(0);
  });

  for (const [what, address, host, height] of [
    [
      'a host that is not ASCII',
      `https://\u044F\u043D\u0434\u0435\u043A\u0441.example/${'a/b'.repeat(560)}?to=evil`,
      'xn--d1acpjx3f.example',
      600,
    ],
    ['many spaces', `mailto:a@ok.example?subject=Hello${' '.repeat(1_800)}&bcc=evil@bad.example`, null, 600],
    ['a line that ends', `mailto:a@ok.example?subject=${'word%20'.repeat(261)}&bcc=evil@bad.example`, null, 611],
  ] as const) {
    test(`a question says that its address goes on below, until its end is in view: ${what}`, async ({ page }) => {
      await page.setViewportSize({ height, width: 900 });
      await open(page);
      const dialog = await ask(page, addressQuestion(address, host), titleOf(address));
      const part = dialog.getByRole('group', { name: 'Address' });
      const below = dialog.getByText(BELOW);

      await expect(below).toBeInViewport({ ratio: 1 });
      await expect(below).toBeVisible();
      await expect(part).toHaveAccessibleDescription(BELOW);
      await expect(part.getByText(BELOW)).toHaveCount(0);
      const before = await dialog.boundingBox();
      const place = await part.boundingBox();

      await part.evaluate((element) => {
        element.scrollTop = element.scrollHeight;
      });
      await expect(below).toBeHidden();
      await expect(part).toHaveAccessibleDescription('');
      expect([await dialog.boundingBox(), await part.boundingBox()]).toEqual([before, place]);

      await part.evaluate((element) => {
        element.scrollTop -= 40;
      });
      await expect(below).toBeVisible();
    });
  }

  test('the line of what is below follows the size of the window', async ({ page }) => {
    await page.setViewportSize({ height: 900, width: 900 });
    await open(page);
    const dialog = await ask(page, addressQuestion(`https://ok.example/${'a'.repeat(2_048 - 19)}`));
    const below = dialog.getByText(BELOW);
    await expect(below).toHaveCount(0);

    await page.setViewportSize({ height: 600, width: 900 });
    await expect(below).toBeVisible();
    await page.setViewportSize({ height: 900, width: 900 });

    await expect(below).toHaveCount(0);
  });

  test('the ASCII form of a host is whole in view beside the longest address', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await open(page);
    const address = `https://\u0430.example/${'a'.repeat(2_048 - 19)}`;
    const host = `xn--${'abcdefg-hi.'.repeat(23).slice(0, 249)}`;

    const dialog = await ask(page, addressQuestion(address, host));

    for (const each of [
      dialog.getByRole('heading', { name: TITLE }),
      dialog.getByText(host),
      dialog.getByRole('button', { exact: true, name: 'Open' }),
      dialog.getByRole('button', { name: 'Cancel' }),
    ]) {
      await expect(each).toBeInViewport({ ratio: 1 });
    }
    const drawn = dialog.getByText(address, { exact: true });
    expect(await seenFromItsStart(drawn)).toBeGreaterThan(100);
    expect(await drawn.evaluate((element) => element.parentElement?.textContent)).toBe(address);
  });

  for (const [what, address, title] of [
    [
      'a mail with a bcc between',
      `mailto:a@ok.example?subject=${HEBREW.repeat(30)}&bcc=evil@bad.example&body=${HEBREW.repeat(30)}`,
      'Write a mail?',
    ],
    ['a path', `https://ok.example/${HEBREW.repeat(180)}`, TITLE],
  ] as const) {
    test(`no part of a Hebrew address is beside the view: ${what}`, async ({ page }) => {
      await page.setViewportSize({ height: 600, width: 900 });
      await open(page);

      const dialog = await ask(page, addressQuestion(address), title);

      expect(await beside(dialog.getByText(address, { exact: true }))).toBe(0);
    });
  }

  test('the spaces of an address take their place', async ({ page }) => {
    await open(page);
    const address = `https://ok.example/a${' '.repeat(700)}b`;

    const dialog = await ask(page, addressQuestion(address));

    const drawn = dialog.getByText('https://ok.example/a');
    expect(await beside(drawn)).toBe(0);
    // More than two lines.
    expect(await drawn.evaluate((element) => element.clientHeight)).toBeGreaterThan(100);
  });

  test('the second press of a double one on a link does not answer Open', async ({ page }) => {
    await open(page, LINKS_BELOW);
    const dialog = await ask(page, addressQuestion(ADDRESS));
    const box = await dialog.getByRole('button', { exact: true, name: 'Open' }).boundingBox();
    const at = { x: (box?.x ?? 0) + (box?.width ?? 0) / 2, y: (box?.y ?? 0) + (box?.height ?? 0) / 2 };
    await page.keyboard.press('Escape');
    await expect(dialog).toBeHidden();
    await putLinkUnder(page, at);
    const before = await argsOf(page, 'answer_question');

    await page.mouse.click(at.x, at.y);
    await expect.poll(async () => (await requests(page)).at(-1)).toEqual({ kind: 'follow', link: 2, viewer: 1 });
    await pushEvent(page, asked(addressQuestion(ADDRESS, null, 2)));
    await expect(dialog).toBeVisible();
    // At once; and once more, as where the system is set to wait long for the second one.
    await pressSecond(page);
    await waitUntilSeen(page);
    await pressSecond(page);
    await settled(page);

    expect(await argsOf(page, 'answer_question')).toEqual(before);
    await expect(dialog).toBeVisible();
  });

  test('a held Enter follows a link and answers nothing of the question', async ({ page }) => {
    await open(page);
    await pressTab(page);
    await expect(link(page, 'the notes of the way')).toBeFocused();

    await page.keyboard.down('Enter');
    await ask(page, addressQuestion(ADDRESS));
    await page.keyboard.down('Enter');
    await page.keyboard.down('Enter');
    await page.keyboard.up('Enter');
    await settled(page);

    expect(await argsOf(page, 'answer_question')).toEqual([]);
    await page.keyboard.press('Enter');
    await expect.poll(() => argsOf(page, 'answer_question')).toMatchObject([{ answer: 'cancel' }]);
  });

  test('words of a link that are selected by a drag follow nothing', async ({ browserName, page }) => {
    // Chromium selects no words by a drag that begins on what takes the focus; the app's web view is WebKit.
    // eslint-disable-next-line playwright/no-skipped-test -- see above
    test.skip(browserName === 'chromium', 'nothing is selected there');
    await open(page);
    const box = await link(page, 'the notes of the way').boundingBox();
    const at = { x: (box?.x ?? 0) + 10, y: (box?.y ?? 0) + 8 };

    await page.mouse.move(at.x, at.y);
    await page.mouse.down();
    await page.mouse.move(at.x + 80, at.y, { steps: 8 });
    await page.mouse.up();
    await settled(page);

    expect(await page.evaluate(() => window.getSelection()?.toString() ?? '')).not.toBe('');
    expect(await requests(page)).toEqual([]);
  });

  test('⌘[ where no link led is no key of the panel under the viewer', async ({ page }) => {
    await open(page);

    await page.keyboard.press('Meta+[');
    await settled(page);

    expect([await requests(page), await argsOf(page, 'go_back')]).toEqual([[], []]);
    await expect(viewer(page).getByRole('button', { name: 'Back' })).toHaveCount(0);
  });
});

test.describe('positive cases', () => {
  test('the keys reach the end of a long address, and Enter there cancels', async ({ page }) => {
    await page.setViewportSize({ height: 600, width: 900 });
    await open(page);
    const dialog = await ask(page, addressQuestion(`https://ok.example/${'a'.repeat(2_048 - 19)}`));
    const part = dialog.getByRole('group', { name: 'Address' });

    // The question's own Tab, by the close button.
    await page.keyboard.press('Tab');
    await page.keyboard.press('Tab');
    await expect(part).toBeFocused();
    await expect(page).toHaveScreenshot(['modern', 'viewer-link-question-long.png']);
    await page.keyboard.press('End');
    await expect
      .poll(() => part.evaluate((element) => element.scrollHeight - element.clientHeight - element.scrollTop))
      .toBeLessThan(1);
    expect(await argsOf(page, 'answer_question')).toEqual([]);
    await page.keyboard.press('Enter');

    await expect.poll(() => argsOf(page, 'answer_question')).toMatchObject([{ answer: 'cancel' }]);
  });

  test('Open answers to a press once the question was there for a while, and to a key', async ({ page }) => {
    await open(page);
    let number = 0;

    for (const answer of [
      (button: Locator): Promise<void> => button.click(),
      async (button: Locator): Promise<void> => {
        await button.focus();
        await page.keyboard.press('Enter');
      },
      async (button: Locator): Promise<void> => {
        await button.focus();
        await page.keyboard.press('Space');
      },
    ]) {
      number += 1;
      const dialog = await ask(page, addressQuestion(ADDRESS, null, number));
      await waitUntilSeen(page);

      await answer(dialog.getByRole('button', { exact: true, name: 'Open' }));

      await expect
        .poll(async () => (await argsOf(page, 'answer_question')).length, { message: String(number) })
        .toBe(number);
      expect((await argsOf(page, 'answer_question')).at(-1)).toMatchObject({ answer: 'confirm', id: number });
      await pushEvent(page, closed(number));
      await expect(dialog).toBeHidden();
    }
  });

  test('a link in a summary is followed and does not open the details', async ({ page }) => {
    await open(page, IN_A_SUMMARY);

    await link(page, 'the timetable').click();
    await settled(page);

    expect(await requests(page)).toEqual([{ kind: 'follow', link: 5, viewer: 1 }]);
    await expect(sheet(page).locator('details')).not.toHaveAttribute('open');
  });

  test('a press on a link follows it though all is selected', async ({ page }) => {
    await open(page);
    await page.evaluate(() => {
      window.getSelection()?.selectAllChildren(document.querySelector('[role=document]') ?? document.body);
    });

    await link(page, 'the notes of the way').click();
    await settled(page);

    expect(await requests(page)).toEqual([{ kind: 'follow', link: 0, viewer: 1 }]);
  });

  test('Tab reaches a link and Enter follows it', async ({ page }) => {
    await open(page);

    await pressTab(page);
    await expect(link(page, 'the notes of the way')).toBeFocused();
    await page.keyboard.press('Enter');
    await settled(page);

    expect(await requests(page)).toEqual([{ kind: 'follow', link: 0, viewer: 1 }]);
    expect(await argsOf(page, 'open_entry')).toEqual([]);
  });

  test('a link into the document goes to its heading and asks for nothing', async ({ page }) => {
    await open(page);

    await link(page, 'what the weather was').click();

    await expect(sheet(page).getByRole('heading', { name: 'The weather' })).toBeInViewport();
    expect(await requests(page)).toEqual([]);
  });

  test('the words of a link are selected with the line', async ({ page }) => {
    await open(page);

    await sheet(page)
      .getByText('Read')
      .click({ clickCount: 3, position: { x: 4, y: 8 } });

    const selected = await page.evaluate(() => (window.getSelection()?.toString() ?? '').replaceAll(/\s+/gu, ' '));
    expect(selected).toContain('Read the notes of the way first, then what the weather was and the page');
  });

  test('back in the document by the button and by ⌘[ its place is the one that was left', async ({ page }) => {
    await open(page);
    let number = 2;

    for (const goBack of [
      (): Promise<void> => viewer(page).getByRole('button', { name: 'Back' }).click(),
      (): Promise<void> => page.keyboard.press('Meta+['),
    ]) {
      await sheet(page).evaluate((element) => {
        element.scrollTop = 700;
      });
      await settled(page);
      await show(page, { ...linked, origin: number, viewer: number });
      await expect(sheet(page, 'way.md')).toBeFocused();
      await goBack();
      await expect.poll(async () => (await requests(page)).at(-1)).toEqual({ kind: 'back', viewer: number });

      await show(page, { ...linking, viewer: number + 1 });

      await expect(sheet(page)).toBeFocused();
      await expect.poll(() => topOf(page)).toBe(700);
      number += 2;
    }
  });

  for (const scheme of ['light', 'dark'] as const) {
    test(`links, the question and the way back, in the ${scheme} system`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await open(page);
      await settled(page);
      await expect(page).toHaveScreenshot(['modern', `viewer-links-${scheme}.png`]);

      await pushEvent(
        page,
        asked(
          addressQuestion(
            `https://\u0430pple.example/${'a-long-way/'.repeat(12)}index.html?from=notes#start`,
            'xn--pple-43d.example',
          ),
        ),
      );
      const dialog = page.getByRole('alertdialog', { name: TITLE });
      await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeFocused();
      await dialog.evaluate((element) =>
        Promise.all(element.getAnimations({ subtree: true }).map((each) => each.finished)),
      );
      await expect(page).toHaveScreenshot(['modern', `viewer-link-question-${scheme}.png`]);
      await page.keyboard.press('Escape');
      await expect(dialog).toBeHidden();

      await show(page, linked);
      await expect(sheet(page, 'way.md')).toBeFocused();
      await settled(page);

      await expect(page).toHaveScreenshot(['modern', `viewer-link-back-${scheme}.png`]);
    });
  }
});
