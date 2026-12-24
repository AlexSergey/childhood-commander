import { expect, type Frame, type Page, test } from '@playwright/test';

import { guardClipboard } from './clipboard-guard';
import { openBrowse, takenKeys, watchKeys } from './open-browse';

// The clipboard of this Mac is never read or written here to see that it stayed. What is looked at are the events: a key
// whose default is stopped by the end of its way does nothing in the browser. Nothing is ever selected, and a listener
// of the test's own stops the key once it has looked, so that a guard that is broken writes nothing either.
const CHORDS = ['Meta+c', 'Meta+x', 'Meta+v', 'Shift+Meta+c'];

type Looked = { readonly events: string[]; readonly stopped: boolean[] };

/** Looks at each chord in every document from now on, after all that hear it, and at what the browser made of it. */
const lookOn = (page: Page): Promise<unknown> =>
  page.addInitScript(() => {
    const looked: { events: string[]; stopped: boolean[] } = { events: [], stopped: [] };
    // The page may have an answer of its own on the event.
    const isStopped = Object.getOwnPropertyDescriptor(Event.prototype, 'defaultPrevented');

    Object.defineProperty(window, '__looked', { value: looked });
    window.addEventListener('keydown', (event) => {
      if (event.metaKey && ['c', 'v', 'x'].includes(event.key.toLowerCase())) {
        looked.stopped.push(isStopped?.get?.call(event) === true);
        Event.prototype.preventDefault.call(event);
      }
    });
    for (const type of ['beforecopy', 'beforecut', 'copy', 'cut', 'paste']) {
      window.addEventListener(
        type,
        (event) => {
          looked.events.push(type);
          event.preventDefault();
        },
        true,
      );
    }
  });

const lookedIn = (frame: Frame): Promise<Looked> =>
  frame.evaluate(() => (window as unknown as { readonly __looked: Looked }).__looked);

const pressAll = async (page: Page): Promise<void> => {
  for (const chord of CHORDS) {
    await page.keyboard.press(chord);
  }
};

const ALL_STOPPED = { events: [], stopped: CHORDS.map(() => true) };

test.describe('negative cases', () => {
  test('no key reaches the clipboard of this Mac, and the page is not told that it was stopped', async ({ page }) => {
    await lookOn(page);
    await openBrowse(page);
    await page.evaluate(() => {
      const field = document.body.appendChild(document.createElement('input'));
      const isStopped = Object.getOwnPropertyDescriptor(Event.prototype, 'defaultPrevented');

      field.id = 'field';
      // It keeps the key from every listener of the window but those that hear it on its way in.
      field.addEventListener('keydown', (event) => {
        if (event.key !== 'Meta') {
          const told = `${event.key}:${String(event.defaultPrevented)}:${String(isStopped?.get?.call(event))} `;

          document.body.dataset.heard = `${document.body.dataset.heard ?? ''}${told}`;
        }
        event.stopPropagation();
        Event.prototype.preventDefault.call(event);
      });
    });
    await page.locator('#field').focus();

    for (const chord of ['Meta+c', 'Meta+x', 'Meta+v']) {
      await page.locator('#field').press(chord);
    }

    // What the page is told, then what the browser is.
    await expect(page.locator('body')).toHaveAttribute('data-heard', 'c:false:true x:false:true v:false:true ');
    expect((await lookedIn(page.mainFrame())).events).toEqual([]);
  });

  test('none does in a frame inside the page or in another window', async ({ page }) => {
    await lookOn(page);
    await openBrowse(page);
    await page.evaluate(() => {
      const frame = document.createElement('iframe');

      frame.name = 'inside';
      document.body.append(frame);
    });
    const inside = page.frame({ name: 'inside' });
    expect(inside).not.toBeNull();
    const frame = inside as Frame;
    // It is looked at there too, before a key is pressed.
    await expect.poll(() => lookedIn(frame)).toEqual({ events: [], stopped: [] });
    await frame.evaluate(() => {
      document.body.appendChild(document.createElement('input')).focus();
    });

    await pressAll(page);

    expect(await lookedIn(frame)).toEqual(ALL_STOPPED);

    const other = await page.context().newPage();
    await lookOn(other);
    await other.goto('/');
    await pressAll(other);
    expect(await lookedIn(other.mainFrame())).toEqual(ALL_STOPPED);
  });
});

test.describe('a page that is guarded twice', () => {
  test('is stopped and told as by one guard', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', ({ message }) => errors.push(message));
    await lookOn(page);
    await guardClipboard(page.context());
    await openBrowse(page);
    await page.evaluate(() => {
      document.body.appendChild(document.createElement('input')).focus();
    });
    await watchKeys(page);

    await pressAll(page);

    expect(await takenKeys(page)).toEqual(['c:false', 'x:false', 'v:false', 'c:false']);
    expect(await lookedIn(page.mainFrame())).toEqual(ALL_STOPPED);
    expect(errors).toEqual([]);
  });
});

test.describe('positive cases', () => {
  test('what the page takes is still told, and every other key is the browser’s', async ({ page }) => {
    await lookOn(page);
    await openBrowse(page);
    await page.evaluate(() => {
      const field = document.body.appendChild(document.createElement('input'));

      field.id = 'field';
      field.addEventListener('keydown', (event) => {
        if (event.key === 'x') {
          event.preventDefault();
        }
      });
      field.focus();
    });
    await watchKeys(page);

    await page.keyboard.type('ab');
    await page.keyboard.press('Meta+x');

    await expect(page.locator('#field')).toHaveValue('ab');
    expect(await takenKeys(page)).toEqual(['a:false', 'b:false', 'x:true']);
    expect(await lookedIn(page.mainFrame())).toEqual({ events: [], stopped: [true] });
  });
});
