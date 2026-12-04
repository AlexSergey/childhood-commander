export type TranslationProblem =
  | { readonly key: string; readonly kind: 'changed-placeholders' }
  | { readonly key: string; readonly kind: 'unknown-key' };

const placeholders = (text: string): string =>
  [...new Set([...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))].sort().join(',');

/** The UI twin of the core's check: a translation holds only known keys, with English's placeholders. */
export const checkTranslation = (
  english: Readonly<Record<string, string>>,
  translation: Readonly<Record<string, string>>,
): readonly TranslationProblem[] =>
  Object.entries(translation).flatMap(([key, text]): readonly TranslationProblem[] => {
    const source = english[key];
    if (source === undefined) {
      return [{ key, kind: 'unknown-key' }];
    }

    return placeholders(source) === placeholders(text) ? [] : [{ key, kind: 'changed-placeholders' }];
  });
