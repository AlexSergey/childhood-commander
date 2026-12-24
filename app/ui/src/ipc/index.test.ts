import { describe, expect, it } from 'vitest';

import type { Event, PanelId, Snapshot } from './bindings.generated';

import {
  activatePanel,
  actOnZone,
  answerQuestion,
  askQuit,
  breakdown,
  cancelOperation,
  cancelSizing,
  clearHistory,
  closeView,
  CommandRefused,
  COMMANDS,
  comparePanels,
  completeFolder,
  contextMenu,
  countEntries,
  disconnectAgent,
  editFavourites,
  editKeymap,
  editUserCommands,
  favouriteMenu,
  filter,
  filterByMask,
  findCommands,
  getAppInfo,
  getDictionary,
  getKeyEditor,
  getSettings,
  getUserCommands,
  goBack,
  goForward,
  goToFolder,
  hello,
  loadSelection,
  mirrorPanel,
  moveCursor,
  openAncestor,
  openEntry,
  openFavourite,
  openInOther,
  openParent,
  openPlace,
  openZone,
  picker,
  popupMenu,
  quickSearch,
  runAction,
  runUserCommand,
  saveSelection,
  select,
  selectByMask,
  setAgentControl,
  setDebugJournal,
  setMenu,
  showRows,
  sizeFolders,
  sortBy,
  subscribe,
  swapPanels,
  toggleFoldersFirst,
  toggleHidden,
  toggleLinked,
  updateSetting,
  viewer,
  zoneMenu,
} from '.';
import { calls, mockCore, pushEvents, refuse } from './mock';

const LEFT: PanelId = 'left';
const RIGHT: PanelId = 'right';

