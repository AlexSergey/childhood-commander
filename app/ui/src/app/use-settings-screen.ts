import { useCallback, useState } from 'react';

type Screen = { readonly open: boolean; readonly opening: number; readonly section: null | string };

/**
 * Whether the settings screen is open: UI state only, the settings themselves are in the core's state. While the
 * settings are not loaded (loading, or refused) the gear and `⌘,` do nothing, so no press is kept for later.
 */
export const useSettingsScreen = (
  loaded: boolean,
): {
  readonly close: () => void;
  readonly open: boolean;
  /** Changes with each opening that asks for a section, so the screen mounts afresh at it. */
  readonly opening: number;
  /** The section to open at; `null` for the first one. */
  readonly section: null | string;
  readonly show: () => void;
  /** Opens the settings with the section current, even while they are open. */
  readonly showSection: (id: string) => void;
  readonly toggle: () => void;
} => {
  const [screen, setScreen] = useState<Screen>({ open: false, opening: 0, section: null });
  const close = useCallback((): void => {
    setScreen((was) => ({ ...was, open: false }));
  }, []);
  const show = useCallback((): void => {
    if (loaded) {
      setScreen((was) => ({ ...was, open: true, section: was.open ? was.section : null }));
    }
  }, [loaded]);
  const showSection = useCallback(
    (id: string): void => {
      if (loaded) {
        setScreen((was) => ({ open: true, opening: was.opening + 1, section: id }));
      }
    },
    [loaded],
  );
  const toggle = useCallback((): void => {
    if (loaded) {
      setScreen((was) => ({ ...was, open: !was.open, section: was.open ? was.section : null }));
    }
  }, [loaded]);

  return { close, open: screen.open, opening: screen.opening, section: screen.section, show, showSection, toggle };
};
