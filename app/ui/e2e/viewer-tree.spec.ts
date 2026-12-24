import { expect, type Locator, type Page, test } from '@playwright/test';

import type { ViewerRequest } from '../src/ipc/bindings.generated';

import { treeing, viewing } from './core-mock';
import { browseSnapshot, NOTES } from './fixtures/browse';
import { DEEP_NODES, FEED_NODES, feedTree, noTree, THING_NODES, thingTree } from './fixtures/trees';
import { argsOf, openBrowse, settled } from './open-browse';

const viewer = (page: Page): Locator => page.getByRole('region', { name: 'Viewer' });
const tree = (page: Page): Locator => viewer(page).getByRole('tree', { name: 'Tree of thing.json' });
const row = (page: Page, words: string): Locator => tree(page).getByRole('treeitem', { exact: true, name: words });
const chosen = (page: Page): Locator => tree(page).locator('[data-cursor]');

const requests = async (page: Page): Promise<readonly ViewerRequest[]> =>
  (await argsOf(page, 'viewer')).map((args) => (args as { readonly request: ViewerRequest }).request);
const ofKind = async (page: Page, kind: ViewerRequest['kind']): Promise<readonly ViewerRequest[]> =>
  (await requests(page)).filter((request) => request.kind === kind);

const open = async (page: Page, answer: unknown = treeing(thingTree, THING_NODES)): Promise<void> => {
  await openBrowse(
    page,
    { answerQuestion: null, moveCursor: null, updateSetting: null, viewer: answer },
    { snapshot: browseSnapshot({}, NOTES.id) },
  );
  await expect(page.getByRole('region', { name: 'Left panel' }).getByRole('option', { selected: true })).toBeVisible();
  await page.keyboard.press('F3');
  await expect(viewer(page)).toBeVisible();
  await viewer(page).evaluate((element) => Promise.all(element.getAnimations().map((each) => each.finished)));
};

const find = async (page: Page, words: string): Promise<void> => {
  await page.keyboard.press('Meta+f');
  await viewer(page).getByRole('searchbox', { name: 'Find' }).fill(words);
  await page.keyboard.press('Enter');
};

test.describe('negative cases', () => {
  test('a file that is not valid is shown as text and says its line', async ({ page }) => {
    await open(page, viewing(noTree));

    await expect(viewer(page).getByText('Not valid JSON (line 3): shown as text.')).toBeVisible();
    await expect(viewer(page).getByRole('document', { name: 'thing.json' })).toBeFocused();
    await expect(viewer(page).getByRole('tab', { name: 'Tree' })).toHaveCount(0);
  });

  test('markup and a line end in a value are drawn as text, on one line', async ({ page }) => {
    await open(page);

    await expect(row(page, 'slogan: "<b onclick="alert(1)">bold</b>"')).toBeVisible();
    await expect(tree(page).locator('b')).toHaveCount(0);
    await expect(row(page, 'about: "two␊lines"')).toBeVisible();
  });

  test('only what is in view is in the document', async ({ page }) => {
    await open(page);
    await row(page, 'items: [2000]').getByTitle('Expand').click();
    await expect(row(page, '0: {2}')).toBeVisible();

    await page.keyboard.press('End');

    await expect(row(page, '1999: {2}')).toBeInViewport({ ratio: 1 });
    expect(await tree(page).getByRole('treeitem').count()).toBeLessThan(60);
  });

  test('its keys reach no panel, and ⌘L has nothing to go to', async ({ page }) => {
    await open(page);

    for (const key of ['ArrowDown', 'PageDown', 'End', 'ArrowRight', 'Home', 'ArrowLeft', 'Enter', 'Meta+l']) {
      await page.keyboard.press(key);
    }
    await settled(page);

    expect([await argsOf(page, 'move_cursor'), await argsOf(page, 'open_entry')]).toEqual([[], []]);
    await expect(viewer(page).getByRole('search')).toHaveCount(0);
    await expect(tree(page)).toBeFocused();
  });

  test('a deep row is moved in no further than the view is wide', async ({ page }) => {
    await open(page, treeing(thingTree, DEEP_NODES));
    await find(page, 'deepest');

    await expect(row(page, '0: "the deepest"')).toBeVisible();
    await expect(row(page, '0: "the deepest"')).toHaveAttribute('aria-level', '61');
    await expect(row(page, '0: "the deepest"').locator('.mk-tree-value')).toBeInViewport({ ratio: 1 });
  });
});

