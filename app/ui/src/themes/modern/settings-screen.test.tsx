import { fireEvent, render, screen, within } from '@testing-library/react';
import { type ReactElement, useState } from 'react';
import { describe, expect, it, type Mock, vi } from 'vitest';

import type {
  SettingRowModel,
  SettingsNoticeModel,
  SettingsPageModel,
  SettingsScreenModel,
  SettingsSectionModel,
  TextPart,
} from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { SettingsScreen } from './settings-screen';

type Draft = {
  readonly notice?: null | SettingsNoticeModel;
  /** The page drawn; `null` when nothing matches, `undefined` for the current section's whole page. */
  readonly page?: null | SettingsPageModel;
  readonly query?: string;
  readonly readOnly?: boolean;
  /** The listed sections and their matches; both, with no matches, when not given. */
  readonly sections?: readonly { readonly id: SectionId; readonly matches: null | number }[];
};

type SectionId = 'demo' | 'general';

type Spies = { readonly change: Mock; readonly close: Mock; readonly open: Mock };

const plain = (text: string): readonly TextPart[] => [{ mark: false, text }];

const rowsOf = (section: SectionId, disabled: boolean): readonly SettingRowModel[] =>
  section === 'general'
    ? [
        {
          control: {
            choose: vi.fn(),
            disabled,
            kind: 'choice',
            options: ['system', 'dark', 'light'].map((value) => ({ label: value, value })),
            value: 'dark',
          },
          description: plain('How the window looks'),
          key: 'core.ui.theme',
          label: plain('Theme'),
          problem: null,
        },
        {
          control: {
            choose: vi.fn(),
            disabled,
            kind: 'choice',
            options: ['en', 'de', 'fr', 'uk'].map((value) => ({ label: value, value })),
            value: 'en',
          },
          description: plain('The language of the window'),
          key: 'core.ui.locale',
          label: plain('Language'),
          problem: null,
        },
      ]
    : [
        {
          control: { disabled, kind: 'toggle', set: vi.fn(), value: false },
          description: plain('A flag of the demo'),
          key: 'demo.flag',
          label: plain('Demo flag'),
          problem: null,
        },
      ];

const TITLES: Readonly<Record<SectionId, string>> = { demo: 'Demo', general: 'General' };

const pageOf = (id: SectionId, readOnly: boolean): SettingsPageModel => ({
  description: `The ${TITLES[id]} settings`,
  editor: null,
  id,
  rows: rowsOf(id, readOnly),
  title: plain(TITLES[id]),
});

const modelOf = (
  draft: Draft,
  current: SectionId,
  spies: Spies,
  open: (id: SectionId) => void,
): SettingsScreenModel => {
  const listed = draft.sections ?? [
    { id: 'general', matches: null },
    { id: 'demo', matches: null },
  ];
  const query = draft.query ?? '';
  const active = query.trim() !== '';

  return {
    close: spies.close,
    notice: draft.notice ?? null,
    page: draft.page === undefined ? pageOf(current, draft.readOnly ?? false) : draft.page,
    search: {
      active,
      change: spies.change,
      hint: active ? 'Esc clears the search.' : null,
      nothing: draft.page === null ? `Nothing matches “${query}”` : null,
      query,
    },
    sections: listed.map(({ id, matches }): SettingsSectionModel => ({
      current: id === current,
      id,
      kind: id === 'general' ? 'core' : 'module',
      matches,
      open: (): void => {
        open(id);
      },
      title: TITLES[id],
    })),
    title: 'Settings',
  };
};

function Harness({ draft, spies }: { readonly draft: Draft; readonly spies: Spies }): ReactElement {
  const [current, setCurrent] = useState<SectionId>(draft.sections?.[0]?.id ?? 'general');
  const model = modelOf(draft, current, spies, (id) => {
    spies.open(id);
    setCurrent(id);
  });

  return (
    <I18nProvider core={dictionary} locale="en">
      <SettingsScreen editor={null} model={model} />
    </I18nProvider>
  );
}

const show = (draft: Draft = {}): Spies & { readonly unmount: () => void } => {
  const spies: Spies = { change: vi.fn(), close: vi.fn(), open: vi.fn() };
  const { unmount } = render(<Harness draft={draft} spies={spies} />);

  return { ...spies, unmount };
};

const nav = (): HTMLElement => screen.getByRole('navigation', { name: 'Settings sections' });
const searchbox = (): HTMLElement => screen.getByRole('searchbox', { name: 'Search settings' });
const sectionButton = (name: string): HTMLElement =>
  within(nav()).getByRole('button', { name: new RegExp(`^${name}`) });

