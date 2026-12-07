import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { StrictMode } from 'react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { Dictionary, Snapshot } from '../ipc/bindings.generated';
import type { ThemeKit } from '../kit';

import { calls, type CoreAnswers, mockCore, pushEvents, type RecordedCall, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import {
  appInfo,
  demoDictionary,
  dictionary,
  events,
  FILE_ENTRIES,
  readOnlySettingsView,
  settingsView,
  snapshot,
  text,
} from '../test/fixtures';
import { withLayout } from '../test/layout';
import { plainKit } from '../test/plain-kit';
import { modernKit } from '../themes/modern';
import { App } from './app';

// Every kit the proof holds to the same behaviour; a new kit is added here.
const KITS: readonly (readonly [string, ThemeKit])[] = [
  ['modern', modernKit],
  ['plain', plainKit],
];

const chord = (key: string): { key: string; modifiers: [] } => ({ key, modifiers: [] });

const withKeys: Snapshot = {
  ...snapshot,
  actions: [
    {
      applies: 'anywhere',
      description: text('demo.action.peek.description'),
      id: 'demo.peek',
      key: chord('F2'),
      name: text('demo.action.peek.name'),
    },
  ],
  keymap: [
    { chord: chord('ArrowDown'), command: { kind: 'move-cursor', to: { kind: 'next' } } },
    { chord: chord('Enter'), command: { kind: 'open' } },
    { chord: chord('Tab'), command: { kind: 'switch-panel' } },
    { chord: chord('Space'), command: { kind: 'toggle-select' } },
    { chord: chord('F2'), command: { action: 'demo.peek', kind: 'run-action' } },
  ],
};

const words: Dictionary = {
  ...dictionary,
  ...demoDictionary,
  'demo.action.peek.description': 'Peek at the entry',
  'demo.action.peek.name': 'Peek',
};

const answers: Partial<CoreAnswers> = {
  activatePanel: () => undefined,
  appInfo: () => appInfo,
  closeView: () => undefined,
  getDictionary: () => words,
  getSettings: () => settingsView,
  hello: () => withKeys,
  moveCursor: () => undefined,
  openAncestor: () => undefined,
  openEntry: () => undefined,
  openParent: () => undefined,
  runAction: () => undefined,
  showRows: () => undefined,
  toggleSelect: () => undefined,
};

// What a kit sent to the core after the start: the loading commands are the same for every kit and left out, and so
// is the window of rows a kit asks for: a virtual list asks for the rows it shows, the plain kit draws all it has.
const LOADING = new Set(['app_info', 'get_dictionary', 'get_settings', 'hello', 'show_rows', 'subscribe']);
const sent = (): readonly RecordedCall[] => calls().filter((call) => !LOADING.has(call.command));

const show = async (kit: ThemeKit, over: Partial<CoreAnswers> = {}): Promise<() => void> => {
  mockCore({ ...answers, ...over });
  const { unmount } = render(
    <StrictMode>
      <App loaders={{ modern: () => Promise.resolve(kit) }} store={createCoreStore()} />
    </StrictMode>,
  );
  await screen.findByRole('region', { name: 'Left panel' });
  // The dictionary and the app info load after the snapshot: the screen is ready once its title is drawn.
  await screen.findByRole('heading', { name: 'Childhood Commander · Version 0.1.0' });

  return unmount;
};

let restoreLayout: () => void = () => undefined;

beforeEach(() => {
  // happy-dom lays nothing out: the list gets a height, so a virtual list draws its rows.
  restoreLayout = withLayout({ height: 480 });
  // happy-dom has no modal dialog: showModal opens it.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
  };
});

afterEach(() => {
  restoreLayout();
});

