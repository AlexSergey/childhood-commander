import { act, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { SettingView, ViewerView } from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';

import { calls, mockCore } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { pictureView, settingsView, snapshot, text, viewerSettings } from '../test/fixtures';
import { useSlideshow } from './use-slideshow';
import { viewerDeed } from './viewer-command';

type Given = { readonly paused: boolean; readonly ready: boolean };

type Mounted = {
  readonly rerender: (given: Partial<Given>) => void;
  readonly running: () => boolean;
  readonly show: (view: null | ViewerView) => void;
  readonly store: CoreStore;
};

const mounted = (view: ViewerView, settings: readonly SettingView[] = viewerSettings({ seconds: 3 })): Mounted => {
  mockCore({ viewer: () => null });
  const store = storeWith({ ...snapshot, viewer: view });
  store.dispatch({ settings: { ...settingsView, settings: [...settings] }, type: 'settings-loaded' });
  let given: Given = { paused: false, ready: true };
  const { rerender, result } = renderHook((props: Given) => useSlideshow(props), {
    initialProps: given,
    wrapper: coreWrapper(store),
  });

  return {
    rerender: (next): void => {
      given = { ...given, ...next };
      rerender(given);
    },
    running: (): boolean => result.current.running,
    show: (next): void => {
      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: next });
      });
    },
    store,
  };
};

/** Runs an act of the viewer as its key does. */
const run = (deed: Parameters<typeof viewerDeed>[0], view: ViewerView): void => {
  act(() => {
    void viewerDeed(deed, view, true)?.();
  });
};

const pass = async (seconds: number): Promise<void> => {
  await act(() => vi.advanceTimersByTimeAsync(seconds * 1000));
};

const steps = (): readonly unknown[] =>
  calls()
    .map(({ args }) => args.request)
    .filter((request) => (request as { readonly kind: string }).kind === 'browse');

const next = (viewer: number): unknown => ({ kind: 'browse', step: 'next', viewer });

/** The window is hidden, as when it is minimised, or seen again. */
const see = (seen: boolean): void => {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(seen ? 'visible' : 'hidden');
  act(() => {
    document.dispatchEvent(new Event('visibilitychange'));
  });
};

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe('useSlideshow', () => {
  describe('negative cases', () => {
    it('nothing goes on before it is started', async () => {
      const { running } = mounted(pictureView(1, 3));

      await pass(60);

      expect([running(), steps()]).toEqual([false, []]);
    });

    it('does not start on what is no picture of a folder', () => {
      const { running } = mounted({ ...pictureView(1, 3), browse: null });

      run('slideshow', { ...pictureView(1, 3), browse: null });

      expect(running()).toBe(false);
    });

    it('stops at the last picture', async () => {
      const { running } = mounted(pictureView(3, 3));
      run('slideshow', pictureView(3, 3));

      await pass(2);
      expect(running()).toBe(true);
      await pass(1);

      expect([running(), steps()]).toEqual([false, []]);
    });

    it('stops at the only picture also when it goes around', async () => {
      const { running } = mounted(pictureView(1, 1), viewerSettings({ around: true, seconds: 3 }));
      run('slideshow', pictureView(1, 1));

      await pass(3);

      expect([running(), steps()]).toEqual([false, []]);
    });

    it('stops when the user zooms', async () => {
      const { running } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));

      run('zoom-in', pictureView(1, 3));
      await pass(10);

      expect([running(), steps()]).toEqual([false, []]);
    });

    it.each(['next', 'previous', 'info', 'reload'] as const)('stops at %s', async (deed) => {
      const { running } = mounted(pictureView(2, 3));
      run('slideshow', pictureView(2, 3));

      run(deed, pictureView(2, 3));
      const asked = steps().length;
      await pass(10);

      expect([running(), steps().length]).toEqual([false, asked]);
    });

    it('waits while a question is open', async () => {
      const { rerender, running } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));
      await pass(2);

      rerender({ paused: true });
      await pass(60);
      expect([running(), steps()]).toEqual([true, []]);
      rerender({ paused: false });
      await pass(2);
      expect(steps()).toEqual([]);
      await pass(1);

      expect(steps()).toEqual([next(1)]);
    });

    it('stands still while the window is hidden, and the picture has all of its time after it', async () => {
      const { running } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));
      await pass(2);

      see(false);
      await pass(60);
      expect([running(), steps()]).toEqual([true, []]);
      see(true);
      await pass(2.9);
      expect(steps()).toEqual([]);
      await pass(0.1);

      expect(steps()).toEqual([next(1)]);
    });

    it('waits while the picture is read', async () => {
      const { rerender, running } = mounted(pictureView(1, 3));
      rerender({ ready: false });
      run('slideshow', pictureView(1, 3));

      await pass(60);

      expect([running(), steps()]).toEqual([true, []]);
    });

    it('sends nothing after the viewer closes', async () => {
      const { running, show } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));

      show(null);
      await pass(60);
      show(pictureView(1, 3, 9));
      await pass(60);

      expect([running(), steps()]).toEqual([false, []]);
    });

    it('stops once the panel has left the folder', async () => {
      const { running, show } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));

      show({ ...pictureView(1, 3), browse: null });
      await pass(60);

      expect([running(), steps()]).toEqual([false, []]);
    });
  });

  describe('positive cases', () => {
    it('goes on after the set seconds', async () => {
      const { show } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));

      await pass(2.9);
      expect(steps()).toEqual([]);
      await pass(0.1);
      expect(steps()).toEqual([next(1)]);

      show(pictureView(2, 3));
      await pass(3);

      expect(steps()).toEqual([next(1), next(2)]);
    });

    it('takes five seconds before the settings are known', async () => {
      mounted(pictureView(1, 3), []);
      run('slideshow', pictureView(1, 3));

      await pass(4.9);
      expect(steps()).toEqual([]);
      await pass(0.1);

      expect(steps()).toHaveLength(1);
    });

    it('counts from the picture drawn', async () => {
      const { rerender, show } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));
      await pass(3);
      rerender({ ready: false });
      show(pictureView(2, 3));

      await pass(30);
      expect(steps()).toHaveLength(1);
      rerender({ ready: true });
      await pass(2.9);
      expect(steps()).toHaveLength(1);
      await pass(0.1);

      expect(steps()).toHaveLength(2);
    });

    it('goes from the last to the first when it goes around', async () => {
      const { running } = mounted(pictureView(3, 3), viewerSettings({ around: true, seconds: 3 }));
      run('slideshow', pictureView(3, 3));

      await pass(3);

      expect([running(), steps()]).toEqual([true, [next(3)]]);
    });

    it('a mark and the picture loaded ahead change nothing of its time', async () => {
      const { running, show } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));
      await pass(2);

      run('mark', pictureView(1, 3));
      show({ ...pictureView(1, 3), browse: { at: 1, marked: true, of: 3 }, notes: [text('core.viewer.note.changed')] });
      await pass(1);

      expect([running(), steps()]).toEqual([true, [next(1)]]);
    });

    it('its key stops it again', async () => {
      const { running } = mounted(pictureView(1, 3));
      run('slideshow', pictureView(1, 3));

      run('slideshow', pictureView(1, 3));
      await pass(10);

      expect([running(), steps()]).toEqual([false, []]);
    });
  });
});
