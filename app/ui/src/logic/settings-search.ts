import type { TextPart } from './models';

/** A run of a text in UTF-16 offsets, `end` exclusive. */
export type SearchRange = { readonly end: number; readonly start: number };

export type SearchSection = {
  readonly id: string;
  readonly settings: readonly { readonly description: string; readonly key: string; readonly label: string }[];
  readonly title: string;
};

/** A section the query found: the matching settings only, in the core's order. */
export type SectionMatch = {
  readonly id: string;
  readonly settings: readonly SettingMatch[];
  readonly title: readonly SearchRange[];
};

type SettingMatch = {
  readonly description: readonly SearchRange[];
  readonly key: string;
  readonly label: readonly SearchRange[];
};

export const normalizeQuery = (query: string): null | string => {
  const trimmed = query.trim();

  return trimmed === '' ? null : trimmed;
};

export const findRanges = (text: string, query: string): readonly SearchRange[] => {
  if (query === '') {
    return [];
  }
  const haystack = text.toLowerCase();
  const needle = query.toLowerCase();
  const ranges: SearchRange[] = [];
  let from = 0;
  for (let at = haystack.indexOf(needle, from); at !== -1; at = haystack.indexOf(needle, from)) {
    from = at + needle.length;
    ranges.push({ end: from, start: at });
  }
  if (haystack.length !== text.length) {
    return ranges.length === 0 ? [] : [{ end: text.length, start: 0 }];
  }

  return ranges;
};

export const searchSettings = (query: string, sections: readonly SearchSection[]): readonly SectionMatch[] => {
  const needle = normalizeQuery(query);
  if (needle === null) {
    return [];
  }

  return sections.flatMap((section) => {
    const title = findRanges(section.title, needle);
    const settings = section.settings
      .map((setting) => ({
        description: findRanges(setting.description, needle),
        key: setting.key,
        label: findRanges(setting.label, needle),
      }))
      .filter((setting) => setting.label.length > 0 || setting.description.length > 0);

    return title.length > 0 || settings.length > 0 ? [{ id: section.id, settings, title }] : [];
  });
};

export const markParts = (text: string, ranges: readonly SearchRange[]): readonly TextPart[] => {
  const parts: TextPart[] = [];
  let at = 0;
  for (const range of ranges) {
    if (range.start > at) {
      parts.push({ mark: false, text: text.slice(at, range.start) });
    }
    if (range.end > range.start) {
      parts.push({ mark: true, text: text.slice(range.start, range.end) });
    }
    at = range.end;
  }
  if (at < text.length) {
    parts.push({ mark: false, text: text.slice(at) });
  }

  return parts;
};

/** The parts of a text put back together. */
export const plainText = (parts: readonly TextPart[]): string => parts.map((part) => part.text).join('');
