import type { BrowserContext } from '@playwright/test';

/**
 * Keeps every document, frame and window of `context` from the clipboard of the Mac the tests run on: the browser does
 * nothing at ⌘C, ⌘X and ⌘V. `mockCore` calls it, so every spec has it.
 *
 * The default is stopped as the key comes in, before anything that could keep the key from a later listener. The page
 * is not told: `defaultPrevented` says what the page itself did, as without the guard. An event the page made has no act
 * of the browser behind it and is left alone.
 */
export const guardClipboard = (context: BrowserContext): Promise<unknown> =>
  context.addInitScript(() => {
    // Once in a document, however often it is called: a second one would take the first one's answer for the page's.
    if ('__clipboardGuarded' in window) {
      return;
    }
    Object.defineProperty(window, '__clipboardGuarded', { value: true });
    // Held while it is on its way: what is written on an event goes with its object.
    const held: { event?: Event } = {};

    window.addEventListener(
      'keydown',
      (event) => {
        const isChord = (event.metaKey || event.ctrlKey) && ['c', 'v', 'x'].includes(event.key.toLowerCase());

        if (!event.isTrusted || !isChord) {
          return;
        }
        let isTaken = false;

        event.preventDefault();
        Object.defineProperties(event, {
          defaultPrevented: { get: () => isTaken },
          preventDefault: {
            value: () => {
              isTaken = true;
            },
          },
        });
        held.event = event;
      },
      true,
    );
    // Should one come another way, it takes nothing of the page along.
    for (const type of ['copy', 'cut', 'paste']) {
      window.addEventListener(
        type,
        (event) => {
          if (event.isTrusted) {
            event.preventDefault();
          }
        },
        true,
      );
    }
  });
