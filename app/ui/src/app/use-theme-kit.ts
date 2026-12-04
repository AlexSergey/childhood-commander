import { useEffect, useState } from 'react';

import type { ThemeKit } from '../kit';

import { loadKit, THEME_LOADERS, type ThemeLoaders } from './themes';

type Loaded = { readonly kit: null | ThemeKit; readonly problem: null | ThemeProblem };

/** What went wrong with loading a theme: the default kit drawn instead, or no kit at all. */
type ThemeProblem = 'fallback' | 'none';

/**
 * The kit of the theme, `null` until the first one has loaded. While the next theme loads, the previous kit stays on
 * screen. A theme that fails to load falls back to `modern` (`fallback`); when `modern` fails too, the previous kit
 * stays, or there is none (`none`).
 */
export const useThemeKit = (theme: string, loaders: ThemeLoaders = THEME_LOADERS): Loaded => {
  const [loaded, setLoaded] = useState<Loaded>({ kit: null, problem: null });

  useEffect(() => {
    let current = true;

    const settle = (next: (previous: Loaded) => Loaded): void => {
      if (current) {
        setLoaded(next);
      }
    };

    loadKit(theme, loaders)
      .then((kit) => {
        settle(() => ({ kit, problem: null }));
      })
      .catch(async () => {
        const failed = (previous: Loaded): Loaded => ({ kit: previous.kit, problem: 'none' });

        if (theme === 'modern') {
          settle(failed);

          return;
        }

        try {
          const kit = await loadKit('modern', loaders);

          settle(() => ({ kit, problem: 'fallback' }));
        } catch {
          settle(failed);
        }
      });

    return (): void => {
      current = false;
    };
  }, [theme, loaders]);

  return loaded;
};