describe('SettingsScreen', () => {
  describe('negative cases', () => {
    it('Enter with no match changes nothing', () => {
      const spies = show({ page: null, query: 'xyz', sections: [] });
      searchbox().focus();
      fireEvent.keyDown(searchbox(), { key: 'Enter' });

      expect(searchbox()).toHaveFocus();
      expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Nothing matches “xyz”');
      expect(spies.change).not.toHaveBeenCalled();
      expect(spies.close).not.toHaveBeenCalled();
      expect(spies.open).not.toHaveBeenCalled();
    });

    it('a section without a match is not in the list while searching', () => {
      show({ query: 'theme', sections: [{ id: 'general', matches: 1 }] });

      expect(
        within(nav())
          .getAllByRole('button')
          .map((button) => button.textContent),
      ).toEqual(['General1']);
    });

    it('Escape in a non-empty search clears it and keeps the screen', () => {
      const spies = show({ query: 'theme', sections: [{ id: 'general', matches: 1 }] });
      fireEvent.keyDown(searchbox(), { key: 'Escape' });

      expect(spies.change).toHaveBeenCalledTimes(1);
      expect(spies.change).toHaveBeenCalledWith('');
      expect(spies.close).not.toHaveBeenCalled();
      expect(searchbox()).toHaveFocus();
    });

    it("Escape on a row's control with a query clears it, focuses the search and keeps the screen", () => {
      const spies = show({ query: 'theme', sections: [{ id: 'general', matches: 1 }] });
      const control = screen.getByRole('radio', { name: 'dark' });
      control.focus();
      fireEvent.keyDown(control, { key: 'Escape' });

      expect(spies.change).toHaveBeenCalledTimes(1);
      expect(spies.change).toHaveBeenCalledWith('');
      expect(spies.close).not.toHaveBeenCalled();
      expect(searchbox()).toHaveFocus();
    });

    it('Escape on a section button with a query clears it, focuses the search and keeps the screen', () => {
      const spies = show({ query: 'theme', sections: [{ id: 'general', matches: 1 }] });
      sectionButton('General').focus();
      fireEvent.keyDown(sectionButton('General'), { key: 'Escape' });

      expect(spies.change).toHaveBeenCalledTimes(1);
      expect(spies.change).toHaveBeenCalledWith('');
      expect(spies.close).not.toHaveBeenCalled();
      expect(searchbox()).toHaveFocus();
    });

    it('Escape with a query that something else used changes nothing', () => {
      const spies = show({ query: 'theme', sections: [{ id: 'general', matches: 1 }] });
      const region = screen.getByRole('region', { name: 'Settings' });
      region.addEventListener('keydown', (event) => {
        event.preventDefault();
      });
      fireEvent.keyDown(region, { key: 'Escape' });

      expect(spies.change).not.toHaveBeenCalled();
      expect(spies.close).not.toHaveBeenCalled();
    });

    it('Escape inside an open select does not close the screen', () => {
      const spies = show();
      fireEvent.keyDown(screen.getByRole('combobox', { name: 'Language' }), { key: 'Escape' });
      const region = screen.getByRole('region', { name: 'Settings' });
      region.addEventListener('keydown', (event) => {
        event.preventDefault();
      });
      fireEvent.keyDown(region, { key: 'Escape' });

      expect(spies.close).not.toHaveBeenCalled();
    });

    it('a read-only page disables every control and shows the notice', () => {
      show({
        notice: { text: 'The settings file was written by a newer version.', title: 'The settings cannot be changed' },
        readOnly: true,
      });
      const controls = [
        ...screen.getAllByRole('radio'),
        ...screen.queryAllByRole('switch'),
        ...screen.getAllByRole('combobox'),
      ];

      expect(controls.length).toBeGreaterThan(0);
      for (const control of controls) {
        expect(control.hasAttribute('disabled') || control.getAttribute('aria-disabled') === 'true').toBe(true);
      }
      expect(screen.getByText('The settings cannot be changed')).toBeInTheDocument();
      expect(screen.getByText('The settings file was written by a newer version.')).toBeInTheDocument();
    });
  });

  describe('positive cases', () => {
    it('the current section has the focus on open, not the search field', () => {
      show();

      expect(sectionButton('General')).toHaveFocus();
      expect(searchbox()).not.toHaveFocus();
    });

    it('the current section is marked aria-current and no other', () => {
      show();

      expect(sectionButton('General')).toHaveAttribute('aria-current', 'page');
      expect(sectionButton('General')).toHaveAttribute('tabindex', '0');
      expect(sectionButton('Demo')).not.toHaveAttribute('aria-current');
      expect(sectionButton('Demo')).toHaveAttribute('tabindex', '-1');
    });

    it('ArrowDown and ArrowUp move between the sections and open them', () => {
      const spies = show();
      fireEvent.keyDown(sectionButton('General'), { key: 'ArrowUp' });

      expect(spies.open).not.toHaveBeenCalled();

      fireEvent.keyDown(sectionButton('General'), { key: 'ArrowDown' });

      expect(spies.open).toHaveBeenLastCalledWith('demo');
      expect(sectionButton('Demo')).toHaveFocus();
      expect(sectionButton('Demo')).toHaveAttribute('aria-current', 'page');

      fireEvent.keyDown(sectionButton('Demo'), { key: 'ArrowDown' });

      expect(spies.open).toHaveBeenCalledTimes(1);

      fireEvent.keyDown(sectionButton('Demo'), { key: 'ArrowUp' });

      expect(spies.open).toHaveBeenLastCalledWith('general');
      expect(sectionButton('General')).toHaveFocus();
    });

    it('Home and End open the first and the last section', () => {
      const spies = show();
      fireEvent.keyDown(sectionButton('General'), { key: 'End' });

      expect(spies.open).toHaveBeenLastCalledWith('demo');
      expect(sectionButton('Demo')).toHaveFocus();

      fireEvent.keyDown(sectionButton('Demo'), { key: 'Home' });

      expect(spies.open).toHaveBeenLastCalledWith('general');
      expect(sectionButton('General')).toHaveFocus();
    });

    it('Escape with an empty search closes', () => {
      const spies = show();
      fireEvent.keyDown(searchbox(), { key: 'Escape' });

      expect(spies.close).toHaveBeenCalledTimes(1);
      expect(spies.change).not.toHaveBeenCalled();
    });

    it('Escape with an empty search closes from a section button', () => {
      const spies = show();
      fireEvent.keyDown(sectionButton('Demo'), { key: 'Escape' });

      expect(spies.close).toHaveBeenCalledTimes(1);
      expect(spies.change).not.toHaveBeenCalled();
    });

    it('the Back button closes', () => {
      const spies = show();
      fireEvent.click(screen.getByRole('button', { name: 'Back to the panels' }));

      expect(spies.close).toHaveBeenCalledTimes(1);
    });

    it('Enter in the search focuses the first matching control', () => {
      show();
      fireEvent.keyDown(searchbox(), { key: 'Enter' });

      expect(screen.getByRole('radio', { name: 'dark' })).toHaveFocus();
    });

    it('the matches are marked', () => {
      const general = pageOf('general', false);
      const language = general.rows[1];
      if (language === undefined) throw new Error('the language row is missing');
      show({
        page: {
          ...general,
          rows: [
            {
              ...language,
              label: [
                { mark: true, text: 'Lang' },
                { mark: false, text: 'Language'.slice('Lang'.length) },
              ],
            },
          ],
        },
        query: 'lang',
        sections: [{ id: 'general', matches: 1 }],
      });
      const rows = screen.getAllByRole('group');

      expect(rows).toHaveLength(1);
      // eslint-disable-next-line testing-library/no-node-access -- <mark> has no role to query by
      expect([...(rows[0]?.querySelectorAll('mark') ?? [])].map((mark) => mark.textContent)).toEqual(['Lang']);
      expect(screen.getByText('Esc clears the search.')).toBeInTheDocument();
    });

    it('a section shows its count of matching settings', () => {
      show({
        query: 'a',
        sections: [
          { id: 'general', matches: 2 },
          { id: 'demo', matches: 0 },
        ],
      });

      expect(within(sectionButton('General')).getByLabelText('2 matching settings')).toHaveTextContent('2');
      expect(sectionButton('Demo')).toHaveTextContent(/^Demo$/);
    });

    it('the Modules heading shows only with a module section', () => {
      const { unmount } = show();

      expect(within(nav()).getByText('Modules')).toBeInTheDocument();
      unmount();

      show({ sections: [{ id: 'general', matches: null }] });

      expect(within(nav()).queryByText('Modules')).not.toBeInTheDocument();
    });

    it('the focus goes back to what had it when the screen unmounts', () => {
      const before = document.createElement('button');
      document.body.append(before);
      before.focus();
      const { unmount } = show();

      expect(sectionButton('General')).toHaveFocus();

      unmount();

      expect(before).toHaveFocus();
      before.remove();
    });
  });
});
