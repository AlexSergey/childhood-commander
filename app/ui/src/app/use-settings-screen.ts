import { useCallback, useState } from 'react';

/** Whether the settings sheet is open: UI state only, the settings themselves are in the core's state. */
export const useSettingsScreen = (): {
  readonly close: () => void;
  readonly open: boolean;
  readonly show: () => void;
} => {
  const [open, setOpen] = useState(false);
  const close = useCallback((): void => {
    setOpen(false);
  }, []);
  const show = useCallback((): void => {
    setOpen(true);
  }, []);

  return { close, open, show };
};