describe('ipc', () => {
  describe('negative cases', () => {
    it("turns a refusal into CommandRefused with the core's text", async () => {
      const text = { args: {}, key: 'core.error.not-found' };
      mockCore({ openEntry: () => refuse('not-found', text) });

      const failure = await openEntry(LEFT, 1).catch((error: unknown) => error);

      expect(failure).toBeInstanceOf(CommandRefused);
      expect((failure as CommandRefused).refusal).toEqual({ code: 'not-found', fields: [], text });
    });

    it('gives a refusal without fields none', async () => {
      const text = { args: {}, key: 'core.error.not-found' };
      mockCore({
        openEntry: () => {
          throw Object.assign(new Error('not-found'), { code: 'not-found', text });
        },
      });

      const failure = await openEntry(LEFT, 1).catch((error: unknown) => error);

      expect((failure as CommandRefused).refusal).toEqual({ code: 'not-found', fields: [], text });
    });

    it('turns any other failure into an internal refusal', async () => {
      mockCore({
        activatePanel: () => {
          throw new Error('boom');
        },
      });

      const failure = await activatePanel(LEFT).catch((error: unknown) => error);

      expect(failure).toBeInstanceOf(CommandRefused);
      expect((failure as CommandRefused).refusal.code).toBe('internal');
      expect((failure as CommandRefused).refusal.text.key).toBe('core.error.internal');
    });

    it('fails a command the mock has no answer for', async () => {
      mockCore({});

      await expect(getSettings()).rejects.toBeInstanceOf(CommandRefused);
    });
  });

  describe('positive cases', () => {
    it('keeps the fields of a refusal', async () => {
      const text = { args: {}, key: 'core.error.invalid-fields' };
      const fields = [{ field: 'name', text: { args: {}, key: 'core.field.problem.empty' } }];
      mockCore({ openEntry: () => refuse('invalid-fields', text, fields) });

      const failure = await openEntry(LEFT, 1).catch((error: unknown) => error);

      expect((failure as CommandRefused).refusal).toEqual({ code: 'invalid-fields', fields, text });
    });

    it('sends each command under its Rust name with its arguments', async () => {
      mockCore({
        activatePanel: () => null,
        answerQuestion: () => null,
        appInfo: () => ({ build: { kind: 'release' }, name: 'n', version: 'v' }),
        cancelOperation: () => null,
        clearHistory: () => null,
        closeView: () => null,
        completeFolder: () => null,
        disconnectAgent: () => null,
        getDictionary: () => ({}),
        getSettings: () => ({ file: 'ok', settings: [] }),
        goBack: () => null,
        goForward: () => null,
        goToFolder: () => null,
        mirrorPanel: () => null,
        moveCursor: () => null,
        openAncestor: () => null,
        openEntry: () => null,
        openInOther: () => null,
        openParent: () => null,
        openPlace: () => null,
        openZone: () => null,
        picker: () => null,
        runAction: () => null,
        select: () => null,
        setAgentControl: () => null,
        setDebugJournal: () => null,
        showRows: () => null,
        swapPanels: () => null,
        toggleLinked: () => null,
        updateSetting: () => null,
      });

      await getAppInfo();
      await getDictionary('ru');
      await getSettings();
      await updateSetting({ key: 'k', value: true });
      await openZone(LEFT, 2);
      await openEntry(LEFT, 3);
      await openParent(LEFT);
      await openAncestor(LEFT, 1);
      await goBack(LEFT);
      await goForward('right');
      await openPlace(LEFT, 'home');
      await clearHistory();
      await openInOther(LEFT);
      await swapPanels();
      await mirrorPanel('right');
      await toggleLinked();
      await goToFolder('right');
      await completeFolder(5, '~/Do');
      await picker({ kind: 'open', list: 'history', panel: 'right' });
      await moveCursor(LEFT, { kind: 'next' });
      await showRows(LEFT, 10, 20);
      await select(LEFT, { kind: 'all' });
      await activatePanel('right');
      await runAction('demo.peek', LEFT);
      await closeView(5);
      await cancelOperation(6);
      await answerQuestion(1, 'keep-both', true, []);
      await setAgentControl(true);
      await setDebugJournal(false);
      await disconnectAgent();

      expect(calls()).toEqual([
        { args: {}, command: COMMANDS.appInfo },
        { args: { locale: 'ru' }, command: COMMANDS.getDictionary },
        { args: {}, command: COMMANDS.getSettings },
        { args: { update: { key: 'k', value: true } }, command: COMMANDS.updateSetting },
        { args: { panel: LEFT, zone: 2 }, command: COMMANDS.openZone },
        { args: { entry: 3, panel: LEFT }, command: COMMANDS.openEntry },
        { args: { panel: LEFT }, command: COMMANDS.openParent },
        { args: { depth: 1, panel: LEFT }, command: COMMANDS.openAncestor },
        { args: { panel: LEFT }, command: COMMANDS.goBack },
        { args: { panel: 'right' }, command: COMMANDS.goForward },
        { args: { panel: LEFT, place: 'home' }, command: COMMANDS.openPlace },
        { args: {}, command: COMMANDS.clearHistory },
        { args: { panel: LEFT }, command: COMMANDS.openInOther },
        { args: {}, command: COMMANDS.swapPanels },
        { args: { panel: 'right' }, command: COMMANDS.mirrorPanel },
        { args: {}, command: COMMANDS.toggleLinked },
        { args: { panel: 'right' }, command: COMMANDS.goToFolder },
        { args: { question: 5, text: '~/Do' }, command: COMMANDS.completeFolder },
        { args: { request: { kind: 'open', list: 'history', panel: 'right' } }, command: COMMANDS.picker },
        { args: { panel: LEFT, to: { kind: 'next' } }, command: COMMANDS.moveCursor },
        { args: { count: 20, first: 10, panel: LEFT }, command: COMMANDS.showRows },
        { args: { panel: LEFT, request: { kind: 'all' } }, command: COMMANDS.select },
        { args: { panel: 'right' }, command: COMMANDS.activatePanel },
        { args: { action: 'demo.peek', panel: LEFT }, command: COMMANDS.runAction },
        { args: { view: 5 }, command: COMMANDS.closeView },
        { args: { operation: 6 }, command: COMMANDS.cancelOperation },
        { args: { answer: 'keep-both', forAll: true, id: 1, values: [] }, command: COMMANDS.answerQuestion },
        { args: { on: true }, command: COMMANDS.setAgentControl },
        { args: { on: false }, command: COMMANDS.setDebugJournal },
        { args: {}, command: COMMANDS.disconnectAgent },
      ]);
    });

    it('sends get_key_editor', async () => {
      const editor = { dropped: [], notice: null, preset: 'classic', rows: [] };
      mockCore({ getKeyEditor: () => editor });

      await expect(getKeyEditor()).resolves.toEqual(editor);
      expect(calls()).toEqual([{ args: {}, command: COMMANDS.getKeyEditor }]);
    });

    it('sends edit_keymap with the edit', async () => {
      mockCore({ editKeymap: () => null });

      await editKeymap({ chord: { key: 'F8', modifiers: [] }, context: 'panels', kind: 'unbind' });

      expect(calls()).toEqual([
        {
          args: { edit: { chord: { key: 'F8', modifiers: [] }, context: 'panels', kind: 'unbind' } },
          command: COMMANDS.editKeymap,
        },
      ]);
    });

    it('sends get_user_commands', async () => {
      const page = { commands: [], placeholders: [] };
      mockCore({ getUserCommands: () => page });

      await expect(getUserCommands()).resolves.toEqual(page);
      expect(calls()).toEqual([{ args: {}, command: COMMANDS.getUserCommands }]);
    });

    it('sends edit_user_commands with the edit', async () => {
      mockCore({ editUserCommands: () => null });

      await editUserCommands({ id: 2, kind: 'remove-command' });

      expect(calls()).toEqual([
        { args: { edit: { id: 2, kind: 'remove-command' } }, command: COMMANDS.editUserCommands },
      ]);
    });

    it('sends run_user_command with the command and the panel', async () => {
      mockCore({ runUserCommand: () => null });

      await runUserCommand(3, RIGHT);

      expect(calls()).toEqual([{ args: { command: 3, panel: RIGHT }, command: COMMANDS.runUserCommand }]);
    });

    it('sends act_on_zone with the zone and the act', async () => {
      mockCore({ actOnZone: () => null });

      await actOnZone(4, 'eject');

      expect(calls()).toEqual([{ args: { act: 'eject', zone: 4 }, command: COMMANDS.actOnZone }]);
    });

    it('sends find_commands with the query', async () => {
      mockCore({ findCommands: () => [] });

      await expect(findCommands('nf')).resolves.toEqual([]);

      expect(calls()).toEqual([{ args: { query: 'nf' }, command: COMMANDS.findCommands }]);
    });

    it('sends set_menu with the bar', async () => {
      mockCore({ setMenu: () => null });
      const menu = {
        menus: [{ id: 'file' as const, items: [{ kind: 'separator' as const }], title: 'File' }],
      };

      await setMenu(menu);

      expect(calls()).toEqual([{ args: { menu }, command: COMMANDS.setMenu }]);
    });

    it('sends popup_menu with the menu and the point', async () => {
      mockCore({ popupMenu: () => null });
      const menu = {
        id: 'commands' as const,
        items: [{ kind: 'separator' as const }],
        title: '',
      };

      await popupMenu(menu, 12, 34);

      expect(calls()).toEqual([{ args: { menu, x: 12, y: 34 }, command: COMMANDS.popupMenu }]);
    });

    it('showRows sends the command', async () => {
      mockCore({ showRows: () => null });

      await showRows(LEFT, 3, 64);

      expect(calls()).toEqual([{ args: { count: 64, first: 3, panel: LEFT }, command: COMMANDS.showRows }]);
    });

    it('sends select_by_mask with the panel and the mode', async () => {
      mockCore({ selectByMask: () => null });

      await selectByMask(LEFT, 'remove');

      expect(calls()).toEqual([{ args: { mode: 'remove', panel: LEFT }, command: COMMANDS.selectByMask }]);
    });

    it('sends breakdown with the request', async () => {
      mockCore({ breakdown: () => null });

      await breakdown({ kind: 'into', line: 3 });

      expect(calls()).toEqual([{ args: { request: { kind: 'into', line: 3 } }, command: COMMANDS.breakdown }]);
    });

    it('sends a viewer request as it is', async () => {
      mockCore({ viewer: () => null });

      await viewer({ kind: 'open', panel: LEFT });

      expect(calls()).toEqual([{ args: { request: { kind: 'open', panel: LEFT } }, command: COMMANDS.viewer }]);
    });

    it('sends a mode and a reload of the viewer with its number', async () => {
      mockCore({ viewer: () => null });

      await viewer({ kind: 'set-mode', mode: 'info', viewer: 3 });
      await viewer({ kind: 'reload', viewer: 3 });

      expect(calls()).toEqual([
        { args: { request: { kind: 'set-mode', mode: 'info', viewer: 3 } }, command: COMMANDS.viewer },
        { args: { request: { kind: 'reload', viewer: 3 } }, command: COMMANDS.viewer },
      ]);
    });

    it('sends size_folders with the panel and the scope', async () => {
      mockCore({ sizeFolders: () => null });

      await sizeFolders(LEFT, 'all');

      expect(calls()).toEqual([{ args: { panel: LEFT, which: 'all' }, command: COMMANDS.sizeFolders }]);
    });

    it('sends sort_by with the panel and the key', async () => {
      mockCore({ sortBy: () => null });

      await sortBy(LEFT, 'size');

      expect(calls()).toEqual([{ args: { key: 'size', panel: LEFT }, command: COMMANDS.sortBy }]);
    });

    it('sends toggle_folders_first', async () => {
      mockCore({ toggleFoldersFirst: () => null });

      await toggleFoldersFirst();

      expect(calls()).toEqual([{ args: {}, command: COMMANDS.toggleFoldersFirst }]);
    });

    it('sends toggle_hidden', async () => {
      mockCore({ toggleHidden: () => null });

      await toggleHidden();

      expect(calls()).toEqual([{ args: {}, command: COMMANDS.toggleHidden }]);
    });

    it('sends filter', async () => {
      mockCore({ filter: () => null });

      await filter(LEFT, { kind: 'quick', text: 'rep' });

      expect(calls()).toEqual([
        { args: { panel: LEFT, request: { kind: 'quick', text: 'rep' } }, command: COMMANDS.filter },
      ]);
    });

    it('sends quick_search and gives its answer', async () => {
      mockCore({ quickSearch: () => true });

      const found = await quickSearch(LEFT, 'rep');

      expect(found).toBe(true);
      expect(calls()).toEqual([{ args: { panel: LEFT, text: 'rep' }, command: COMMANDS.quickSearch }]);
    });

    it('sends filter_by_mask', async () => {
      mockCore({ filterByMask: () => null });

      await filterByMask(LEFT);

      expect(calls()).toEqual([{ args: { panel: LEFT }, command: COMMANDS.filterByMask }]);
    });

    it('sends cancel_sizing with the panel', async () => {
      mockCore({ cancelSizing: () => null });

      await cancelSizing(LEFT);

      expect(calls()).toEqual([{ args: { panel: LEFT }, command: COMMANDS.cancelSizing }]);
    });

    it('sends count_entries with the panel', async () => {
      mockCore({ countEntries: () => null });

      await countEntries(LEFT);

      expect(calls()).toEqual([{ args: { panel: LEFT }, command: COMMANDS.countEntries }]);
    });

    it('sends compare_panels', async () => {
      mockCore({ comparePanels: () => null });

      await comparePanels();

      expect(calls()).toEqual([{ args: {}, command: COMMANDS.comparePanels }]);
    });

    it('sends load_selection with the panel and the entry', async () => {
      mockCore({ loadSelection: () => null });

      await loadSelection(LEFT, 7);

      expect(calls()).toEqual([{ args: { entry: 7, panel: LEFT }, command: COMMANDS.loadSelection }]);
    });

    it('sends save_selection with the panel', async () => {
      mockCore({ saveSelection: () => null });

      await saveSelection(LEFT);

      expect(calls()).toEqual([{ args: { panel: LEFT }, command: COMMANDS.saveSelection }]);
    });

    it('sends ask_quit', async () => {
      mockCore({ askQuit: () => null });

      await askQuit();

      expect(calls()).toEqual([{ args: {}, command: COMMANDS.askQuit }]);
    });

    it('sends context_menu with the panel and the entry', async () => {
      mockCore({ contextMenu: () => [] });

      await expect(contextMenu(LEFT, 3)).resolves.toEqual([]);

      expect(calls()).toEqual([{ args: { entry: 3, panel: LEFT }, command: COMMANDS.contextMenu }]);
    });

    it('sends the favourites calls with their arguments', async () => {
      mockCore({ editFavourites: () => null, favouriteMenu: () => [], openFavourite: () => null });

      await openFavourite(LEFT, 2, 'other-panel');
      await editFavourites({ both: false, kind: 'add', panel: RIGHT });
      await expect(favouriteMenu(RIGHT, 3)).resolves.toEqual([]);

      expect(calls()).toEqual([
        { args: { favourite: 2, panel: LEFT, target: 'other-panel' }, command: COMMANDS.openFavourite },
        { args: { edit: { both: false, kind: 'add', panel: RIGHT } }, command: COMMANDS.editFavourites },
        { args: { favourite: 3, panel: RIGHT }, command: COMMANDS.favouriteMenu },
      ]);
    });

    it('sends zone_menu with the zone', async () => {
      mockCore({ zoneMenu: () => [] });

      await expect(zoneMenu(4)).resolves.toEqual([]);

      expect(calls()).toEqual([{ args: { zone: 4 }, command: COMMANDS.zoneMenu }]);
    });

    it('sends context_menu with a null entry for the background', async () => {
      mockCore({ contextMenu: () => [] });

      await contextMenu(RIGHT, null);

      expect(calls()).toEqual([{ args: { entry: null, panel: RIGHT }, command: COMMANDS.contextMenu }]);
    });

    it('subscribe delivers pushed events in order', async () => {
      mockCore({});
      const received: Event[] = [];
      const first: Event = { panel: 'left', type: 'active-panel-changed' };
      const second: Event = { panel: 'right', type: 'active-panel-changed' };

      await subscribe((event) => received.push(event));
      pushEvents(first, second);

      expect(received).toEqual([first, second]);
      expect(calls().map(({ args, command }) => [command, Object.keys(args)])).toEqual([
        [COMMANDS.subscribe, ['channel']],
      ]);
    });

    it('hello passes the languages through', async () => {
      const snapshot = { active: 'left' } as unknown as Snapshot;
      mockCore({ hello: () => snapshot });

      await expect(hello(['ru', 'en'])).resolves.toBe(snapshot);
      expect(calls()).toEqual([{ args: { languages: ['ru', 'en'] }, command: COMMANDS.hello }]);
    });
  });
});
