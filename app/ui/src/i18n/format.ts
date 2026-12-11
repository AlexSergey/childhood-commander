import type { Locale } from '../ipc/bindings.generated';

const SIZE_UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte', 'petabyte'] as const;
const SIZE_STEP = 1000;

type SizeUnit = (typeof SIZE_UNITS)[number];

// Building a formatter is costly and every row of both panels formats on every render: one per locale and unit.
const numberFormats = new Map<string, Intl.NumberFormat>();
const dateFormats = new Map<string, Intl.DateTimeFormat>();

const numberFormat = (locale: Locale, unit: null | SizeUnit): Intl.NumberFormat => {
  const key = `${locale}|${unit ?? ''}`;
  const cached = numberFormats.get(key);
  if (cached !== undefined) {
    return cached;
  }
  // English short unit names are not plural ("120 byte"), so bytes use the long name: "1 byte", "120 bytes".
  const format =
    unit === null
      ? new Intl.NumberFormat(locale)
      : new Intl.NumberFormat(locale, {
          maximumFractionDigits: unit === 'byte' ? 0 : 2,
          style: 'unit',
          unit,
          unitDisplay: unit === 'byte' ? 'long' : 'short',
        });
  numberFormats.set(key, format);

  return format;
};

const shareFormats = new Map<string, Intl.NumberFormat>();

const shareFormat = (locale: Locale): Intl.NumberFormat => {
  const cached = shareFormats.get(locale);
  if (cached !== undefined) {
    return cached;
  }
  const format = new Intl.NumberFormat(locale, { maximumFractionDigits: 1, style: 'percent' });
  shareFormats.set(locale, format);

  return format;
};

const dateFormat = (locale: Locale, withTime: boolean): Intl.DateTimeFormat => {
  const key = `${locale}|${withTime ? 'time' : 'date'}`;
  const cached = dateFormats.get(key);
  if (cached !== undefined) {
    return cached;
  }
  const format = new Intl.DateTimeFormat(
    locale,
    withTime ? { dateStyle: 'short', timeStyle: 'short' } : { dateStyle: 'medium' },
  );
  dateFormats.set(key, format);

  return format;
};

/** A number grouped and separated as the locale writes it. */
export const formatCount = (count: number, locale: Locale): string => numberFormat(locale, null).format(count);

/** A share given in per mille as a percentage of the locale, at most one decimal: 600 → "60%", 4 → "0.4%". */
export const formatShare = (perMille: number, locale: Locale): string => shareFormat(locale).format(perMille / 1000);

/** A size in decimal units, as Finder shows it: `120 bytes`, `59.87 GB`. */
export const formatSize = (bytes: number, locale: Locale): string => {
  let value = bytes;
  let unit = 0;
  while (value >= SIZE_STEP && unit < SIZE_UNITS.length - 1) {
    value /= SIZE_STEP;
    unit += 1;
  }

  return numberFormat(locale, SIZE_UNITS[unit] ?? 'byte').format(value);
};

/** A moment, given in whole seconds since the Unix epoch, as a short date and time of the locale. */
export const formatDateTime = (secs: number, locale: Locale): string =>
  dateFormat(locale, true).format(new Date(secs * 1000));

/** A moment, given in whole seconds since the Unix epoch, in the medium date style of the locale. */
export const formatDate = (secs: number, locale: Locale): string =>
  dateFormat(locale, false).format(new Date(secs * 1000));

const SECONDS_PER_MINUTE = 60;
const MINUTES_PER_HOUR = 60;

type DurationUnit = 'hour' | 'minute' | 'second';

const durationFormats = new Map<string, Intl.NumberFormat>();
const durationLists = new Map<string, Intl.ListFormat>();

const durationFormat = (locale: Locale, unit: DurationUnit): Intl.NumberFormat => {
  const key = `${locale}|${unit}`;
  const cached = durationFormats.get(key);
  if (cached !== undefined) {
    return cached;
  }
  const format = new Intl.NumberFormat(locale, { style: 'unit', unit, unitDisplay: 'long' });
  durationFormats.set(key, format);

  return format;
};

const durationList = (locale: Locale): Intl.ListFormat => {
  const cached = durationLists.get(locale);
  if (cached !== undefined) {
    return cached;
  }
  const format = new Intl.ListFormat(locale, { style: 'long', type: 'unit' });
  durationLists.set(locale, format);

  return format;
};

/**
 * "45 seconds", "3 minutes", "2 hours, 5 minutes" by `Intl.NumberFormat` units, long display: seconds under a minute,
 * whole minutes rounded up under an hour, hours and minutes above.
 */
export const formatDuration = (seconds: number, locale: Locale): string => {
  const whole = Math.max(0, Math.ceil(seconds));
  if (whole < SECONDS_PER_MINUTE) {
    return durationFormat(locale, 'second').format(whole);
  }
  const minutes = Math.ceil(whole / SECONDS_PER_MINUTE);
  if (minutes < MINUTES_PER_HOUR) {
    return durationFormat(locale, 'minute').format(minutes);
  }
  const hours = durationFormat(locale, 'hour').format(Math.floor(minutes / MINUTES_PER_HOUR));
  const rest = minutes % MINUTES_PER_HOUR;

  return rest === 0 ? hours : durationList(locale).format([hours, durationFormat(locale, 'minute').format(rest)]);
};
