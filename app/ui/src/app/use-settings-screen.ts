import { useCallback, useState } from 'react';

/**
 * Whether the settings screen is open: UI state only, the settings themselves are in the core's state. While the
 * settings are not loaded (loading, or refused) the gear and `⌘,` do nothing, so no press is kept for later.
 */
export const useSettingsScreen = (
  loaded: boolean,
): {
  readonly close: () => void;
  readonly open: boolean;
  readonly show: () => void;
  readonly toggle: () => void;
} => {
  const [open, setOpen] = useState(false);
  const close = useCallback((): void => {
    setOpen(false);
  }, []);
  const show = useCallback((): void => {
    if (loaded) {
      setOpen(true);
    }
  }, [loaded]);
  const toggle = useCallback((): void => {
    if (loaded) {
      setOpen((was) => !was);
    }
  }, [loaded]);

  return { close, open, show, toggle };
};
