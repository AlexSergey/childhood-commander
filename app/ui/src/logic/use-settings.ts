import { useState } from 'react';

import type {
  AlwaysAskedView,
  SettingSectionView,
  SettingsView,
  SettingValue,
  SettingView,
} from '../ipc/bindings.generated';
import type { SettingRowModel, SettingsPageModel, SettingsScreenModel, SettingsSectionModel, TextPart } from './models';
import type { SectionMatch } from './settings-search';

import { useI18n } from '../i18n';
import { updateSetting } from '../ipc';
import { send } from '../state/connect';
import { useCore } from '../state/store';
import { markParts, normalizeQuery, plainText, searchSettings } from './settings-search';
import { useCoreStore } from './use-send';

type Translate = ReturnType<typeof useI18n>['tText'];

const unmarked = (text: string): readonly TextPart[] => markParts(text, []);

const rowOf = (
  setting: SettingView,
  readOnly: boolean,
  tText: Translate,
  change: (key: string, next: SettingValue) => Promise<void>,
): null | SettingRowModel => {
  const { key, value } = setting;
  const base = {
    description: unmarked(tText(setting.description)),
    key,
    label: unmarked(tText(setting.label)),
    problem: setting.problem === null ? null : tText(setting.problem.text),
  };
  const set = (next: boolean | string): void => {
    if (!readOnly && next !== value) {
      void change(key, next);
    }
  };

  if (setting.kind.kind === 'choice' && typeof value === 'string') {
    const options = setting.options.map((option) => ({ label: tText(option.label), value: option.value }));

    return { ...base, control: { choose: set, disabled: readOnly, kind: 'choice', options, value } };
  }

  if (setting.kind.kind === 'toggle' && typeof value === 'boolean') {
    return { ...base, control: { disabled: readOnly, kind: 'toggle', set, value } };
  }

  if (setting.kind.kind === 'number' && typeof value === 'number') {
    const { max, min } = setting.kind;

    // The number drawn is asked for too: another one may be under way.
    const setNumber = async (next: number): Promise<void> => {
      if (!readOnly) {
        await change(key, next);
      }
    };

    return { ...base, control: { disabled: readOnly, kind: 'number', max, min, set: setNumber, value } };
  }

  return null;
};

const alwaysRowOf = (
  asked: AlwaysAskedView,
  tText: Translate,
  t: ReturnType<typeof useI18n>['t'],
): SettingRowModel => ({
  control: { kind: 'always', text: t('ui.settings.always-asked') },
  description: unmarked(tText(asked.reason)),
  key: asked.id,
  label: unmarked(tText(asked.label)),
  problem: null,
});

/** The shown choices, toggles and numbers, in the core's order, with the core's texts resolved. */
const useRows = (): null | {
  readonly rows: readonly (readonly [string, SettingRowModel])[];
  readonly view: SettingsView;
} => {
  const settings = useCore((state) => state.settings);
  const store = useCoreStore();
  const { t, tText } = useI18n();

  if (settings === null) {
    return null;
  }
  const change = async (key: string, value: SettingValue): Promise<void> => {
    await send(store, () => updateSetting({ key, value }));
  };
  const shownRows = settings.settings
    .filter((setting) => setting.shown)
    .flatMap((setting) => {
      const row = rowOf(setting, settings.readOnly, tText, change);

      return row === null ? [] : [[setting.section, row] as const];
    });
  const alwaysRows = settings.alwaysAsked.map((asked) => [asked.section, alwaysRowOf(asked, tText, t)] as const);
  const rows = [...shownRows, ...alwaysRows];

  return { rows, view: settings };
};

const markedRow = (row: SettingRowModel, match: SectionMatch['settings'][number]): SettingRowModel => ({
  ...row,
  description: markParts(plainText(row.description), match.description),
  label: markParts(plainText(row.label), match.label),
});

const pageOf = (
  section: SettingSectionView,
  rows: readonly SettingRowModel[],
  match: SectionMatch | undefined,
  tText: Translate,
): SettingsPageModel => {
  const title = tText(section.title);
  const marked =
    match === undefined || match.settings.length === 0
      ? rows
      : match.settings.flatMap((found) => {
          const row = rows.find((candidate) => candidate.key === found.key);

          return row === undefined ? [] : [markedRow(row, found)];
        });

  return {
    description: tText(section.description),
    editor: section.editor,
    id: section.id,
    rows: marked,
    title: match === undefined ? unmarked(title) : markParts(title, match.title),
  };
};

/** Everything the settings screen draws, from the core's `SettingsView`; the query and the section are its own state. */
export const useSettingsModel = ({
  close,
  initialSection,
}: {
  readonly close: () => void;
  /** The section to open at; read once, on mounting. */
  readonly initialSection: null | string;
}): null | SettingsScreenModel => {
  const loaded = useRows();
  const { t, tText } = useI18n();
  const [query, setQuery] = useState('');
  const [stored, setStored] = useState<null | string>(initialSection);

  if (loaded === null) {
    return null;
  }
  const { rows, view } = loaded;
  const rowsOf = (id: string): readonly SettingRowModel[] =>
    rows.filter(([section]) => section === id).map(([, row]) => row);
  const matchesFor = (text: string): null | readonly SectionMatch[] =>
    normalizeQuery(text) === null
      ? null
      : searchSettings(
          text,
          view.sections.map((section) => ({
            id: section.id,
            settings: rowsOf(section.id).map((row) => ({
              description: plainText(row.description),
              key: row.key,
              label: plainText(row.label),
            })),
            title: tText(section.title),
          })),
        );
  const listedFor = (matches: null | readonly SectionMatch[]): readonly SettingSectionView[] =>
    matches === null ? view.sections : view.sections.filter((section) => matches.some((m) => m.id === section.id));
  const currentFor = (listed: readonly SettingSectionView[], wanted: null | string): null | string =>
    listed.find((section) => section.id === wanted)?.id ?? listed[0]?.id ?? null;

  const matches = matchesFor(query);
  const listed = listedFor(matches);
  const currentId = currentFor(listed, stored);
  const trimmed = normalizeQuery(query);
  const section = listed.find((candidate) => candidate.id === currentId);
  const sections: readonly SettingsSectionModel[] = listed.map((item) => ({
    current: item.id === currentId,
    id: item.id,
    kind: item.kind,
    matches: matches === null ? null : (matches.find((m) => m.id === item.id)?.settings.length ?? 0),
    open: (): void => {
      setStored(item.id);
    },
    title: tText(item.title),
  }));

  return {
    close,
    notice: view.notice === null ? null : { text: tText(view.notice.text), title: tText(view.notice.title) },
    page:
      section === undefined
        ? null
        : pageOf(
            section,
            rowsOf(section.id),
            matches?.find((m) => m.id === section.id),
            tText,
          ),
    search: {
      active: trimmed !== null,
      change: (next: string): void => {
        setStored(currentFor(listedFor(matchesFor(next)), currentId ?? stored) ?? stored);
        setQuery(next);
      },
      hint: trimmed === null ? null : t('ui.settings.search.hint'),
      nothing:
        trimmed !== null && listed.length === 0
          ? t('ui.settings.search.none', { query: { kind: 'text', value: trimmed } })
          : null,
      query,
    },
    sections,
    title: t('ui.settings.title'),
  };
};
