import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import type { ThemeKit } from '../kit';

import { I18nProvider } from '../i18n';
import { calls, mockCore } from '../ipc/mock';
import { KitProvider } from '../kit';
import { CoreContext, createCoreStore } from '../state/store';
import { appInfo, dictionary, events, settingsView, snapshot, text, viewerView } from '../test/fixtures';
import { plainKit } from '../test/plain-kit';
import { trashQuestion } from '../test/questions';
import { modernKit } from '../themes/modern';
import { Screen } from './screen';

const show = (store = createCoreStore(), themeNotice: null | string = null, kit: ThemeKit = plainKit): void => {
  render(
    <CoreContext value={store}>
      <I18nProvider core={dictionary} locale="en">
        <KitProvider kit={kit}>
          <Screen themeNotice={themeNotice} />
        </KitProvider>
      </I18nProvider>
    </CoreContext>,
  );
};

// A store as after the start: the snapshot with its keys (the comma opens the settings), the settings and the info.
const started = (withSettings = true): ReturnType<typeof createCoreStore> => {
  const store = createCoreStore();

  store.dispatch({
    snapshot: {
      ...snapshot,
      keymap: [
        ...snapshot.keymap,
        { chord: { key: 'ArrowDown', modifiers: [] }, command: { kind: 'move-cursor', to: { kind: 'next' } } },
        { chord: { key: 'p', modifiers: ['shift', 'command'] }, command: { kind: 'open-palette' } },
      ],
    },
    type: 'snapshot-loaded',
  });
  store.dispatch({ info: appInfo, type: 'app-info-loaded' });

  if (withSettings) {
    store.dispatch({ settings: settingsView, type: 'settings-loaded' });
  }

  return store;
};

beforeEach(() => {
  // happy-dom has no modal dialog: showModal opens it.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
  };
});

