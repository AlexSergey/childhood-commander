import type { Dictionary, Locale } from '../ipc/bindings.generated';

/** `key.<category>` for `Intl.PluralRules(locale).select(count)` when present, else `key.other`, else `key`. */
export const pluralKey = (dictionary: Dictionary, key: string, count: number, locale: Locale): string => {
  const category = `${key}.${new Intl.PluralRules(locale).select(count)}`;
  if (category in dictionary) {
    return category;
  }
  const other = `${key}.other`;

  return other in dictionary ? other : key;
};
