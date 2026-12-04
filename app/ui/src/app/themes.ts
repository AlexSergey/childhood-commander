import type { ThemeKit, ThemeName } from '../kit';

/** The loaders of the themes by name; a test passes its own to add a kit. */
export type ThemeLoaders = Readonly<Record<string, () => Promise<ThemeKit>>>;

/** One lazy chunk per theme: a theme's code is fetched only when it is chosen. */
export const THEME_LOADERS: Readonly<Record<ThemeName, () => Promise<ThemeKit>>> = {
  modern: async () => (await import('../themes/modern')).modernKit,
};

/** Loads the kit of a theme; a name no loader knows loads `modern`. */
export const loadKit = (name: string, loaders: ThemeLoaders = THEME_LOADERS): Promise<ThemeKit> =>
  (loaders[name] ?? loaders.modern ?? THEME_LOADERS.modern)();
