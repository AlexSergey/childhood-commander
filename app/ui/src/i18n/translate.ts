import type { Dictionary, Locale, Text, TextArg } from '../ipc/bindings.generated';

import { formatCount, formatDate, formatSize } from './format';
import { pluralKey } from './plural';

export type Args = Readonly<Record<string, TextArg>>;

const PLACEHOLDER = /\{(?<name>[^{}]+)\}/gu;

const formatArg = (arg: TextArg, locale: Locale): string => {
  switch (arg.kind) {
    case 'count': {
      return formatCount(arg.value, locale);
    }
    case 'date': {
      return formatDate(arg.value, locale);
    }
    case 'path':
    case 'text': {
      return arg.value;
    }
    case 'size': {
      return formatSize(arg.value, locale);
    }
  }
};

/**
 * `{name}` replaced by its formatted argument; the plural form chosen by the `count` argument; the key itself when
 * missing from the dictionary.
 */
export const translate = (dictionary: Dictionary, locale: Locale, key: string, args: Args = {}): string => {
  const count = args.count;
  const resolved = count?.kind === 'count' ? pluralKey(dictionary, key, count.value, locale) : key;
  const template = dictionary[resolved];
  if (template === undefined) {
    return key;
  }

  return template.replaceAll(PLACEHOLDER, (placeholder, name: string) => {
    const arg = args[name];

    return arg === undefined ? placeholder : formatArg(arg, locale);
  });
};

/** A `Text` from the core, resolved. */
export const translateText = (dictionary: Dictionary, locale: Locale, text: Text): string =>
  translate(dictionary, locale, text.key, text.args);