describe.each(KITS)('the %s kit', (_name, kit) => {
  describe('negative cases', () => {
    it('draws no module view before the core shows one', async () => {
      await show(kit);

      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });

    it('sends nothing for an unbound key', async () => {
      await show(kit);

      fireEvent.keyDown(document.body, { key: 'x' });

      expect(sent()).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('draws the banner of a sandbox', async () => {
      await show(kit, { appInfo: () => ({ ...appInfo, build: { kind: 'sandbox', path: '/s' } }) });

      expect(await screen.findByRole('note')).toHaveTextContent('Sandbox · /s');
    });

    it('draws every element of the contract', async () => {
      await show(kit, { runAction: () => refuse('action-gone', text('demo.error.failed')) });

      expect(screen.getByRole('heading', { name: 'Childhood Commander · Version 0.1.0' })).toBeInTheDocument();
      expect(screen.getByRole('region', { name: 'Left panel' })).toHaveTextContent('Documents');
      expect(screen.getByRole('region', { name: 'Right panel' })).toBeInTheDocument();
      expect(screen.getAllByRole('tablist', { name: 'Places' })).toHaveLength(2);
      expect(within(screen.getByRole('toolbar', { name: 'Actions' })).getByRole('button')).toHaveTextContent('Peek');
      expect(screen.getByRole('region', { name: 'Right panel' })).toHaveTextContent('Empty');
      expect(screen.getByRole('region', { name: 'Left panel' })).toHaveTextContent('4 files');
      const [leftTabs, rightTabs] = screen.getAllByRole('tablist', { name: 'Places' });
      expect(within(leftTabs as HTMLElement).getAllByRole('tab', { name: /Macintosh HD|Backup/ })).toHaveLength(2);
      expect(within(rightTabs as HTMLElement).getByRole('tab', { name: 'Backup' })).toHaveAttribute(
        'aria-selected',
        'true',
      );
      expect(leftTabs).toHaveTextContent('400 kB free of 1 MB');

      const gear = screen.getByRole('button', { name: 'Settings' });
      expect(gear).toHaveAttribute('aria-pressed', 'false');
      fireEvent.click(gear);

      expect(gear).toHaveAttribute('aria-pressed', 'true');
      const settings = within(screen.getByRole('region', { name: 'Settings' }));
      expect(settings.getByRole('group', { name: 'Language' })).toBeInTheDocument();
      fireEvent.click(settings.getByRole('button', { name: 'Demo' }));
      expect(settings.getByText('The stored value has the wrong type')).toBeInTheDocument();
      fireEvent.click(settings.getByRole('button', { name: 'Back to the panels' }));
      expect(screen.queryByRole('region', { name: 'Settings' })).not.toBeInTheDocument();

      fireEvent.keyDown(document.body, { key: 'F2' });

      expect(await screen.findByRole('status')).toHaveTextContent('The demo failed');
    });

    it('draws the rows of the window', async () => {
      const left = { ...snapshot.left, cursor: null, rows: { entries: [...FILE_ENTRIES], first: 20 }, total: 50 };
      await show(kit, { hello: () => ({ ...snapshot, left }) });

      const rows = within(screen.getByRole('region', { name: 'Left panel' })).getAllByRole('option');

      expect(rows.map((row) => row.textContent)).toEqual([
        expect.stringContaining('notes.txt'),
        expect.stringContaining('photo.png'),
      ]);
    });

    it('a click on an entry points the cursor at it', async () => {
      await show(kit);

      fireEvent.click(screen.getByRole('option', { name: /notes/ }));

      expect(sent()).toContainEqual({ args: { panel: 'left', to: { entry: 11, kind: 'to' } }, command: 'move_cursor' });
    });

    it('a running operation is drawn as a progress bar', async () => {
      await show(kit);

      pushEvents(events.operationProgress);

      expect(await screen.findByRole('progressbar', { name: '1 of 4 done' })).toHaveAttribute('max', '4');

      pushEvents(events.operationFinished);

      await waitFor(() => {
        expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
      });
    });

    it('draws a list, a progress and a confirm body of a module view', async () => {
      await show(kit);

      pushEvents({
        content: {
          body: { items: [{ text: text('demo.item.a') }, { text: text('demo.item.a') }], kind: 'list' },
          title: text('demo.title.list'),
        },
        module: 'demo',
        type: 'module-shows',
        view: 1,
      });
      pushEvents({
        content: {
          body: { done: 1, kind: 'progress', label: text('demo.label'), total: 2 },
          title: text('demo.title.progress'),
        },
        module: 'demo',
        type: 'module-shows',
        view: 2,
      });
      pushEvents({
        content: {
          body: {
            confirm: text('demo.yes'),
            items: [],
            kind: 'confirm',
            question: text('demo.question'),
            tone: 'normal',
          },
          title: text('demo.title.confirm'),
        },
        module: 'demo',
        type: 'module-shows',
        view: 3,
      });

      expect(
        await within(await screen.findByRole('dialog', { name: 'demo.title.list' })).findAllByText('demo.item.a'),
      ).toHaveLength(2);
      expect(
        within(await screen.findByRole('dialog', { name: 'demo.title.progress' })).getByRole('progressbar', {
          name: 'demo.label',
        }),
      ).toHaveAttribute('max', '2');
      const confirm = within(await screen.findByRole('dialog', { name: 'demo.title.confirm' }));
      expect(confirm.getByText('demo.question')).toBeInTheDocument();
      fireEvent.click(confirm.getByRole('button', { name: 'demo.yes' }));
      await waitFor(() => {
        expect(sent().map((call) => call.command)).toEqual(['close_view']);
      });
    });

    it('a module view pushed by the core is drawn and closed', async () => {
      await show(kit);

      pushEvents(events.moduleShows);
      const dialog = await screen.findByRole('dialog', { name: 'Demo' });
      expect(dialog).toHaveTextContent('Hello from the demo');
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
      await waitFor(() => {
        expect(sent().map((call) => call.command)).toEqual(['close_view']);
      });
      pushEvents(events.viewClosed);

      await waitFor(() => {
        expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      });
    });
  });
});

// What each kit sent while `act` ran on the same state, one list per kit, in the order of KITS.
const sentByEachKit = async (
  act: () => Promise<void> | void,
  over: Partial<CoreAnswers> = {},
): Promise<readonly (readonly RecordedCall[])[]> => {
  const recorded: (readonly RecordedCall[])[] = [];

  for (const [, kit] of KITS) {
    const unmount = await show(kit, over);

    await act();
    recorded.push([...sent()]);
    unmount();
  }

  return recorded;
};

describe('the kits together', () => {
  describe('negative cases', () => {
    it('the parent row draws ".." and no size in both kits', async () => {
      for (const [, kit] of KITS) {
        const unmount = await show(kit);
        const [row] = within(screen.getByRole('region', { name: 'Left panel' })).getAllByRole('option');

        expect(row?.textContent).toBe('..');
        unmount();
      }
    });
  });

  describe('positive cases', () => {
    it('a click on a folder of the path sends the same command in both kits', async () => {
      const [modern, plain] = await sentByEachKit(async () => {
        fireEvent.click(
          within(screen.getByRole('region', { name: 'Left panel' })).getByRole('button', { name: 'Users' }),
        );
        // The click also reaches the panel, which makes itself active.
        await waitFor(() => {
          expect(sent()).toHaveLength(2);
        });
      });

      expect(modern?.map((call) => call.command)).toEqual(['open_ancestor', 'activate_panel']);
      expect(modern?.[0]?.args).toEqual({ depth: 1, panel: 'left' });
      expect(plain).toEqual(modern);
    });

    it('the two kits really draw differently: only the plain one carries its marker', async () => {
      const markers: boolean[] = [];

      for (const [, kit] of KITS) {
        const unmount = await show(kit);

        markers.push(screen.queryByTestId('kit-plain') !== null);
        unmount();
      }

      expect(markers).toEqual([false, true]);
    });

    it('ArrowDown, Enter, Tab, Space and F2 send the same commands in the same order', async () => {
      const keys = ['ArrowDown', 'Enter', 'Tab', 'Space', 'F2'];

      const [modern, plain] = await sentByEachKit(async () => {
        for (const key of keys) {
          fireEvent.keyDown(document.body, { key: key === 'Space' ? ' ' : key });
        }

        await waitFor(() => {
          expect(sent()).toHaveLength(keys.length);
        });
      });

      expect(modern?.map((call) => call.command)).toEqual([
        'move_cursor',
        'open_entry',
        'activate_panel',
        'toggle_select',
        'run_action',
      ]);
      expect(plain).toEqual(modern);
    });

    it('a click on an entry sends the same command', async () => {
      const [modern, plain] = await sentByEachKit(() => {
        fireEvent.click(screen.getByRole('option', { name: /notes/ }));
      });

      expect(modern).not.toEqual([]);
      expect(plain).toEqual(modern);
    });

    it('opening the settings and choosing a language send the same commands', async () => {
      const [modern, plain] = await sentByEachKit(
        async () => {
          fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
          fireEvent.click(
            within(screen.getByRole('region', { name: 'Settings' })).getByRole('radio', { name: 'English' }),
          );
          await waitFor(() => {
            expect(sent()).not.toEqual([]);
          });
        },
        { updateSetting: () => undefined },
      );

      expect(modern?.map((call) => call.command)).toEqual(['update_setting']);
      expect(modern?.[0]?.args).toEqual({ update: { key: 'core.ui.locale', value: 'en' } });
      expect(plain).toEqual(modern);
    });

    it('the settings screen of both kits from one model', async () => {
      const drawn: unknown[] = [];

      for (const [, kit] of KITS) {
        const unmount = await show(kit, { getSettings: () => readOnlySettingsView });
        fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
        const region = screen.getByRole('region', { name: 'Settings' });
        fireEvent.change(within(region).getByRole('searchbox', { name: 'Search settings' }), {
          target: { value: 'lang' },
        });
        const settings = within(region);

        drawn.push({
          // eslint-disable-next-line testing-library/no-node-access -- a mark has no role to query
          marks: Array.from(region.querySelectorAll('mark'), (mark) => mark.textContent),
          notice: settings.getByRole('status').textContent,
          radios: ['System', 'English'].map((name) => [
            name,
            settings.getByRole('radio', { name }).matches(':disabled'),
          ]),
          rows: settings.getAllByRole('group').length,
          sections: within(settings.getByRole('navigation'))
            .getAllByRole('button')
            .map((button) => ({
              current: button.getAttribute('aria-current'),
              text: button.textContent,
            })),
          title: settings.getByRole('heading', { level: 1 }).textContent,
        });
        unmount();
      }

      expect(drawn[0]).toEqual({
        marks: ['Lang', 'lang'],
        notice:
          'The settings were saved by a newer version of the appThe settings cannot be changed now. Restart or update the app, then try again.',
        radios: [
          ['System', true],
          ['English', true],
        ],
        rows: 1,
        sections: [{ current: 'page', text: 'General1' }],
        title: 'General',
      });
      expect(drawn[1]).toEqual(drawn[0]);
    });

    it('a module view pushed by the core is drawn and closed the same way', async () => {
      const [modern, plain] = await sentByEachKit(async () => {
        pushEvents(events.moduleShows);
        const dialog = await screen.findByRole('dialog', { name: 'Demo' });
        fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
        await waitFor(() => {
          expect(sent()).not.toEqual([]);
        });
      });

      expect(modern?.map((call) => call.command)).toEqual(['close_view']);
      expect(plain).toEqual(modern);
    });
  });
});
