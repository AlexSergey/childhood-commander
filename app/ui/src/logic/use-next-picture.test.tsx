import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { useNextPicture } from './use-next-picture';

type Given = { readonly next: null | string; readonly open: boolean };

const made: HTMLImageElement[] = [];

const B = 'view://localhost/t/f/b.png';
const C = 'view://localhost/t/f/c.png';

const held = (): readonly string[] =>
  made.filter((image) => image.hasAttribute('src')).map((image) => image.getAttribute('src') ?? '');

const mounted = (given: Given): { readonly rerender: (given: Given) => void; readonly unmount: () => void } =>
  renderHook(
    ({ next, open }: Given) => {
      useNextPicture(next, open);
    },
    { initialProps: given },
  );

beforeEach(() => {
  vi.stubGlobal(
    'Image',
    vi.fn(function image() {
      const element = document.createElement('img');

      // As WebKit answers for a picture that is let go or broken.
      element.decode = (): Promise<void> => Promise.reject(new DOMException('no picture', 'EncodingError'));
      made.push(element);

      return element;
    }),
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
  made.length = 0;
});

describe('useNextPicture', () => {
  describe('negative cases', () => {
    it('nothing is loaded without a next picture', () => {
      mounted({ next: null, open: true });

      expect(made).toEqual([]);
    });

    it('nothing is held once the viewer is closed', () => {
      const { rerender } = mounted({ next: B, open: true });

      rerender({ next: null, open: false });

      expect(held()).toEqual([]);
    });

    it('nothing is held once it is gone from the screen', () => {
      const { unmount } = mounted({ next: B, open: true });

      unmount();

      expect(held()).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('one picture is held ahead', () => {
      const { rerender } = mounted({ next: B, open: true });
      expect(held()).toEqual([B]);

      rerender({ next: C, open: true });

      expect(held()).toEqual([C]);
      expect(made).toHaveLength(2);
    });

    it('is held while the step to it is taken', () => {
      const { rerender } = mounted({ next: B, open: true });

      rerender({ next: null, open: true });
      expect(held()).toEqual([B]);
      rerender({ next: B, open: true });

      expect(made).toHaveLength(1);
    });
  });
});
