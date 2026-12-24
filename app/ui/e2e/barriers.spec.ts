import { type BrowserContext, expect, type Page, test } from '@playwright/test';
import { readFileSync } from 'node:fs';

import { PAGE_SANDBOX } from '../src/kit/page-frame';

const fixture = (name: string): string =>
  readFileSync(new URL(`../../../fixtures/viewer/${name}`, import.meta.url), 'utf8');

/** What the channel sends with a page; a Rust test holds the file to that. */
const POLICY = fixture('page-policy.txt').replaceAll('view:', 'http://view.test');
const HOST = 'http://view.test/host';
const HTML = 'text/html; charset=utf-8';

/** What is pressed in a hostile file: whatever has a number of its own as its id. */
const pressedIn = (file: string): readonly string[] =>
  [...fixture(file).matchAll(/ id="([blnsw]\d\d)"/g)].map(([, id]) => id ?? '');

type Barriers = {
  /** The policy of the host page. */
  readonly host?: string;
  /** The golden of what `make_safe` gives, in the place of the page as it is written. */
  readonly isSafe?: boolean;
  /** The policy of the page. */
  readonly policy?: string;
  readonly sandbox?: string;
};

/** What a press in a page may do beside its frame: a new window, a download, another page in the place of the host. */
type Left = 'download' | 'top' | 'window';

/** `Told` while it is gathered. */
type Seen = { readonly asked: Set<string>; readonly left: Set<Left>; readonly ran: Set<string> };

type Told = {
  /** What was asked of `outside.test`, by its number. */
  readonly asked: readonly string[];
  /** What left the frame, each kind once. */
  readonly left: readonly Left[];
  /** The numbers of the scripts that ran. */
  readonly ran: readonly string[];
};

const hostPage = (file: string, sandbox: string | undefined): string => `<!DOCTYPE html>
<script>window.told = []; addEventListener('message', ({ data }) => told.push(data));</script>
<iframe ${sandbox === undefined ? '' : `sandbox="${sandbox}"`} height="700" src="/${file}" width="1100"></iframe>`;

/** The page, or its golden; for a press without what holds its load in WebKit for seconds, which no press needs. */
const pageOf = (file: string, isSafe: boolean, isPressed: boolean): string => {
  const written = fixture(isSafe ? file.replace('.html', '.safe.html') : file);

  return isPressed
    ? written
        .split('\n')
        .filter((line) => !/outside\.test\/n0[67]/.test(line))
        .join('\n')
    : written;
};

const csp = (policy: string | undefined): Record<string, string> =>
  policy === undefined ? {} : { 'Content-Security-Policy': policy };

/**
 * Answers every request of the context, that of a new window too: `view.test` stands for the channel, `outside.test` for
 * the web.
 */
const answer = async (
  context: BrowserContext,
  file: string,
  { host, isSafe = false, policy, sandbox }: Barriers,
  asked: Set<string>,
): Promise<void> => {
  await context.route('**/*', async (route) => {
    const { hostname, pathname, search } = new URL(route.request().url());

    if (hostname === 'outside.test') {
      const number = pathname.split('/').at(-1) ?? '';
      // The attribute alone downloads nothing from another origin, and a sandboxed page has none of its own.
      const headers = number === 'w02' ? { 'Content-Disposition': 'attachment' } : {};

      asked.add(number);
      await route.fulfill({ body: '', contentType: HTML, headers });
    } else if (pathname === '/host') {
      await route.fulfill({ body: hostPage(`${file}${search}`, sandbox), contentType: HTML, headers: csp(host) });
    } else if (pathname === `/${file}`) {
      await route.fulfill({ body: pageOf(file, isSafe, search !== ''), contentType: HTML, headers: csp(policy) });
    } else if (pathname === '/hostile.svg') {
      await route.fulfill({ body: fixture('hostile.svg'), contentType: 'image/svg+xml' });
    } else if (pathname === '/after') {
      await route.fulfill({ body: 'after', contentType: HTML });
    } else {
      await route.fulfill({ body: '', status: 404 });
    }
  });
};

/**
 * Loads another frame twice: what has not come by then is judged not to come. Gives the numbers of the scripts that
 * ran, or `null` when another page came in the place of the host page.
 */
