import type { Locale } from '../ipc/bindings.generated';

const SIZE_UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte', 'petabyte'] as const;
const SIZE_STEP = 1000;

/** A number grouped and separated as the locale writes it. */
export const formatCount = (count: number, locale: Locale): string => new Intl.NumberFormat(locale).format(count);

/** A size in decimal units, as Finder shows it: `59.87 GB`. */
export const formatSize = (bytes: number, locale: Locale): string => {
  let value = bytes;
  let unit = 0;
  while (value >= SIZE_STEP && unit < SIZE_UNITS.length - 1) {
    value /= SIZE_STEP;
    unit += 1;
  }

  return new Intl.NumberFormat(locale, {
    maximumFractionDigits: unit === 0 ? 0 : 2,
    style: 'unit',
    unit: SIZE_UNITS[unit],
    unitDisplay: 'short',
  }).format(value);
};

/** A moment, given in whole seconds since the Unix epoch, in the medium date style of the locale. */
export const formatDate = (secs: number, locale: Locale): string =>
  new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(new Date(secs * 1000));
