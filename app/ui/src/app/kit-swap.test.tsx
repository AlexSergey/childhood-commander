import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { StrictMode } from 'react';
import { beforeEach, describe, expect, it } from 'vitest';

import type { Dictionary, Snapshot } from '../ipc/bindings.generated';
import type { ThemeKit } from '../kit';

import { calls, type CoreAnswers, mockCore, pushEvents, type RecordedCall, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { appInfo, demoDictionary, dictionary, events, snapshot, text } from '../test/fixtures';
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
  hello: () => withKeys,
  moveCursor: () => undefined,
  openEntry: () => undefined,
  runAction: () => undefined,
  toggleSelect: () => undefined,
};

// What a kit sent to the core after the start: the loading commands are the same for every kit and left out.
const LOADING = new Set(['app_info', 'get_dictionary', 'hello', 'subscribe']);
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
  await screen.findByRole('heading', { name: 'Childhood Commander · Version 1.0.0' });

  return unmount;
};

beforeEach(() => {
  // happy-dom has no modal dialog: showModal opens it.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
  };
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
    it('draws every element of the contract', async () => {
      await show(kit, { runAction: () => refuse('action-gone', text('demo.error.failed')) });

      expect(screen.getByRole('heading', { name: 'Childhood Commander · Version 1.0.0' })).toBeInTheDocument();
      expect(screen.getByRole('region', { name: 'Left panel' })).toHaveTextContent('Documents');
      expect(screen.getByRole('region', { name: 'Right panel' })).toBeInTheDocument();
      expect(screen.getAllByRole('tablist', { name: 'Places' })).toHaveLength(2);
      expect(within(screen.getByRole('toolbar', { name: 'Actions' })).getByRole('button')).toHaveTextContent('Peek');
      expect(screen.getByRole('region', { name: 'Right panel' })).toHaveTextContent('Empty');
      expect(screen.getByRole('region', { name: 'Left panel' })).toHaveTextContent('core.files.count');
      const [leftTabs, rightTabs] = screen.getAllByRole('tablist', { name: 'Places' });
      expect(within(leftTabs as HTMLElement).getAllByRole('tab', { name: /Macintosh HD|Backup/ })).toHaveLength(2);
      expect(within(rightTabs as HTMLElement).getByRole('tab', { name: 'Backup' })).toHaveAttribute(
        'aria-selected',
        'true',
      );
      expect(leftTabs).toHaveTextContent('400 kB free of 1 MB');

      fireEvent.keyDown(document.body, { key: 'F2' });

      expect(await screen.findByRole('status')).toHaveTextContent('The demo failed');
    });

    it('a click on an entry points the cursor at it', async () => {
      await show(kit);

      fireEvent.click(screen.getByRole('option', { name: /notes\.txt/ }));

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
  describe('positive cases', () => {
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
        fireEvent.click(screen.getByRole('option', { name: /notes\.txt/ }));
      });

      expect(modern).not.toEqual([]);
      expect(plain).toEqual(modern);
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