test.describe('positive cases', () => {
  test('the last of as many values as a tree may have is reached, and the wheel goes over rows without a hole', async ({
    page,
  }) => {
    const last = 1_999_998;
    await open(page, treeing(thingTree, last + 1));

    await page.keyboard.press('End');
    await expect(row(page, `${String(last)}: ${String(last)}`)).toBeInViewport({ ratio: 0.9 });
    await expect(chosen(page)).toHaveText(`${String(last)}: ${String(last)}`);
    await page.keyboard.press('ArrowUp');
    await expect(row(page, `${String(last - 1)}: ${String(last - 1)}`)).toBeInViewport({ ratio: 0.9 });

    await tree(page).hover();
    await page.mouse.wheel(0, -3_000);
    await expect(chosen(page)).toHaveCount(0);
    const { height = 0, y = 0 } = (await tree(page).boundingBox()) ?? {};
    const at = (from: number): Promise<null | string> =>
      page.evaluate(
        (point) => document.elementFromPoint(200, point)?.closest('[role="treeitem"]')?.getAttribute('data-at') ?? null,
        from,
      );
    await expect.poll(async () => Number(await at(y + height - 12)) - Number(await at(y + 12))).toBeGreaterThan(20);
    await expect.poll(() => at(y + height / 2)).not.toBeNull();

    await page.keyboard.press('Home');
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });
  });

  for (const scheme of ['light', 'dark'] as const) {
    test(`a tree, its cursor and what was found, in the ${scheme} system`, async ({ page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await open(page);
      await row(page, 'tags: [3]').getByTitle('Expand').click();
      await expect(row(page, '0: "wood"')).toBeVisible();
      await find(page, 'street');
      await expect(row(page, 'street: {2}')).toHaveAttribute('aria-selected', 'true');
      await row(page, 'founded: 1998').click();
      await expect(tree(page)).toBeFocused();
      await settled(page);

      await expect(page).toHaveScreenshot(['modern', `viewer-tree-${scheme}.png`]);
    });
  }

  test('an XML file is a tree whose elements, attributes and comments are told apart, and it folds', async ({
    page,
  }) => {
    await open(page, treeing(feedTree, FEED_NODES));
    const xml = viewer(page).getByRole('tree', { name: 'Tree of thing.xml' });
    const item = (words: string): Locator => xml.getByRole('treeitem', { exact: true, name: words });
    await expect(item('lang="en"')).toBeVisible();
    await expect(item('<!-- the news of the week -->')).toBeVisible();
    await expect(item('"Sailed at dawn.␊    Back by night."')).toBeVisible();

    await item('<a:entry> (2)').getByTitle('Expand').click();
    await expect(item('"Ships & <harbours>"')).toBeVisible();
    await expect(item('id="7"')).toBeVisible();
    await settled(page);
    await expect(page).toHaveScreenshot(['modern', 'viewer-tree-xml.png']);
    await page.keyboard.press('ArrowLeft');

    await expect(item('id="7"')).toHaveCount(0);
    await expect(item('<a:entry> (2)')).toBeVisible();
    expect(await ofKind(page, 'fold')).toMatchObject([
      { node: 3, open: true },
      { node: 3, open: false },
    ]);
  });

  test('a press on the sign opens a branch and folds it, and the focus stays in the tree', async ({ page }) => {
    await open(page);

    await row(page, 'address: {3}').getByTitle('Expand').click();
    await expect(row(page, 'city: "Lisbon"')).toBeVisible();
    await expect(tree(page)).toBeFocused();
    await expect(chosen(page)).toHaveAttribute('aria-expanded', 'true');
    await chosen(page).getByTitle('Collapse').click();

    await expect(row(page, 'city: "Lisbon"')).toHaveCount(0);
    expect(await ofKind(page, 'fold')).toMatchObject([
      { node: 2, open: true },
      { node: 2, open: false },
    ]);
  });

  test('the arrows and Enter open, go in, go out and fold', async ({ page }) => {
    await open(page);
    await row(page, 'address: {3}').click();

    await page.keyboard.press('ArrowRight');
    await expect(row(page, 'city: "Lisbon"')).toBeVisible();
    await page.keyboard.press('ArrowRight');
    await expect(chosen(page)).toHaveText('city: "Lisbon"');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('ArrowDown');
    await page.keyboard.press('Enter');
    await expect(row(page, 'number: 12')).toBeVisible();
    await page.keyboard.press('ArrowLeft');
    await expect(row(page, 'street: {2}')).toBeVisible();
    await page.keyboard.press('ArrowLeft');
    await expect(chosen(page)).toHaveText('address');
    await page.keyboard.press('ArrowLeft');

    await expect(chosen(page)).toHaveText('address: {3}');
    await expect(row(page, 'city: "Lisbon"')).toHaveCount(0);
  });

  test('a value in a folded branch far below is found, marked and in sight', async ({ page }) => {
    await open(page);

    await find(page, 'Needle');

    await expect(row(page, 'label: "the Needle is here"')).toBeInViewport({ ratio: 1 });
    await expect(tree(page).locator('[data-marked]')).toHaveCount(1);
    await expect(chosen(page)).toHaveText('label: "the Needle is here"');
  });

  test('a branch folded above the view leaves no hole, and the cursor on its row', async ({ page }) => {
    await open(page);
    await find(page, 'Needle');
    await expect(chosen(page)).toHaveText('label: "the Needle is here"');

    await page.keyboard.press('Escape');
    await expect(viewer(page).getByRole('search')).toHaveCount(0);
    await page.keyboard.press('ArrowLeft');
    await page.keyboard.press('ArrowLeft');
    await expect(chosen(page)).toHaveText('1500: {2}');
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });
    await page.keyboard.press('ArrowLeft');
    await expect(chosen(page)).toHaveText('items');
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });

    await expect(row(page, '0: {2}')).toBeVisible();
  });

  test('a value and all of it are copied', async ({ page }) => {
    await open(page);
    const copies = async (): Promise<readonly unknown[]> =>
      (await ofKind(page, 'copy')).flatMap((request) => (request.kind === 'copy' ? [request.what] : []));

    await row(page, 'founded: 1998').click();
    await page.keyboard.press('Meta+c');
    await expect(viewer(page).getByText('Copied')).toBeVisible();
    await page.keyboard.press('Meta+a');
    await page.keyboard.press('Meta+c');

    await expect.poll(copies).toEqual([{ kind: 'node', node: 11 }, { kind: 'all' }]);
  });

  test('the place, the folds and the cursor are there again after another mode', async ({ page }) => {
    await open(page);
    await row(page, 'items: [2000]').getByTitle('Expand').click();
    for (let pages = 0; pages < 4; pages += 1) {
      await page.keyboard.press('PageDown');
    }
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });
    const words = await chosen(page).textContent();

    await viewer(page).getByRole('tab', { name: 'Info' }).click();
    await expect(tree(page)).toHaveCount(0);
    await viewer(page).getByRole('tab', { name: 'Tree' }).click();

    await expect(chosen(page)).toHaveText(words ?? '');
    await expect(chosen(page)).toBeInViewport({ ratio: 1 });
  });
});
