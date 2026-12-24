import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from 'react';

import { useCore } from '../state/store';
import { useCoreStore } from './use-send';
import { useSettingValue } from './use-setting-value';
import { stepTo } from './viewer-step';

// The key, the palette and the menus start it by this event of the window, and every other act of the user ends it.
const ACT = 'viewer-slideshow-act';

type SlideshowAct = 'end' | 'toggle';

const tell = (act: SlideshowAct): void => {
  window.dispatchEvent(new CustomEvent(ACT, { detail: act }));
};

/** Starts a slideshow of the pictures shown, or ends the one that runs. */
export const toggleSlideshow = (): void => {
  tell('toggle');
};

/** Ends the slideshow, if one runs: the user did something else to what is shown. */
export const endSlideshow = (): void => {
  tell('end');
};

// The default of the setting, until the settings are loaded.
const SECONDS = 5;

const onSeen = (changed: () => void): (() => void) => {
  document.addEventListener('visibilitychange', changed);

  return (): void => {
    document.removeEventListener('visibilitychange', changed);
  };
};

const isHidden = (): boolean => document.visibilityState === 'hidden';

/**
 * Shows the next picture some seconds after the last one is `ready`: drawn, or known not to be. While it is `paused` or
 * the window is hidden no time passes, and the picture has all of its seconds again after it. It ends at the last
 * picture unless the folder is gone around, at any act of the user but a mark, and with the viewer.
 */
export const useSlideshow = ({
  paused,
  ready,
}: {
  readonly paused: boolean;
  readonly ready: boolean;
}): { readonly running: boolean } => {
  const store = useCoreStore();
  const [running, setRunning] = useState(false);
  // Counted up when a step was asked for, so that one that changed nothing is asked for again.
  const [asked, setAsked] = useState(0);
  const viewer = useCore((state) => state.snapshot?.viewer?.viewer ?? null);
  const placed = useCore((state) => (state.snapshot?.viewer?.browse ?? null) !== null);
  const around = useSettingValue('core.viewer.around') === true;
  const value = useSettingValue('core.viewer.slideshow-seconds');
  const seconds = typeof value === 'number' ? value : SECONDS;
  const hidden = useSyncExternalStore(onSeen, isHidden);
  const aroundRef = useRef(around);

  useEffect(() => {
    aroundRef.current = around;
  }, [around]);

  if (running && !placed) {
    setRunning(false);
  }

  useEffect(() => {
    if (!placed) {
      return;
    }
    const onAct = (event: Event): void => {
      const { detail } = event as CustomEvent<SlideshowAct>;

      setRunning((runs) => detail === 'toggle' && !runs);
    };

    window.addEventListener(ACT, onAct);

    return (): void => {
      window.removeEventListener(ACT, onAct);
    };
  }, [placed]);

  const goOn = useCallback((): void => {
    const view = store.getState().snapshot?.viewer ?? null;
    const place = view?.browse ?? null;

    if (view === null || place === null || place.of === 1 || (place.at === place.of && !aroundRef.current)) {
      setRunning(false);

      return;
    }
    void stepTo(store, 'next', view.viewer).then(() => {
      setAsked((count) => count + 1);
    });
  }, [store]);

  useEffect(() => {
    if (!running || !ready || paused || hidden) {
      return;
    }
    const timer = setTimeout(goOn, seconds * 1000);

    return (): void => {
      clearTimeout(timer);
    };
  }, [asked, goOn, hidden, paused, ready, running, seconds, viewer]);

  return { running };
};