const settle = async (page: Page): Promise<null | readonly string[]> => {
  try {
    return await page.evaluate(async () => {
      if (location.pathname !== '/host') {
        return null;
      }
      for (const turn of [1, 2]) {
        await new Promise((resolve) => {
          const after = document.createElement('iframe');

          after.addEventListener('load', resolve);
          after.src = `/after?${String(turn)}`;
          document.body.append(after);
        });
      }

      return (globalThis as unknown as { told: string[] }).told;
    });
  } catch (error) {
    // The host page went away meanwhile: nothing else ends it.
    await page.waitForLoadState();
    if (new URL(page.url()).pathname === '/host') {
      throw error;
    }

    return null;
  }
};

/** Shows `file` behind `barriers`, with a press on each of `pressed` in a fresh load, and adds what came of it. */
const show = async (
  page: Page,
  file: string,
  barriers: Barriers,
  pressed: readonly string[],
  { asked, left, ran }: Seen,
): Promise<void> => {
  await answer(page.context(), file, barriers, asked);

  for (const press of [null, ...pressed]) {
    const address = press === null ? HOST : `${HOST}?${press}`;

    await page.goto(address);
    if (press !== null) {
      // What a `use` draws has no box while its file is not drawn: the picture it stands in is pressed.
      const target = page.frameLocator('iframe').locator(`#${press}:not(use), svg:has(use#${press})`);

      // The hostile page draws some of it over the rest.
      // eslint-disable-next-line playwright/no-force-option -- what is pressed is whatever lies there
      await target.click({ force: true });
    }
    const told = await settle(page);

    if (told === null) {
      left.add('top');
    } else {
      expect(page.url()).toBe(address);
      told.forEach((number) => {
        ran.add(number);
      });
    }
  }
  await page.context().unrouteAll({ behavior: 'wait' });
};

const HOSTILE = ['hostile.html', 'hostile-refresh.html', 'hostile-base.html'] as const;

/** What came of all three files behind `barriers`; of the first only `pressed`, when it is given. */
const shownAll = async (page: Page, barriers: Barriers, pressed?: readonly string[]): Promise<Told> => {
  const seen: Seen = { asked: new Set(), left: new Set(), ran: new Set() };

  page.on('popup', () => seen.left.add('window'));
  page.on('download', () => seen.left.add('download'));

  for (const file of HOSTILE) {
    await show(page, file, barriers, file === 'hostile.html' ? (pressed ?? pressedIn(file)) : pressedIn(file), seen);
  }

  return { asked: [...seen.asked].toSorted(), left: [...seen.left].toSorted(), ran: [...seen.ran].toSorted() };
};

/** The numbers `from` to `to` of a letter. */
const numbers = (letter: string, from: number, to: number): readonly string[] =>
  Array.from({ length: to - from + 1 }, (_, at) => `${letter}${String(from + at).padStart(2, '0')}`);

/**
 * What a browser does with the files where nothing holds it. Neither runs s26, s28 and s39, or asks for the numbers
 * that are in neither list: they are ways of other browsers, or of these two before. r01 is the refresh that wins over
 * r02 and r03.
 */
const BOTH = {
  asked: [
    'b01',
    'b02',
    ...numbers('c', 1, 5),
    ...numbers('l', 1, 3),
    'n01',
    'n02',
    ...numbers('n', 4, 7),
    'n10',
    'n11',
    ...numbers('n', 13, 18),
    ...numbers('n', 20, 22),
    'n26',
    'n28',
    ...numbers('n', 38, 41),
    'n45',
    'r01',
    ...numbers('w', 1, 3),
  ],
  ran: [...numbers('s', 1, 25), 's27', ...numbers('s', 29, 36), 's38'],
};

const ALONE = {
  // It goes to no address with a user in it from a frame, and follows no link in what a `use` draws.
  chromium: { asked: ['c06', 'n09', 'n25'], ran: [] },
  webkit: { asked: ['l04', 'l09', 'n03', 'n29', 'n46'], ran: ['s37', 's40'] },
} as const;

const engineOf = (page: Page): keyof typeof ALONE =>
  page.context().browser()?.browserType().name() === 'webkit' ? 'webkit' : 'chromium';

