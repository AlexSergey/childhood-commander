import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { type ReactElement, StrictMode } from 'react';
import { describe, expect, it } from 'vitest';

import type { AppInfo, Dictionary, SettingsView, Snapshot } from '../ipc/bindings.generated';
import type { ThemeKit } from '../kit';

import { calls, mockCore, pushEvents, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { appInfo, demoDictionary, dictionary, events, settingsView, snapshot, text } from '../test/fixtures';
import { plainKit } from '../test/plain-kit';
import { App } from './app';

const swappedKit: ThemeKit = {
  ...plainKit,
  Frame: (props): ReactElement => (
    <div data-testid="kit-swapped">
      <plainKit.Frame {...props} />
    </div>
  ),
};

const loaders = {
  modern: (): Promise<ThemeKit> => Promise.resolve(plainKit),
  plain: (): Promise<ThemeKit> => Promise.resolve(swappedKit),
};

const answers = {
  appInfo: (): AppInfo => appInfo,
  getDictionary: (): Dictionary => ({ ...dictionary, ...demoDictionary }),
  getSettings: (): SettingsView => settingsView,
  hello: (): Snapshot => ({ ...snapshot, theme: 'modern' }),
  showRows: (): null => null,
};

const renderApp = (): void => {
  render(
    <StrictMode>
      <App loaders={loaders} store={createCoreStore()} />
    </StrictMode>,
  );
};

describe('App', () => {
  describe('negative cases', () => {
    it('shows connecting until the snapshot and the dictionary are in', async () => {
      mockCore({ ...answers, hello: () => new Promise<never>(() => undefined) });

      renderApp();

      expect(await screen.findByText('Connecting to the core…')).toBeInTheDocument();
      expect(screen.queryByRole('heading')).not.toBeInTheDocument();
    });

    it('shows why the start failed instead of connecting forever', async () => {
      mockCore({ ...answers, hello: () => refuse('internal', text('core.error.internal')) });

      renderApp();

      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent('The app could not start.');
      expect(alert).toHaveTextContent('core.error.internal');
      expect(screen.queryByText('Connecting to the core…')).not.toBeInTheDocument();
    });

    it('shows why the start failed when the dictionary does not load', async () => {
      mockCore({ ...answers, getDictionary: () => refuse('unknown-locale', text('core.error.unknown-locale')) });

      renderApp();

      expect(await screen.findByRole('alert')).toHaveTextContent('core.error.unknown-locale');
    });

    it('an unknown theme loads modern', async () => {
      mockCore({ ...answers, hello: () => ({ ...snapshot, theme: 'unheard-of' }) });

      render(<App loaders={loaders} store={createCoreStore()} />);

      expect(await screen.findByTestId('kit-plain')).toBeInTheDocument();
    });

    it('a theme that fails to load draws modern and tells the user', async () => {
      mockCore({ ...answers, hello: () => ({ ...snapshot, theme: 'plain' }) });
      const failing = { ...loaders, plain: (): Promise<ThemeKit> => Promise.reject(new Error('chunk missing')) };

      render(<App loaders={failing} store={createCoreStore()} />);

      expect(await screen.findByTestId('kit-plain')).toBeInTheDocument();
      expect(screen.getByRole('status')).toHaveTextContent('The theme could not be loaded; the default one is shown.');
    });

    it('shows a failure instead of connecting forever when modern does not load either', async () => {
      mockCore({ ...answers, hello: () => ({ ...snapshot, theme: 'plain' }) });
      const reject = (): Promise<ThemeKit> => Promise.reject(new Error('chunk missing'));

      render(<App loaders={{ modern: reject, plain: reject }} store={createCoreStore()} />);

      expect(await screen.findByRole('alert')).toHaveTextContent('The screen could not be loaded.');
      expect(screen.queryByText('Connecting to the core…')).not.toBeInTheDocument();
    });

    it("a refused command shows the core's text and changes nothing else", async () => {
      // The click also reaches the panel, which activates itself; both are refused.
      const refused = (): never => refuse('zone-gone', text('demo.error.failed'));
      mockCore({ ...answers, activatePanel: refused, openZone: refused });
      renderApp();

      fireEvent.click((await screen.findAllByRole('tab', { name: 'Backup' }))[0] as HTMLElement);

      expect(await screen.findByRole('status')).toHaveTextContent('The demo failed');
      expect(screen.getByText('notes.txt')).toBeInTheDocument();
      expect(screen.getByRole('region', { name: 'Right panel' })).toBeInTheDocument();
    });
  });

  describe('positive cases', () => {
    it('draws both panels through the kit', async () => {
      mockCore(answers);
      renderApp();

      expect(await screen.findByRole('region', { name: 'Left panel' })).toHaveTextContent('Documents');
      expect(screen.getByRole('region', { name: 'Right panel' })).toHaveTextContent('Empty');
      expect(screen.getByTestId('kit-plain')).toBeInTheDocument();
    });

    it("swaps the kit on theme-changed and keeps the panels' state", async () => {
      mockCore(answers);
      renderApp();
      await screen.findByRole('region', { name: 'Left panel' });
      pushEvents(events.panelChanged);
      await waitFor(() => {
        expect(screen.getAllByRole('region')).toHaveLength(2);
      });

      pushEvents({ theme: 'plain', type: 'theme-changed' });

      expect(await screen.findByTestId('kit-swapped')).toBeInTheDocument();
      expect(screen.getByRole('region', { name: 'Left panel' })).toHaveTextContent('notes.txt');
      expect(calls().filter((call) => call.command === 'hello')).toHaveLength(1);
    });

    it('ignores an older theme that finishes loading after a newer one', async () => {
      let finishOlder: (kit: ThemeKit) => void = () => undefined;
      const slow = {
        ...loaders,
        plain: (): Promise<ThemeKit> =>
          new Promise((resolve) => {
            finishOlder = resolve;
          }),
      };
      mockCore({ ...answers, hello: () => ({ ...snapshot, theme: 'plain' }) });

      render(<App loaders={slow} store={createCoreStore()} />);
      await waitFor(() => {
        expect(calls().some((call) => call.command === 'get_dictionary')).toBe(true);
      });
      pushEvents({ theme: 'modern', type: 'theme-changed' });
      expect(await screen.findByTestId('kit-plain')).toBeInTheDocument();

      finishOlder(swappedKit);

      await waitFor(() => {
        expect(screen.getByTestId('kit-plain')).toBeInTheDocument();
      });
      expect(screen.queryByTestId('kit-swapped')).not.toBeInTheDocument();
    });

    it('loads the new dictionary on locale-changed', async () => {
      mockCore({
        ...answers,
        getDictionary: (args) => (args.locale === 'ru' ? { 'ui.app.title': '{name} · Версия {version}' } : dictionary),
      });
      renderApp();
      await screen.findByRole('heading', { name: 'Childhood Commander · Version 0.1.0' });

      pushEvents(events.localeChanged);

      expect(await screen.findByRole('heading', { name: 'Childhood Commander · Версия 0.1.0' })).toBeInTheDocument();
    });

    it('choosing a language sends update_setting core.ui.locale and the screen follows the new dictionary', async () => {
      const withRussian: SettingsView = {
        ...settingsView,
        settings: settingsView.settings.map((setting) =>
          setting.key === 'core.ui.locale'
            ? {
                ...setting,
                options: [...setting.options, { label: text('core.ui.locale.option.ru'), value: 'ru' }],
              }
            : setting,
        ),
      };
      const english: Dictionary = { ...dictionary, 'core.ui.locale.option.ru': 'Russian' };
      mockCore({
        ...answers,
        getDictionary: (args) =>
          args.locale === 'ru'
            ? {
                'core.files.count': 'Файлы',
                'core.ui.locale.label': 'Язык',
                'ui.app.title': '{name} · Версия {version}',
              }
            : english,
        getSettings: () => withRussian,
        updateSetting: () => {
          pushEvents({ key: 'core.ui.locale', type: 'setting-changed', value: 'ru' }, events.localeChanged);
        },
      });
      renderApp();
      await screen.findByRole('region', { name: 'Left panel' });
      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));

      fireEvent.click(within(await screen.findByRole('region', { name: 'Settings' })).getByLabelText('Russian'));

      expect(await screen.findByText('Язык')).toBeInTheDocument();
      expect(await screen.findByRole('heading', { name: 'Childhood Commander · Версия 0.1.0' })).toBeInTheDocument();
      expect(
        within(screen.getByRole('region', { hidden: true, name: 'Left panel' })).getByText('Файлы'),
      ).toBeInTheDocument();
      expect(calls().find((call) => call.command === 'update_setting')?.args).toEqual({
        update: { key: 'core.ui.locale', value: 'ru' },
      });
    });

    it('shows the running operation and drops it when it finishes', async () => {
      mockCore(answers);
      renderApp();
      await screen.findByRole('region', { name: 'Left panel' });

      pushEvents(events.operationStarted, events.operationProgress);

      expect(await screen.findByRole('progressbar', { name: 'Copying 4 items' })).toBeInTheDocument();
      pushEvents(events.operationFinished);
      await waitFor(() => {
        expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
      });
    });

    it('shows a module view in a dialog and closes it', async () => {
      mockCore({ ...answers, closeView: () => undefined });
      renderApp();
      await screen.findByRole('region', { name: 'Left panel' });

      pushEvents(events.moduleShows);

      const dialog = await screen.findByRole('dialog', { name: 'Demo' });
      expect(dialog).toHaveTextContent('Hello from the demo');

      fireEvent.click(screen.getByRole('button', { name: 'Close' }));
      await waitFor(() => {
        expect(calls().some((call) => call.command === 'close_view')).toBe(true);
      });
      pushEvents(events.viewClosed);

      await waitFor(() => {
        expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      });
    });
  });
});
