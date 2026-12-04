import { createContext, type ReactElement, type ReactNode, use, useMemo } from 'react';

import type { Dictionary, Locale, Text } from '../ipc/bindings.generated';
import type { UiKey } from './keys';

import en from '../locales/en.json' with { type: 'json' };
import { type Args, translate, translateText } from './translate';

export type I18n = {
  readonly locale: Locale;
  readonly t: (key: UiKey, args?: Args) => string;
  readonly tText: (text: Text) => string;
};

const I18nContext = createContext<I18n | null>(null);

/** The core's dictionary and the UI's own, merged; English fills what a locale lacks. */
export const I18nProvider = ({
  children,
  core,
  locale,
}: {
  readonly children: ReactNode;
  readonly core: Dictionary;
  readonly locale: Locale;
}): ReactElement => {
  const value = useMemo<I18n>(() => {
    const dictionary: Dictionary = { ...en, ...core };

    return {
      locale,
      t: (key: UiKey, args?: Args): string => translate(dictionary, locale, key, args),
      tText: (text: Text): string => translateText(dictionary, locale, text),
    };
  }, [core, locale]);

  return <I18nContext value={value}>{children}</I18nContext>;
};

export const useI18n = (): I18n => {
  const value = use(I18nContext);
  if (value === null) {
    throw new Error('useI18n must be used inside an I18nProvider');
  }

  return value;
};