describe('Screen', () => {
  describe('negative cases', () => {
    it('draws no panel and an empty title before the core has answered', () => {
      show();

      expect(screen.queryByRole('region')).not.toBeInTheDocument();
      expect(screen.getByRole('heading')).toBeEmptyDOMElement();
    });

    it('draws no banner in a release build', () => {
      show(started());

      expect(screen.queryByRole('note')).not.toBeInTheDocument();
    });

    it('draws no mark without an agent', () => {
      show(started());

      expect(screen.queryByText('An agent controls this window')).not.toBeInTheDocument();
    });

    it('draws no progress while no operation runs', () => {
      show();

      expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
    });

    it('no outcome while an operation runs', () => {
      const store = started();
      show(store);
      act(() => {
        store.dispatch(events.operationFinished);
        store.dispatch({ ...events.operationStarted, operation: 4 });
      });

      expect(screen.getByRole('progressbar', { name: 'Copying 4 items' })).toBeInTheDocument();
      expect(screen.queryByText('Copied 4 items.')).not.toBeInTheDocument();
    });

    it('a refusal shows no strip, and no key reaches the core while its dialog is open', () => {
      mockCore({});
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch(events.operationRefused);
      });

      expect(screen.queryByRole('status')).not.toBeInTheDocument();
      fireEvent.keyDown(document.body, { key: 'ArrowDown' });
      fireEvent.keyDown(document.body, { key: ',', metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('a success opens no dialog', () => {
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch(events.operationFinished);
      });

      expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
      expect(screen.getByRole('status')).toHaveTextContent('Copied 4 items.');
    });

    it('keys do not reach the core while the settings are open', () => {
      mockCore({});
      show(started(), null, modernKit);
      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
      const settings = screen.getByRole('region', { name: 'Settings' });

      fireEvent.keyDown(document.body, { key: 'ArrowDown' });
      fireEvent.keyDown(document.body, { key: ',', metaKey: true });
      fireEvent.keyDown(within(settings).getByRole('button', { name: 'Back to the panels' }), { key: 'ArrowDown' });
      fireEvent.keyDown(within(settings).getByRole('button', { name: 'General' }), { key: 'ArrowDown' });

      expect(calls()).toEqual([]);
    });

    it('with the settings refused at the start the gear opens nothing and the keys still reach the core', () => {
      mockCore({ moveCursor: () => undefined });
      show(started(false), null, modernKit);
      const gear = screen.getByRole('button', { name: 'Settings' });

      fireEvent.click(gear);

      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();
      expect(gear).toHaveAttribute('aria-pressed', 'false');
      expect(screen.getByRole('main')).not.toHaveAttribute('inert');

      fireEvent.keyDown(document.body, { key: 'ArrowDown' });

      expect(calls().map((call) => call.command)).toEqual(['move_cursor']);
    });

    it('a press while the settings load is not remembered: they do not appear by themselves once loaded', () => {
      mockCore({});
      const store = started(false);
      show(store, null, modernKit);
      const gear = screen.getByRole('button', { name: 'Settings' });

      fireEvent.click(gear);
      fireEvent.keyDown(document.body, { key: ',', metaKey: true });
      act(() => {
        store.dispatch({ settings: settingsView, type: 'settings-loaded' });
      });

      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();
      expect(gear).toHaveAttribute('aria-pressed', 'false');

      fireEvent.click(gear);

      expect(screen.getByRole('region', { name: 'Settings' })).toBeInTheDocument();
      expect(gear).toHaveAttribute('aria-pressed', 'true');
    });

    it('opening the settings sends no command', () => {
      mockCore({});
      show(started());

      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));

      expect(screen.getByRole('region', { name: 'Settings' })).toBeInTheDocument();
      expect(calls()).toEqual([]);
    });

    it('draws no settings before the gear is used', () => {
      show(started());

      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Settings' })).toHaveAttribute('aria-pressed', 'false');
    });

    it('keys do not reach the core while a question is shown', () => {
      mockCore({});
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch({ question: trashQuestion(['notes.txt']), type: 'question-asked' });
      });

      fireEvent.keyDown(document.body, { key: 'F2' });
      fireEvent.keyDown(document.body, { key: 'ArrowDown' });

      expect(calls()).toEqual([]);
    });

    it('Escape in a module view over the settings closes the view and leaves the settings open', () => {
      mockCore({ closeView: () => undefined });
      const store = started();
      show(store, null, modernKit);
      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
      act(() => {
        store.dispatch(events.moduleShows);
      });

      fireEvent.keyDown(screen.getByRole('dialog', { name: 'demo.view.title' }), { key: 'Escape' });

      expect(calls().map((call) => call.command)).toEqual(['close_view']);
      expect(screen.getByRole('region', { name: 'Settings' })).toBeInTheDocument();
    });

    it('Escape with a query clears the query and leaves the settings open', () => {
      show(started(), null, modernKit);
      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
      const search = screen.getByRole('searchbox', { name: 'Search settings' });
      fireEvent.change(search, { target: { value: 'lang' } });

      fireEvent.keyDown(search, { key: 'Escape' });

      expect(search).toHaveValue('');
      expect(screen.getByRole('region', { name: 'Settings' })).toBeInTheDocument();
    });
    it('no key reaches the keymap while a breakdown is open', () => {
      mockCore({ activatePanel: () => null });
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch({
          ...events.keymapChanged,
          keymap: [{ chord: { key: 'Tab', modifiers: [] }, command: { kind: 'switch-panel' } }],
        });
        store.dispatch(events.breakdownChanged);
      });

      fireEvent.keyDown(document.body, { key: 'Tab' });

      expect(calls().map((call) => call.command)).not.toContain('activate_panel');
    });

    it('the panels are inert under the viewer', () => {
      mockCore({});
      const store = started();
      show(store, null, modernKit);

      act(() => {
        store.dispatch(events.viewerChanged);
      });

      expect(screen.getByRole('main', { hidden: true })).toHaveAttribute('inert');
      // eslint-disable-next-line testing-library/no-node-access -- the frame's wrapper of the bar has no role
      expect(screen.getByRole('toolbar', { hidden: true, name: 'Actions' }).parentElement).toHaveAttribute('inert');
    });

    it('a view that changes under an open viewer moves no focus', () => {
      mockCore({});
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch(events.viewerChanged);
      });
      const close = screen.getByRole('button', { name: 'Close the viewer' });
      close.focus();

      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: { ...viewerView, viewer: 2 } });
      });

      expect(close).toHaveFocus();
    });
  });

  describe('positive cases', () => {
    it("the screen passes the agent's mark to the frame", () => {
      mockCore({ disconnectAgent: () => null });
      const store = started();

      store.dispatch(events.agentConnected);
      show(store);
      fireEvent.click(
        within(screen.getByText('An agent controls this window')).getByRole('button', { name: 'Disconnect' }),
      );

      expect(calls()).toEqual([{ args: {}, command: 'disconnect_agent' }]);
    });

    it("the screen passes the agent's list to the frame", () => {
      const store = started();
      store.dispatch(events.agentConnected);
      store.dispatch(events.agentCommand);
      show(store);

      expect(screen.getByRole('listitem')).toHaveTextContent('1 Opened a folder left · docs Done');
      fireEvent.click(screen.getByRole('button', { name: 'What the agent did' }));
      expect(screen.queryByRole('listitem')).not.toBeInTheDocument();
    });

    it('the outcome replaces the progress when the operation ends', () => {
      const store = started();
      show(store);
      act(() => {
        store.dispatch(events.operationStarted);
        store.dispatch(events.operationProgress);
      });

      expect(screen.getByRole('progressbar', { name: 'Copying 4 items' })).toBeInTheDocument();

      act(() => {
        store.dispatch(events.operationFinished);
      });

      expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
      expect(screen.getByRole('status')).toHaveTextContent('Copied 4 items.');
    });

    it('a refusal is told in a dialog with its reason; OK closes it and gives the keys back', () => {
      mockCore({ moveCursor: () => undefined });
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch(events.operationRefused);
      });
      const dialog = screen.getByRole('alertdialog', { name: 'Nothing was copied.' });

      expect(dialog).toHaveTextContent(
        'RefusedThe items are already in that folder; use Copy as to copy under a new name.',
      );
      expect(within(dialog).getByRole('button', { name: 'OK' })).toHaveFocus();

      fireEvent.click(within(dialog).getByRole('button', { name: 'OK' }));
      fireEvent.keyDown(document.body, { key: 'ArrowDown' });

      expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
      expect(screen.queryByRole('status')).not.toBeInTheDocument();
      expect(calls().map((call) => call.command)).toEqual(['move_cursor']);
    });

    it('the question slot draws the shown question', () => {
      const store = started();
      show(store);
      act(() => {
        store.dispatch({ question: trashQuestion(['notes.txt']), type: 'question-asked' });
      });

      expect(within(screen.getByRole('dialog')).getByText('notes.txt')).toBeInTheDocument();
    });

    it('the keys come back when the question closes', () => {
      mockCore({ moveCursor: () => undefined });
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch({ question: trashQuestion(['notes.txt']), type: 'question-asked' });
      });
      fireEvent.keyDown(document.body, { key: 'ArrowDown' });
      act(() => {
        store.dispatch({ question: 1, type: 'question-closed' });
      });

      fireEvent.keyDown(document.body, { key: 'ArrowDown' });

      expect(calls().map((call) => call.command)).toEqual(['move_cursor']);
    });

    it('draws the title once the app info is in', () => {
      const store = createCoreStore();

      store.dispatch({ info: appInfo, type: 'app-info-loaded' });
      show(store);

      expect(screen.getByRole('heading')).toHaveTextContent('Childhood Commander');
    });

    it("the screen passes the build's banner to the frame", () => {
      const store = createCoreStore();

      store.dispatch({ info: { ...appInfo, build: { kind: 'dry-run' } }, type: 'app-info-loaded' });
      show(store);

      expect(screen.getByRole('note')).toHaveTextContent('Development build · nothing is written outside a sandbox');
    });

    it('draws the notice of a theme that failed', () => {
      show(createCoreStore(), 'The theme failed');

      expect(screen.getByRole('status')).toHaveTextContent('The theme failed');
    });

    it('the gear toggles the settings', () => {
      show(started(), null, modernKit);
      const gear = screen.getByRole('button', { name: 'Settings' });

      fireEvent.click(gear);

      const settings = screen.getByRole('region', { name: 'Settings' });
      expect(within(settings).getByText('Language')).toBeInTheDocument();
      expect(within(settings).queryByText('Divider position')).not.toBeInTheDocument();
      expect(gear).toHaveAttribute('aria-pressed', 'true');
      expect(screen.getByRole('main', { hidden: true })).toHaveAttribute('inert');

      fireEvent.click(gear);

      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();
      expect(gear).toHaveAttribute('aria-pressed', 'false');
      expect(screen.getByRole('main')).not.toHaveAttribute('inert');
    });

    it('the palette pauses the keymap', async () => {
      mockCore({ findCommands: () => [], moveCursor: () => undefined });
      const store = started();
      show(store, null, modernKit);

      fireEvent.keyDown(document.body, { key: 'P', metaKey: true, shiftKey: true });
      await screen.findByRole('dialog', { name: 'Find a command' });
      fireEvent.keyDown(document.body, { key: 'ArrowDown' });
      fireEvent.keyDown(document.body, { key: ',', metaKey: true });

      expect(calls().map((call) => call.command)).toEqual(['find_commands']);
      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();
    });

    it('a question shown closes the palette and it stays closed when the question does', async () => {
      mockCore({ findCommands: () => [] });
      const store = started();
      show(store, null, modernKit);
      fireEvent.keyDown(document.body, { key: 'P', metaKey: true, shiftKey: true });
      await screen.findByRole('dialog', { name: 'Find a command' });

      act(() => {
        store.dispatch({ question: trashQuestion(['notes.txt']), type: 'question-asked' });
      });
      expect(screen.queryByRole('dialog', { name: 'Find a command' })).not.toBeInTheDocument();
      act(() => {
        store.dispatch({ question: 1, type: 'question-closed' });
      });

      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });

    it('Enter on a line closes the palette, then its command runs as its key would', async () => {
      mockCore({
        findCommands: () => [
          {
            chord: { key: ',', modifiers: ['command'] },
            command: { kind: 'open-settings' },
            enabled: true,
            marks: [],
            place: [],
            title: text('core.command.open-settings.name'),
          },
        ],
      });
      const store = started();
      show(store, null, modernKit);
      fireEvent.keyDown(document.body, { key: 'P', metaKey: true, shiftKey: true });
      await screen.findByRole('option');

      fireEvent.keyDown(screen.getByRole('combobox'), { key: 'Enter' });

      expect(await screen.findByRole('region', { name: 'Settings' })).toBeInTheDocument();
      expect(screen.queryByRole('dialog', { name: 'Find a command' })).not.toBeInTheDocument();
    });

    it('⌘, opens the settings', () => {
      show(started());

      fireEvent.keyDown(document.body, { key: ',', metaKey: true });

      expect(screen.getByRole('region', { name: 'Settings' })).toBeInTheDocument();
    });

    it('the settings screen starts fresh on every opening', () => {
      show(started(), null, modernKit);
      const gear = screen.getByRole('button', { name: 'Settings' });
      fireEvent.click(gear);
      fireEvent.click(screen.getByRole('button', { name: 'Demo' }));
      fireEvent.change(screen.getByRole('searchbox', { name: 'Search settings' }), { target: { value: 'flag' } });

      expect(screen.getByRole('button', { name: /Demo/ })).toHaveAttribute('aria-current', 'page');

      fireEvent.click(screen.getByRole('button', { name: 'Back to the panels' }));
      fireEvent.click(gear);

      expect(screen.getByRole('button', { name: 'General' })).toHaveAttribute('aria-current', 'page');
      expect(screen.getByRole('searchbox', { name: 'Search settings' })).toHaveValue('');
    });

    it('Escape and the Back button close it and give the focus back to the gear', () => {
      show(started(), null, modernKit);
      const gear = screen.getByRole('button', { name: 'Settings' });

      fireEvent.click(gear);

      const current = screen.getByRole('button', { current: 'page' });
      expect(current).toHaveFocus();

      fireEvent.keyDown(current, { key: 'Escape' });

      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();
      expect(gear).toHaveFocus();

      fireEvent.click(gear);
      fireEvent.click(screen.getByRole('button', { name: 'Back to the panels' }));

      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();
      expect(gear).toHaveFocus();
    });

    it('the keys section draws the key editor after its rows', async () => {
      mockCore({
        getKeyEditor: () => ({
          dropped: [],
          notice: null,
          preset: 'classic',
          rows: [
            {
              changed: false,
              chords: [{ chord: { key: 'Enter', modifiers: [] }, warning: null }],
              command: { kind: 'open' },
              context: 'panels',
              description: text('core.command.open.description'),
              title: text('core.command.open.name'),
            },
          ],
        }),
      });
      const store = started(false);
      store.dispatch({
        settings: {
          ...settingsView,
          sections: settingsView.sections.map((section) =>
            section.id === 'module.demo' ? { ...section, editor: 'keys' } : section,
          ),
        },
        type: 'settings-loaded',
      });
      show(store);

      fireEvent.keyDown(document.body, { key: ',', metaKey: true });
      fireEvent.click(screen.getByRole('button', { name: 'Demo' }));

      expect(await screen.findByRole('button', { name: 'Remove Enter' })).toBeInTheDocument();
      expect(screen.getByText('Demo flag')).toBeInTheDocument();
    });

    it('the commands section draws the commands editor after its rows', async () => {
      mockCore({
        getUserCommands: () => ({
          buttons: [],
          commands: [
            {
              args: [],
              folder: { kind: 'active-folder' },
              group: null,
              id: 1,
              name: 'Write args',
              output: 'hidden',
              program: '/bin/echo',
            },
          ],
          placeholders: [],
          runnable: [],
        }),
      });
      const store = started(false);
      store.dispatch({
        settings: {
          ...settingsView,
          sections: settingsView.sections.map((section) =>
            section.id === 'module.demo' ? { ...section, editor: 'commands' } : section,
          ),
        },
        type: 'settings-loaded',
      });
      show(store);

      fireEvent.keyDown(document.body, { key: ',', metaKey: true });
      fireEvent.click(screen.getByRole('button', { name: 'Demo' }));

      expect(await screen.findByText('Write args')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'New command' })).toBeInTheDocument();
      expect(screen.getByText('Demo flag')).toBeInTheDocument();
    });

    it('Escape in a draft field cancels the draft first and a second Escape closes the settings', async () => {
      mockCore({ getUserCommands: () => ({ buttons: [], commands: [], placeholders: [], runnable: [] }) });
      const store = started(false);
      store.dispatch({
        settings: {
          ...settingsView,
          sections: settingsView.sections.map((section) =>
            section.id === 'module.demo' ? { ...section, editor: 'commands' } : section,
          ),
        },
        type: 'settings-loaded',
      });
      show(store, null, modernKit);
      fireEvent.keyDown(document.body, { key: ',', metaKey: true });
      fireEvent.click(screen.getByRole('button', { name: 'Demo' }));
      fireEvent.click(await screen.findByRole('button', { name: 'New command' }));
      const name = await screen.findByRole('textbox', { name: 'Name' });

      fireEvent.keyDown(name, { key: 'Escape' });

      await waitFor(() => {
        expect(screen.queryByRole('textbox', { name: 'Name' })).not.toBeInTheDocument();
      });
      expect(screen.getByRole('region', { name: 'Settings' })).toBeInTheDocument();
      fireEvent.keyDown(screen.getByRole('button', { name: 'New command' }), { key: 'Escape' });
      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();
    });

    it('the focus returns to the panel', () => {
      mockCore({});
      const store = started();
      show(store, null, modernKit);
      const list = screen.getAllByRole('listbox')[0] as HTMLElement;
      list.focus();
      expect(list).toHaveFocus();

      act(() => {
        store.dispatch(events.viewerChanged);
      });

      expect(screen.getByRole('document')).toHaveFocus();

      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: null });
      });

      expect(screen.queryByRole('region', { name: 'Viewer' })).not.toBeInTheDocument();
      expect(list).toHaveFocus();
    });

    it('a question is drawn over the viewer', () => {
      mockCore({});
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch(events.viewerChanged);
      });

      act(() => {
        store.dispatch({ question: trashQuestion(['notes.txt']), type: 'question-asked' });
      });

      expect(screen.getByRole('dialog')).toBeInTheDocument();
      expect(screen.getByRole('region', { name: 'Viewer' })).toBeInTheDocument();
    });

    it('the settings are drawn over the viewer, which takes the focus back after', () => {
      mockCore({});
      const store = started();
      show(store, null, modernKit);
      act(() => {
        store.dispatch(events.viewerChanged);
      });
      const gear = screen.getByRole('button', { name: 'Settings' });
      gear.focus();

      fireEvent.click(gear);

      expect(screen.getByRole('region', { name: 'Settings' })).toBeInTheDocument();
      expect(screen.queryByRole('region', { name: 'Viewer' })).not.toBeInTheDocument();

      fireEvent.click(gear);

      expect(screen.getByRole('document')).toHaveFocus();
    });
  });
});
