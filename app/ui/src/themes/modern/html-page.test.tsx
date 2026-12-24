import type { ReactElement } from 'react';

import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { PAGE_SANDBOX } from '../../kit';
import { lendPageFocus } from '../../kit/page-focus';
import { plainKit } from '../../test/plain-kit';
import { HtmlPage } from './html-page';

const KITS = [
  ['modern', HtmlPage],
  ['plain', plainKit.HtmlPage],
] as const;

type Kit = (typeof KITS)[number][1];

const ADDRESS = 'view://localhost/t/f/index.html';

const pageOf = (Page: Kit, address = ADDRESS): ReactElement => (
  <>
    <button type="button">Outside</button>
    <Page model={{ address, quick: false, title: 'index.html' }} />
    <dialog open>
      <button type="button">In a dialog</button>
    </dialog>
  </>
);

const frame = (): HTMLElement => screen.getByTitle('index.html');
const sheet = (): HTMLElement => screen.getByRole('document', { name: 'index.html' });

/** The focus goes to the frame, as a press in it or Tab takes it there: the window is told that it lost it. */
const enter = (): void => {
  act(() => {
    frame().focus();
  });
  fireEvent.blur(window);
};

/** After the next frame is drawn. */
const drawn = (): Promise<unknown> => new Promise((resolve) => requestAnimationFrame(resolve));

describe.each(KITS)('HtmlPage of the %s kit', (_, Page) => {
  describe('negative cases', () => {
    it('the frame has every restriction', () => {
      render(pageOf(Page));

      expect(PAGE_SANDBOX).toBe('');
      expect(frame()).toHaveAttribute('sandbox', '');
      expect(frame()).toHaveAttribute('referrerpolicy', 'no-referrer');
      expect(frame()).not.toHaveAttribute('allow');
      expect(frame()).not.toHaveAttribute('srcdoc');
    });

    it('a press in the page gives the focus back', async () => {
      render(pageOf(Page));

      enter();

      await waitFor(() => {
        expect(sheet()).toHaveFocus();
      });
    });

    it('a press gives it back after a Tab that went elsewhere', async () => {
      render(pageOf(Page));
      fireEvent.keyDown(document.body, { key: 'Tab' });
      fireEvent.keyUp(document.body, { key: 'Tab' });

      enter();

      await waitFor(() => {
        expect(sheet()).toHaveFocus();
      });
    });

    it('a window that loses the focus to another one moves none', async () => {
      render(pageOf(Page));
      const button = screen.getByRole('button', { name: 'Outside' });
      act(() => {
        button.focus();
      });

      fireEvent.blur(window);
      await drawn();

      expect(button).toHaveFocus();
    });

    it('Tab out of the page does not leave the viewer', () => {
      render(pageOf(Page));
      fireEvent.keyDown(document.body, { key: 'Tab' });
      enter();

      act(() => {
        screen.getByRole('button', { name: 'Outside' }).focus();
      });

      expect(sheet()).toHaveFocus();
    });

    it('without a press in the page a chord is not the page’s', () => {
      render(pageOf(Page));
      act(() => {
        sheet().focus();
      });

      expect(lendPageFocus()).toBe(false);
      expect(sheet()).toHaveFocus();
    });

    it.each([
      [
        'a press outside it',
        (): void => {
          fireEvent.pointerDown(document.body);
        },
      ],
      [
        'the focus went to a button',
        (): void => {
          act(() => {
            screen.getByRole('button', { name: 'Outside' }).focus();
          });
        },
      ],
    ])('after %s a chord is the page’s no more', async (_name, leave) => {
      render(pageOf(Page));
      enter();
      await drawn();

      leave();

      expect(lendPageFocus()).toBe(false);
      expect(frame()).not.toHaveFocus();
    });

    it('a press in the page before is not one in the new page', async () => {
      const { rerender } = render(pageOf(Page));
      enter();
      await drawn();

      rerender(pageOf(Page, 'view://localhost/u/f/index.html'));

      expect(lendPageFocus()).toBe(false);
    });

    it('without a page nothing is lent', () => {
      expect(lendPageFocus()).toBe(false);
    });

    it('a dialog over the page keeps the focus it takes', () => {
      render(pageOf(Page));
      fireEvent.keyDown(document.body, { key: 'Tab' });
      enter();
      const button = screen.getByRole('button', { name: 'In a dialog' });

      act(() => {
        button.focus();
      });

      expect(button).toHaveFocus();
    });
  });

  describe('positive cases', () => {
    it('shows the page at its address', () => {
      render(pageOf(Page));

      expect(frame()).toHaveAttribute('src', ADDRESS);
    });

    it('a new address is a new frame', () => {
      const { rerender } = render(pageOf(Page));
      const before = frame();
      rerender(pageOf(Page));
      expect(frame()).toBe(before);

      rerender(pageOf(Page, 'view://localhost/u/f/index.html'));

      expect(frame()).not.toBe(before);
      expect(frame()).toHaveAttribute('src', 'view://localhost/u/f/index.html');
    });

    it.each([1, 2])(
      'after a press in it the page has the focus for each of %i chords, and gives it back',
      async (chords) => {
        render(pageOf(Page));
        enter();
        await drawn();
        expect(sheet()).toHaveFocus();

        for (let left = chords; left > 0; left -= 1) {
          let isLent = false;
          act(() => {
            isLent = lendPageFocus();
          });
          fireEvent.blur(window);
          await drawn();
          expect(isLent).toBe(true);
          expect(frame()).toHaveFocus();

          await waitFor(() => {
            expect(sheet()).toHaveFocus();
          });
        }
      },
    );

    it('Tab goes into the page and stays there', async () => {
      render(pageOf(Page));
      fireEvent.keyDown(document.body, { key: 'Tab' });

      enter();
      await drawn();

      expect(frame()).toHaveFocus();
    });
  });
});