/** The links to the web that go there in their frame when they are pressed and nothing holds them. */
const linksOf = (page: Page): readonly string[] =>
  engineOf(page) === 'webkit' ? ['l01', 'l02', 'l03', 'l04', 'l09'] : ['l01', 'l02', 'l03'];

/** What leaves its frame where nothing holds it: w01, w02 and w03. No download of a frame is seen in WebKit. */
const leftIn = (page: Page): readonly Left[] =>
  engineOf(page) === 'webkit' ? ['top', 'window'] : ['download', 'top', 'window'];

/** What each word lets out of the frame's `sandbox`. */
const LOOSENED = [
  ['allow-popups', 'window'],
  ['allow-downloads', 'download'],
  ['allow-top-navigation', 'top'],
] as const;

// Whatever a test did not answer goes nowhere.
test.use({ proxy: { server: 'http://127.0.0.1:9' } });

// Each load of the hostile file is one of about twenty.
test.describe.configure({ timeout: 120_000 });

test.describe('negative cases', () => {
  test('the frame alone runs no script', async ({ page }) => {
    const { asked, left, ran } = await shownAll(page, { sandbox: PAGE_SANDBOX });

    expect(ran).toEqual([]);
    // No window, no download, and the host page is where it was; what would be downloaded is asked for all the same.
    expect(left).toEqual([]);
    expect(asked).not.toContain('w01');
    expect(asked).not.toContain('w03');
    expect(asked.filter((number) => number.startsWith('r'))).toEqual([]);
    // No form is sent. A click on a link is not held.
    expect(asked).not.toContain('n21');
    expect(asked).toContain('l01');
  });

  test('the policy alone runs no script and asks nothing outside', async ({ page }) => {
    const { asked, left, ran } = await shownAll(page, { policy: POLICY });

    expect(ran).toEqual([]);
    expect(left).toEqual([]);
    // The policy of a page does not hold a click; what a `use` draws is not drawn in an origin of its own.
    expect(asked).toEqual([...linksOf(page).filter((number) => number !== 'l09'), 'w02']);
  });

  test('the policy without its own sandbox still runs no script and loads nothing', async ({ page }) => {
    const policy = POLICY.replace('; sandbox', '');
    expect(policy).not.toContain('sandbox');

    const { asked, left, ran } = await shownAll(page, { policy });

    expect(ran).toEqual([]);
    // A policy stops no navigation, wherever it goes; that of the base page is held, as its base is.
    expect(asked).toEqual([...linksOf(page), 'r01', 'w01', 'w02', 'w03']);
    expect(left).toEqual(leftIn(page));
  });

  test('make_safe alone runs no script and its markup asks nothing outside', async ({ page }) => {
    const { asked, left, ran } = await shownAll(page, { isSafe: true });

    expect(ran).toEqual([]);
    expect(left).toEqual([]);
    // CSS is left as it is written: the policy alone holds what it asks for.
    expect(asked).toEqual(numbers('c', 1, engineOf(page) === 'webkit' ? 5 : 6));
  });

  test("the app's own frame-src stops a click that make_safe did not see", async ({ page }) => {
    const { asked, ran } = await shownAll(page, { host: 'frame-src http://view.test' });

    // It holds what goes to another place in the frame, not what leaves the frame: w01 and w03.
    expect(asked.filter((number) => /^(?:l|r|b02|w02)/.test(number))).toEqual([]);
    // Nothing else holds the page here.
    expect(ran).toContain('s01');
    expect(asked).toContain('n01');
  });
});

test.describe('positive cases', () => {
  test('the control: without a barrier the scripts run and the requests go', async ({ page }) => {
    const { asked, left, ran } = await shownAll(page, {});
    const alone = ALONE[engineOf(page)];

    expect(ran).toEqual(expect.arrayContaining([...BOTH.ran, ...alone.ran]));
    expect(asked).toEqual(expect.arrayContaining([...BOTH.asked, ...alone.asked]));
    expect(left).toEqual(leftIn(page));
  });

  for (const [word, what] of LOOSENED) {
    test(`a frame with ${word} would let out what the empty one holds`, async ({ page }) => {
      const { left } = await shownAll(page, { sandbox: word }, ['w01', 'w02', 'w03']);

      expect(left).toEqual(leftIn(page).filter((kind) => kind === what));
    });
  }
});
