import { act as actOn, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { StrictMode } from 'react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { Dictionary, QuestionView, Snapshot } from '../ipc/bindings.generated';
import type { ThemeKit } from '../kit';

import { calls, type CoreAnswers, mockCore, pushEvents, type RecordedCall, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import {
  appInfo,
  demoDictionary,
  dictionary,
  events,
  FILE_ENTRIES,
  notMountedZone,
  PHONE_STORAGES,
  readOnlySettingsView,
  settingsView,
  snapshot,
  tableRows,
  tableView,
  text,
  treeRow,
  treeView,
  viewerView,
  volumeZone,
  ZONE_LOCKED,
} from '../test/fixtures';
import { withLayout } from '../test/layout';
import { plainKit } from '../test/plain-kit';
import {
  conflictQuestion,
  copyQuestion,
  copyRefusedQuestion,
  errorQuestion,
  formQuestion,
  notedNameQuestion,
  oneFileQuestion,
  permanentQuestion,
  protectedQuestion,
  questionDictionary,
  trashQuestion,
} from '../test/questions';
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
      keys: [chord('F2')],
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
  zones: [...snapshot.zones, ZONE_LOCKED, ...PHONE_STORAGES],
};

const words: Dictionary = {
  ...dictionary,
  ...demoDictionary,
  ...questionDictionary,
  'core.field.problem.taken': 'That name is taken.',
  'demo.action.peek.description': 'Peek at the entry',
  'demo.action.peek.name': 'Peek',
};

const answers: Partial<CoreAnswers> = {
  activatePanel: () => undefined,
  answerQuestion: () => undefined,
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
  select: () => undefined,
  showRows: () => undefined,
  sortBy: () => undefined,
};

// What a kit sent to the core after the start: the loading commands and the native bar are the same for every kit and
// left out, and so is the window of rows a kit asks for: a virtual list asks for the rows it shows, the plain kit draws
// all it has.
const LOADING = new Set(['app_info', 'get_dictionary', 'get_settings', 'hello', 'set_menu', 'show_rows', 'subscribe']);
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

type DialogRole = 'alertdialog' | 'dialog';

// The core asks `question`; the dialog is there once it is drawn.
const asked = async (question: QuestionView, role: DialogRole = 'dialog'): Promise<HTMLElement> => {
  pushEvents({ question, type: 'question-asked' });

  return screen.findByRole(role);
};

const answersSent = (): readonly RecordedCall[] => sent().filter((call) => call.command === 'answer_question');

let restoreLayout: () => void = () => undefined;

beforeEach(() => {
  // happy-dom lays nothing out: the list gets a height, so a virtual list draws its rows.
  restoreLayout = withLayout({ height: 480, width: 800 });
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

    it('sends nothing for an unbound key that is not a character', async () => {
      await show(kit);

      fireEvent.keyDown(document.body, { key: 'F8' });

      expect(sent()).toEqual([]);
    });

    it('Enter on a permanent delete sends Cancel', async () => {
      await show(kit);
      const dialog = await asked(permanentQuestion(), 'alertdialog');

      fireEvent.keyDown(dialog, { key: 'Enter' });

      await waitFor(() => {
        expect(answersSent()).toHaveLength(1);
      });
      expect(answersSent()[0]?.args).toEqual({ answer: 'cancel', forAll: false, id: 1, values: [] });
    });

    it('a second Enter after an answer sends nothing until its question closes', async () => {
      let settle: () => void = () => undefined;
      const pending = new Promise<undefined>((resolve) => {
        settle = (): void => {
          resolve(undefined);
        };
      });
      await show(kit, { answerQuestion: () => pending });
      const dialog = await asked(trashQuestion(['a.txt']));

      fireEvent.keyDown(dialog, { key: 'Enter' });
      await waitFor(() => {
        expect(answersSent()).toHaveLength(1);
      });
      fireEvent.keyDown(dialog, { key: 'Enter' });
      fireEvent.keyDown(dialog, { key: 'Enter' });
      await actOn(async () => {
        settle();
        await pending;
      });
      // An accepted answer keeps its dialog busy until the core closes the question.
      expect(dialog).toHaveAttribute('aria-busy', 'true');
      fireEvent.keyDown(dialog, { key: 'Enter' });
      pushEvents({ question: 1, type: 'question-closed' });
      await waitFor(() => {
        expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      });

      expect(answersSent()).toHaveLength(1);
    });

    it('a refused form keeps its values and shows the problem under its field', async () => {
      await show(kit, {
        answerQuestion: () =>
          refuse('invalid-fields', undefined, [{ field: 'name', text: text('core.field.problem.taken') }]),
      });
      const dialog = within(await asked(formQuestion()));

      fireEvent.change(dialog.getByLabelText('Name'), { target: { value: 'Photos' } });
      fireEvent.click(dialog.getByRole('button', { name: 'Show' }));

      expect(await dialog.findByText('That name is taken.')).toBeInTheDocument();
      expect(dialog.getByLabelText(/^Name/u)).toHaveValue('Photos');
    });
  });

  describe('positive cases', () => {
    it('draws a table: the name of a column sorts by it, and the arrows and ⌘C go through its cells', async () => {
      const viewer = tableView({ read: 3, rows: tableRows(0, 4), sort: { column: 1, descending: false } });
      const viewerKeymap: Snapshot['viewerKeymap'] = [
        { chord: { key: 'c', modifiers: ['command'] }, command: { act: 'copy', kind: 'viewer' } },
      ];
      await show(kit, { hello: () => ({ ...withKeys, viewerKeymap }), viewer: () => null });
      pushEvents({ type: 'viewer-changed', viewer });
      const grid = within(await screen.findByRole('grid', { name: 'Table of prices.csv' }));

      expect(grid.getByRole('columnheader', { name: 'Price' })).toHaveAttribute('aria-sort', 'ascending');
      expect(grid.getAllByRole('rowheader').map(({ textContent }) => textContent)).toEqual(['1', '2', '3', '4']);
      fireEvent.click(grid.getByRole('button', { name: 'Name' }));
      fireEvent.keyDown(document.body, { key: 'ArrowDown' });
      fireEvent.keyDown(document.body, { code: 'KeyC', key: 'c', metaKey: true });

      await waitFor(() => {
        expect(sent().map(({ args }) => args)).toEqual([
          { request: { asked: 1, column: 0, kind: 'sort-table', viewer: 1 } },
          // The user went on: the first row is not gone to.
          { request: { asked: 2, at: { kind: 'row', row: 0 }, before: 96, fills: false, kind: 'show', viewer: 1 } },
          { request: { kind: 'copy', read: 3, viewer: 1, what: { column: 0, kind: 'cell', row: 1 } } },
        ]);
      });
      expect(grid.getByRole('gridcell', { selected: true })).toHaveTextContent('name 1');
    });

    it('covers the other panel with the quick view, and its tab asks under its number', async () => {
      await show(kit, { viewer: () => null });
      const quickView = { ...viewerView, modes: ['text' as const, 'info' as const], viewer: 7 };

      pushEvents({ quickView, type: 'quick-view-changed' });
      const region = await screen.findByRole('region', { name: 'Quick view of a.txt' });
      fireEvent.click(within(region).getByRole('tab', { name: 'Text' }));

      // A hidden region has no name to be found by.
      // eslint-disable-next-line testing-library/no-node-access
      const right = document.querySelector('[data-panel="right"]');
      expect(right).toHaveAttribute('inert');
      expect(right).toHaveAttribute('data-covered');
      expect(screen.getByRole('region', { name: 'Left panel' })).not.toHaveAttribute('inert');
      await waitFor(() => {
        expect(sent().map(({ args }) => args)).toEqual([{ request: { kind: 'set-mode', mode: 'text', viewer: 7 } }]);
      });
      pushEvents({ quickView: null, type: 'quick-view-changed' });
      await waitFor(() => {
        expect(screen.getByRole('region', { name: 'Right panel' })).not.toHaveAttribute('inert');
      });
      expect(screen.queryByRole('region', { name: 'Quick view of a.txt' })).not.toBeInTheDocument();
    });

    it('draws a tree: → opens a branch, a press on its sign too, and ⌘C copies its value', async () => {
      const root = treeRow(0, { at: 1, children: 2, kind: 'object', of: 1, open: true, value: '' });
      const list = treeRow(2, { children: 3, kind: 'array', value: '' });
      const viewer = treeView({ read: 3, rows: [root, treeRow(1), list] });
      const viewerKeymap: Snapshot['viewerKeymap'] = [
        { chord: { key: 'c', modifiers: ['command'] }, command: { act: 'copy', kind: 'viewer' } },
      ];
      await show(kit, { hello: () => ({ ...withKeys, viewerKeymap }), viewer: () => null });
      pushEvents({ type: 'viewer-changed', viewer });
      const tree = within(await screen.findByRole('tree', { name: 'Tree of thing.json' }));

      expect(tree.getAllByRole('treeitem').map((each) => each.getAttribute('aria-expanded'))).toEqual([
        'true',
        null,
        'false',
      ]);
      expect(tree.getAllByRole('treeitem')[1]).toHaveTextContent('name 1: "value 1"');
      fireEvent.keyDown(document.body, { key: 'End' });
      fireEvent.keyDown(document.body, { key: 'ArrowRight' });
      fireEvent.mouseDown(tree.getByTitle('Collapse'));
      fireEvent.keyDown(document.body, { code: 'KeyC', key: 'c', metaKey: true });

      await waitFor(() => {
        expect(sent().map(({ args }) => args)).toEqual([
          { request: { asked: 1, kind: 'fold', node: 2, open: true, viewer: 1 } },
          { request: { asked: 2, kind: 'fold', node: 0, open: false, viewer: 1 } },
          { request: { kind: 'copy', read: 3, viewer: 1, what: { kind: 'node', node: 0 } } },
        ]);
      });
    });

    it('Escape sends Cancel with no value', async () => {
      await show(kit);
      const dialog = await asked(formQuestion());

      fireEvent.change(within(dialog).getByLabelText('Name'), { target: { value: 'Photos' } });
      fireEvent.keyDown(dialog, { key: 'Escape' });

      await waitFor(() => {
        expect(answersSent()).toHaveLength(1);
      });
      expect(answersSent()[0]?.args).toEqual({ answer: 'cancel', forAll: false, id: 1, values: [] });
    });

    it('draws the refused reasons and the notes of a transfer', async () => {
      await show(kit);
      const dialog = within(await asked(copyRefusedQuestion(12)));

      expect(dialog.getByText('refused-1.txt')).toBeInTheDocument();
      expect(dialog.getAllByText('The name is too long.')).toHaveLength(10);
      expect(dialog.getByText('and 2 more that cannot be written there')).toBeInTheDocument();
      expect(dialog.getByText('3 items already exist there; you will be asked about each')).toBeInTheDocument();
      expect(dialog.getByText('4 MB needed, 1 MB free')).toBeInTheDocument();
    });

    it('draws the note of a delete', async () => {
      await show(kit);
      const shown = await asked(oneFileQuestion(), 'alertdialog');
      const dialog = within(shown);

      expect(dialog.getByText('a.jpg')).toBeInTheDocument();
      expect(
        dialog.getByText('“a.jpg” and “A.JPG” may be one file on My phone: deleting or moving one may take both.'),
      ).toBeInTheDocument();
      // Read out with the dialog, as the danger is: the focus is on Cancel.
      expect(shown).toHaveAccessibleDescription(/may be one file on My phone.*This cannot be undone\./);
    });

    it('draws the note above the fields', async () => {
      await show(kit);
      const shown = await asked(notedNameQuestion());
      const note = within(shown).getByText(/^My phone keeps the name and the content of files, not their dates/u);

      expect(note.compareDocumentPosition(within(shown).getByRole('textbox'))).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
      expect(shown).toHaveAccessibleDescription(/not their dates or other marks\./);
    });

    it('a question without a note is described by its message and its danger alone', async () => {
      await show(kit);
      const shown = await asked(permanentQuestion(), 'alertdialog');

      expect(shown.getAttribute('aria-describedby')?.split(' ')).toHaveLength(2);
      expect(shown).toHaveAccessibleDescription(/This cannot be undone\./);
    });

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
      expect(screen.getByRole('region', { name: 'Left panel' })).toHaveTextContent('400 kB free of 1 MB');
      const phone = within(leftTabs as HTMLElement).getByRole('tab', { name: 'My phone' });
      expect(phone).toHaveAccessibleDescription(dictionary['core.source.locked']);
      expect(phone).toBeEnabled();
      for (const { name, parts } of PHONE_STORAGES) {
        const storage = within(leftTabs as HTMLElement).getByRole('tab', { name });
        expect(within(storage).getByText(parts?.device ?? '')).toBeInTheDocument();
        expect(within(storage).getByText(parts?.storage ?? '')).toBeInTheDocument();
      }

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

    it('both kits say that a panel is not current', async () => {
      await show(kit, { hello: () => ({ ...withKeys, left: { ...withKeys.left, stale: true } }) });

      const mark = within(screen.getByRole('region', { name: 'Left panel' })).getByText('Not current');
      expect(mark.textContent).toBe('Not current');
      expect(screen.getByRole('region', { name: 'Left panel' })).toHaveTextContent(/Not current 4 files/);
      expect(within(screen.getByRole('region', { name: 'Right panel' })).queryByText('Not current')).toBeNull();
    });

    it('both kits say the kind and read only', async () => {
      const card = volumeZone(9, 'CARD', 'removable', true);
      await show(kit, { hello: () => ({ ...withKeys, zones: [...snapshot.zones, card] }) });
      const tabs = within(screen.getByRole('region', { name: 'Left panel' }));

      expect(tabs.getByRole('tab', { name: 'CARD' })).toHaveAccessibleDescription('Removable disk Read only');
      expect(tabs.getByRole('tab', { name: 'Backup' })).toHaveAccessibleDescription('External disk');
    });

    it('both kits send the same for the eject button', async () => {
      const card = volumeZone(9, 'CARD', 'removable');
      await show(kit, { actOnZone: () => undefined, hello: () => ({ ...withKeys, zones: [...snapshot.zones, card] }) });

      fireEvent.click(within(screen.getByRole('region', { name: 'Left panel' })).getByTitle('Eject CARD'));

      await waitFor(() => {
        expect(sent()).toContainEqual({ args: { act: 'eject', zone: 9 }, command: 'act_on_zone' });
      });
      expect(sent().some((call) => call.command === 'open_zone')).toBe(false);
    });

    it("both kits pop up the tab's menu for a right-click and for the key", async () => {
      const card = volumeZone(9, 'CARD', 'removable');
      const eject = { act: 'eject', enabled: true, kind: 'zone-act', title: text('core.zone-act.eject'), zone: 9 };
      await show(kit, {
        hello: () => ({
          ...withKeys,
          keymap: [
            ...withKeys.keymap,
            { chord: { key: 'F10', modifiers: ['shift'] }, command: { kind: 'context-menu' } },
          ],
          zones: [...snapshot.zones, card],
        }),
        popupMenu: () => undefined,
        zoneMenu: () => [eject],
      });
      const tab = within(screen.getByRole('region', { name: 'Left panel' })).getByRole('tab', { name: 'CARD' });

      fireEvent.contextMenu(tab, { clientX: 30, clientY: 40 });

      await waitFor(() => {
        expect(sent().filter((call) => call.command === 'popup_menu')).toHaveLength(1);
      });
      fireEvent.keyDown(tab, { key: 'F10', shiftKey: true });
      await waitFor(() => {
        expect(sent().filter((call) => call.command === 'popup_menu')).toHaveLength(2);
      });
      expect(sent().filter((call) => call.command === 'zone_menu')).toEqual([
        { args: { zone: 9 }, command: 'zone_menu' },
        { args: { zone: 9 }, command: 'zone_menu' },
      ]);
      expect(sent().some((call) => call.command === 'context_menu' || call.command === 'open_zone')).toBe(false);
    });

    it('both kits open the menu of a tab that is not mounted alike', async () => {
      const card = notMountedZone(9, 'CARD', 'removable');
      const mount = { act: 'mount', enabled: true, kind: 'zone-act', title: text('core.zone-act.mount'), zone: 9 };
      await show(kit, {
        hello: () => ({ ...withKeys, zones: [...snapshot.zones, card] }),
        popupMenu: () => undefined,
        zoneMenu: () => [mount],
      });
      const tab = within(screen.getByRole('region', { name: 'Left panel' })).getByRole('tab', { name: 'CARD' });

      fireEvent.contextMenu(tab, { clientX: 30, clientY: 40 });

      await waitFor(() => {
        expect(sent().filter((call) => call.command === 'popup_menu')).toHaveLength(1);
      });
      expect(sent().filter((call) => call.command === 'zone_menu')).toEqual([
        { args: { zone: 9 }, command: 'zone_menu' },
      ]);
      expect(tab).toHaveAccessibleDescription(`Removable disk ${dictionary['core.source.not-mounted']}`);
      expect(tab).not.toHaveTextContent('!');
      expect(within(screen.getByRole('region', { name: 'Left panel' })).queryByTitle('Eject CARD')).toBeNull();
    });

    it('both kits eject the active zone for the key', async () => {
      await show(kit, {
        actOnZone: () => undefined,
        hello: () => ({
          ...withKeys,
          keymap: [
            ...withKeys.keymap,
            { chord: { key: 'e', modifiers: ['command'] }, command: { kind: 'eject-zone' } },
          ],
        }),
      });

      fireEvent.keyDown(window, { key: 'e', metaKey: true });

      await waitFor(() => {
        expect(sent()).toContainEqual({ args: { act: 'eject', zone: 1 }, command: 'act_on_zone' });
      });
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

    it('a running operation is drawn with its title and detail', async () => {
      await show(kit);

      pushEvents(events.operationStarted, events.operationProgress);

      expect(await screen.findByRole('progressbar', { name: 'Copying 4 items' })).toHaveAttribute('max', '100');
      expect(screen.getByText('a.txt')).toBeInTheDocument();
      expect(screen.getByText('10 bytes of 100 bytes')).toBeInTheDocument();

      pushEvents(events.operationFinished);

      await waitFor(() => {
        expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
      });
    });

    it('an outcome is drawn after the operation ends and closes', async () => {
      await show(kit);

      pushEvents(events.operationStarted, events.operationProgress, {
        display: 'strip',
        operation: 3,
        outcome: {
          kind: 'done',
          report: {
            bytesDone: 100,
            dryRun: true,
            itemsDone: 4,
            lines: [
              {
                kind: 'skipped',
                text: { args: { name: { kind: 'text', value: 'a.txt' } }, key: 'core.report.skipped.answered' },
              },
            ],
          },
        },
        summary: events.operationFinished.summary,
        type: 'operation-finished',
      });

      const outcome = await screen.findByRole('status');
      expect(outcome).toHaveTextContent('Copied 4 items.');
      expect(outcome).toHaveTextContent('A dry run: everything was checked and nothing was changed.');
      expect(within(outcome).getByText('Details')).toBeInTheDocument();
      expect(within(outcome).getByText('“a.txt” was skipped.')).toBeInTheDocument();
      expect(within(outcome).getByText('Skipped')).toBeInTheDocument();

      fireEvent.click(within(outcome).getByRole('button', { name: 'Close' }));

      await waitFor(() => {
        expect(screen.queryByRole('status')).not.toBeInTheDocument();
      });
    });

    it('a refusal is told in a dialog with its reason, and OK closes it with no key sent', async () => {
      await show(kit);

      pushEvents(events.operationRefused);

      const dialog = await screen.findByRole('alertdialog', { name: 'Nothing was copied.' });
      expect(within(dialog).getByText('Refused')).toBeInTheDocument();
      expect(
        within(dialog).getByText('The items are already in that folder; use Copy as to copy under a new name.'),
      ).toBeInTheDocument();
      expect(screen.queryByRole('status')).not.toBeInTheDocument();

      fireEvent.keyDown(within(dialog).getByRole('button', { name: 'OK' }), { key: 'ArrowDown' });
      fireEvent.click(within(dialog).getByRole('button', { name: 'OK' }));

      await waitFor(() => {
        expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
      });
      expect(sent()).toEqual([]);
    });

    it('draws a list and a progress body of a module view', async () => {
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

      expect(
        await within(await screen.findByRole('dialog', { name: 'demo.title.list' })).findAllByText('demo.item.a'),
      ).toHaveLength(2);
      expect(
        within(await screen.findByRole('dialog', { name: 'demo.title.progress' })).getByRole('progressbar', {
          name: 'demo.label',
        }),
      ).toHaveAttribute('max', '2');
    });

    it('a click on the Size header sends sort_by', async () => {
      await show(kit);
      const right = screen.getByRole('region', { name: 'Right panel' });

      fireEvent.click(within(right).getByRole('button', { name: 'Size' }));

      await waitFor(() => {
        expect(sent()).toEqual([
          { args: { key: 'size', panel: 'right' }, command: 'sort_by' },
          { args: { panel: 'right' }, command: 'activate_panel' },
        ]);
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

    it('the last part of the path of a stale panel lists it again in both kits', async () => {
      const stale = { hello: (): Snapshot => ({ ...withKeys, left: { ...withKeys.left, stale: true } }) };
      const [modern, plain] = await sentByEachKit(async () => {
        fireEvent.click(within(screen.getByRole('region', { name: 'Left panel' })).getByRole('button', { name: 'me' }));
        await waitFor(() => {
          expect(sent()).toHaveLength(2);
        });
      }, stale);

      expect(modern?.[0]).toMatchObject({ args: { depth: 2, panel: 'left' }, command: 'open_ancestor' });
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
        'select',
        'run_action',
      ]);
      expect(plain).toEqual(modern);
    });

    it('the palette draws the same roles and labels, and Enter runs the same command', async () => {
      const lines = [
        {
          chord: { key: 'F2', modifiers: [] },
          command: { action: 'demo.peek', kind: 'run-action' },
          enabled: true,
          marks: [[0, 2]],
          place: [text('core.menu.file')],
          title: text('demo.action.peek.name'),
        },
        {
          chord: null,
          command: { kind: 'open-settings' },
          enabled: false,
          marks: [],
          place: [],
          title: text('demo.action.peek.name'),
        },
      ];
      const withPalette: Snapshot = {
        ...withKeys,
        keymap: [
          ...withKeys.keymap,
          { chord: { key: 'p', modifiers: ['shift', 'command'] }, command: { kind: 'open-palette' } },
        ],
      };
      const seen: (readonly string[])[] = [];
      const [modern, plain] = await sentByEachKit(
        async () => {
          fireEvent.keyDown(document.body, { key: 'P', metaKey: true, shiftKey: true });
          const dialog = await screen.findByRole('dialog', { name: 'Find a command' });

          await within(dialog).findAllByRole('option');
          seen.push([
            within(dialog).getByRole('combobox').tagName,
            ...within(dialog)
              .getAllByRole('option')
              .map((option) => `${option.getAttribute('aria-disabled')}:${option.textContent.replaceAll(/\s+/g, '')}`),
          ]);
          fireEvent.keyDown(within(dialog).getByRole('combobox'), { key: 'Enter' });
          await waitFor(() => {
            expect(sent().map((call) => call.command)).toContain('run_action');
          });
        },
        { findCommands: () => lines, hello: () => withPalette },
      );

      expect(seen[0]).toHaveLength(3);
      expect(seen[1]).toEqual(seen[0]);
      expect(modern?.filter((call) => call.command === 'run_action')).toEqual([
        { args: { action: 'demo.peek', panel: 'left' }, command: 'run_action' },
      ]);
      expect(plain?.filter((call) => call.command === 'run_action')).toEqual(
        modern?.filter((call) => call.command === 'run_action'),
      );
    });

    it('the button bar is the same toolbar, and a click runs the same command', async () => {
      const withBar: Snapshot = {
        ...withKeys,
        buttons: {
          buttons: [
            {
              enabled: true,
              id: 1,
              label: 'New folder',
              runs: { action: 'file-operations.make-folder', kind: 'run-action' },
              symbol: 'folder',
              title: text('core.command.make-folder.name'),
            },
            { enabled: false, id: 2, label: 'Menu', runs: { kind: 'user-menu' }, symbol: null, title: text('x') },
          ],
          setting: 'commands.button-bar',
          shown: true,
        },
      };
      const names: (readonly string[])[] = [];
      const [modern, plain] = await sentByEachKit(
        async () => {
          const bar = screen.getByRole('toolbar', { name: 'Buttons' });

          names.push(
            within(bar)
              .getAllByRole('button')
              .map((button) => button.textContent),
          );
          fireEvent.click(within(bar).getByRole('button', { name: 'Menu' }));
          fireEvent.click(within(bar).getByRole('button', { name: 'New folder' }));
          await waitFor(() => {
            expect(sent()).toHaveLength(1);
          });
        },
        { hello: () => withBar },
      );

      expect(names[0]).toEqual(['New folder', 'Menu', 'Arrange the buttons']);
      expect(names[1]).toEqual(names[0]);
      expect(modern?.map((call) => [call.command, call.args])).toEqual([
        ['run_action', { action: 'file-operations.make-folder', panel: 'left' }],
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

    it('each kind of question is answered with the same command', async () => {
      const cases: readonly (readonly [
        string,
        QuestionView,
        DialogRole,
        (dialog: HTMLElement) => void,
        Record<string, unknown>,
      ])[] = [
        [
          'trash, by its letter',
          trashQuestion(['a.txt']),
          'dialog',
          (dialog): void => {
            fireEvent.keyDown(dialog, { key: 't' });
          },
          { answer: 'confirm', forAll: false, id: 1, values: [] },
        ],
        [
          'permanent delete',
          permanentQuestion(),
          'alertdialog',
          (dialog): void => {
            fireEvent.click(within(dialog).getByRole('button', { name: 'Delete' }));
          },
          { answer: 'confirm', forAll: false, id: 1, values: [] },
        ],
        [
          'copy',
          copyQuestion(),
          'dialog',
          (dialog): void => {
            fireEvent.click(within(dialog).getByRole('button', { name: 'Copy' }));
          },
          {
            answer: 'confirm',
            forAll: false,
            id: 1,
            values: [
              { field: 'destination', value: { kind: 'text', value: '/Users/me/Documents' } },
              { field: 'verify', value: { kind: 'check', value: false } },
            ],
          },
        ],
        [
          'conflict with for all on',
          conflictQuestion(),
          'dialog',
          (dialog): void => {
            fireEvent.click(within(dialog).getByRole('checkbox', { name: 'Do the same for the remaining items' }));
            fireEvent.click(within(dialog).getByRole('button', { name: /Keep both/u }));
          },
          { answer: 'keep-both', forAll: true, id: 1, values: [] },
        ],
        [
          'error with Skip all',
          errorQuestion(true),
          'dialog',
          (dialog): void => {
            fireEvent.click(within(dialog).getByRole('button', { name: /Skip all/u }));
          },
          { answer: 'skip-all', forAll: false, id: 1, values: [] },
        ],
        [
          'protected item',
          protectedQuestion('read-only'),
          'dialog',
          (dialog): void => {
            fireEvent.click(within(dialog).getByRole('button', { name: /^No/u }));
          },
          { answer: 'skip', forAll: false, id: 1, values: [] },
        ],
        [
          'form with four values',
          formQuestion(),
          'dialog',
          (dialog): void => {
            const form = within(dialog);

            fireEvent.change(form.getByLabelText('Name'), { target: { value: 'Photos' } });
            fireEvent.click(form.getByRole('radio', { name: 'File' }));
            fireEvent.change(form.getByLabelText('Password'), { target: { value: 'pw' } });
            fireEvent.click(form.getByLabelText('Open it after'));
            fireEvent.click(form.getByRole('button', { name: 'Show' }));
          },
          {
            answer: 'confirm',
            forAll: false,
            id: 1,
            values: [
              { field: 'name', value: { kind: 'text', value: 'Photos' } },
              { field: 'kind', value: { kind: 'choice', value: 'file' } },
              { field: 'password', value: { kind: 'secret', value: 'pw' } },
              { field: 'open', value: { kind: 'check', value: true } },
            ],
          },
        ],
      ];

      for (const [label, question, role, act, expected] of cases) {
        const [modern, plain] = await sentByEachKit(async () => {
          act(await asked(question, role));
          await waitFor(() => {
            expect(answersSent()).toHaveLength(1);
          });
        });

        expect([label, modern?.at(-1)?.args]).toEqual([label, expected]);
        expect(plain).toEqual(modern);
      }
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
