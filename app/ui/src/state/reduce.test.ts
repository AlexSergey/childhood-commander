import { describe, expect, it } from 'vitest';

import type { AgentLine, PickerView } from '../ipc/bindings.generated';

import { events, FILE_ENTRIES, progress, runningOperation, settingsView, snapshot, text } from '../test/fixtures';
import { AGENT_LINES, type CoreState, initialState } from './core-state';
import { reduce } from './reduce';

const loaded: CoreState = { ...initialState, snapshot };
const formQuestion = events.questionAsked.question;

describe('reduce', () => {
  describe('negative cases', () => {
    it('ignores a panel event before the snapshot', () => {
      expect(reduce(initialState, events.panelChanged)).toBe(initialState);
      expect(reduce(initialState, events.activePanelChanged)).toBe(initialState);
      expect(reduce(initialState, events.zonesChanged)).toBe(initialState);
      expect(reduce(initialState, events.themeChanged)).toBe(initialState);
    });

    it('keymap-changed before the snapshot changes nothing', () => {
      expect(reduce(initialState, events.keymapChanged)).toBe(initialState);
    });

    it('menu-changed before the snapshot changes nothing', () => {
      expect(reduce(initialState, events.menuChanged)).toBe(initialState);
    });

    it('a breakdown-changed before the snapshot is ignored', () => {
      expect(reduce(initialState, events.breakdownChanged)).toBe(initialState);
    });

    it('a viewer-changed before the snapshot is ignored', () => {
      expect(reduce(initialState, events.viewerChanged)).toBe(initialState);
    });

    it('a quick-view-changed with null takes the quick view out of the snapshot', () => {
      const on = reduce(loaded, events.quickViewChanged);

      const off = reduce(on, { quickView: null, type: 'quick-view-changed' });

      expect(off.snapshot?.quickView).toBeNull();
    });

    it('a closed viewer leaves the snapshot', () => {
      const opened = reduce(loaded, events.viewerChanged);

      const closed = reduce(opened, { type: 'viewer-changed', viewer: null });

      expect(closed.snapshot?.viewer).toBeNull();
      expect(closed.snapshot?.left).toBe(snapshot.left);
    });

    it("ignores an agent's command with no agent shown", () => {
      expect(reduce(loaded, events.agentCommand)).toEqual(loaded);
      expect(reduce(initialState, events.agentConnected)).toBe(initialState);
    });

    it('keeps the agent when another session disconnects', () => {
      const connected = reduce(loaded, events.agentConnected);

      const next = reduce(connected, { session: 2, type: 'agent-disconnected' });

      expect(next.snapshot?.agent).toEqual(events.agentConnected.agent);
    });

    it('buttons-changed before the snapshot is ignored', () => {
      expect(reduce(initialState, events.buttonsChanged)).toBe(initialState);
    });

    it('menu-activated changes nothing', () => {
      expect(reduce(loaded, events.menuActivated)).toBe(loaded);
    });

    it('quit-confirmed changes nothing', () => {
      expect(reduce(loaded, events.quitConfirmed)).toBe(loaded);
    });

    it('ignores a question event before the snapshot', () => {
      expect(reduce(initialState, events.questionAsked)).toBe(initialState);
      expect(reduce(initialState, events.questionClosed)).toBe(initialState);
    });

    it('the completions of another question stay when a question is closed', () => {
      const completed = reduce(reduce(loaded, events.questionAsked), events.folderCompletions);

      expect(reduce(completed, { question: 6, type: 'question-closed' }).completions).toBe(completed.completions);
    });

    it('a closed question that is not shown changes nothing', () => {
      const asked = reduce(loaded, events.questionAsked);

      expect(reduce(loaded, events.questionClosed)).toBe(loaded);
      expect(reduce(asked, { question: 6, type: 'question-closed' })).toBe(asked);
    });

    it('ignores a progress with no started operation', () => {
      expect(reduce(loaded, events.operationProgress)).toBe(loaded);

      const started = reduce(loaded, events.operationStarted);

      expect(reduce(started, { ...events.operationProgress, operation: 4 })).toBe(started);
    });

    it('keeps lastOutcome when a refused request finishes without a start', () => {
      const finished = reduce(
        reduce(reduce(loaded, events.operationStarted), events.operationProgress),
        events.operationFinished,
      );
      const refused = {
        display: 'dialog',
        operation: 4,
        outcome: { kind: 'refused', reason: text('core.error.busy') },
        summary: text('core.outcome.copy.refused'),
        type: 'operation-finished',
      } as const;

      const next = reduce(finished, refused);

      expect(next.lastOutcome).toEqual({
        display: 'dialog',
        id: 4,
        outcome: refused.outcome,
        summary: refused.summary,
      });
      expect(next.operation).toBeNull();
    });

    it('keeps the running operation when another request is refused', () => {
      const running = reduce(loaded, events.operationStarted);

      const next = reduce(running, {
        display: 'dialog',
        operation: 4,
        outcome: { kind: 'refused', reason: text('core.error.busy') },
        summary: text('core.outcome.copy.refused'),
        type: 'operation-finished',
      });

      expect(next.operation).toBe(running.operation);
    });

    it('a setting-changed before the settings are loaded changes nothing', () => {
      expect(reduce(loaded, { key: 'core.ui.divider', type: 'setting-changed', value: 650 })).toBe(loaded);
    });

    it('a setting-changed of an unknown key changes nothing', () => {
      const withSettings = reduce(loaded, { settings: settingsView, type: 'settings-loaded' });

      expect(reduce(withSettings, { key: 'demo.missing', type: 'setting-changed', value: 1 })).toBe(withSettings);
    });

    it('ignores a view-closed of an unknown view', () => {
      expect(reduce(loaded, events.viewClosed)).toBe(loaded);
    });

    it('linked-changed without a reason keeps the notice', () => {
      const noticed = reduce(loaded, events.openFailed);

      const next = reduce(noticed, { linked: true, reason: null, type: 'linked-changed' });

      expect(next.snapshot?.linked).toBe(true);
      expect(next.notice).toBe(events.openFailed.reason);
    });

    it('favourites-changed without a notice keeps the notice', () => {
      const noticed = reduce(loaded, events.openFailed);
      const favourites = { readOnly: false, tabs: [{ available: true, id: 1, kind: 'folder' as const, name: 'Docs' }] };

      const next = reduce(noticed, { favourites, removed: null, type: 'favourites-changed' });

      expect(next.snapshot?.favourites).toBe(favourites);
      expect(next.notice).toBe(events.openFailed.reason);
    });

    it('an open-failed leaves the snapshot unchanged', () => {
      expect(reduce(loaded, events.openFailed).snapshot).toBe(snapshot);
    });

    it('keeps the snapshot when a command is refused and records the refusal and its notice', () => {
      const refusal = { code: 'unknown-entry', fields: [], text: text('core.error.unknown-entry') };

      const next = reduce(loaded, { refusal, type: 'command-refused' });

      expect(next.snapshot).toBe(snapshot);
      expect(next.refusal).toBe(refusal);
      expect(next.notice).toBe(refusal.text);
    });

    it('leaves the notice alone when a field is refused, and records the refusal for its dialog', () => {
      const refusal = { code: 'invalid-fields', fields: [], text: text('core.error.invalid-fields') };

      const next = reduce(loaded, { refusal, type: 'command-refused' });

      expect(next.refusal).toBe(refusal);
      expect(next.notice).toBe(loaded.notice);
    });

    it('keeps a notice set after the command was sent and clears the refusal', () => {
      const refused = reduce(loaded, {
        refusal: { code: 'x', fields: [], text: text('core.error.x') },
        type: 'command-refused',
      });
      const before = refused.notice;
      const failed = reduce(refused, events.actionFailed);

      const next = reduce(failed, { before, type: 'command-done' });

      expect(next.notice).toBe(events.actionFailed.reason);
      expect(next.refusal).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('keeps the agent of the snapshot and of its events', () => {
      const shown = { ...events.agentConnected.agent, lines: [events.agentCommand.line] };
      const reloaded = reduce(loaded, { snapshot: { ...snapshot, agent: shown }, type: 'snapshot-loaded' });
      expect(reloaded.snapshot?.agent).toEqual(shown);

      const connected = reduce(loaded, events.agentConnected);
      expect(connected.snapshot?.agent).toEqual(events.agentConnected.agent);
      const noted = reduce(connected, events.agentCommand);
      expect(noted.snapshot?.agent?.lines).toEqual([events.agentCommand.line]);
      expect(reduce(noted, events.agentDisconnected).snapshot?.agent).toBeNull();
    });

    it('drops the oldest line past 500 and counts it', () => {
      expect(AGENT_LINES).toBe(500);
      const lineNumbered = (number: number): AgentLine => ({ ...events.agentCommand.line, number });
      const full = {
        ...events.agentConnected.agent,
        lines: Array.from({ length: 500 }, (_, at) => lineNumbered(at + 1)),
      };
      const state = reduce(loaded, { agent: full, type: 'agent-connected' });

      const next = reduce(state, { line: lineNumbered(501), type: 'agent-command' });

      const agent = next.snapshot?.agent;
      expect(agent?.lines).toHaveLength(500);
      expect(agent?.lines[0]?.number).toBe(2);
      expect(agent?.lines.at(-1)?.number).toBe(501);
      expect(agent?.dropped).toBe(1);
    });

    it('stores the asked question', () => {
      expect(reduce(loaded, events.questionAsked).question).toBe(formQuestion);
    });

    it('keeps the completions of a folder', () => {
      const next = reduce(loaded, events.folderCompletions);

      expect(next.completions).toEqual({
        common: '~/Do',
        items: ['~/Documents/', '~/Downloads/'],
        question: 5,
        text: '~/Do',
      });
    });

    it('drops the completions when their question is closed', () => {
      const completed = reduce(reduce(loaded, events.questionAsked), events.folderCompletions);

      expect(reduce(completed, events.questionClosed).completions).toBeNull();
    });

    it('clears the question when it is closed', () => {
      const asked = reduce(loaded, events.questionAsked);

      expect(reduce(asked, events.questionClosed).question).toBeNull();
    });

    it('takes the question of the snapshot', () => {
      const next = reduce(initialState, { snapshot: { ...snapshot, question: formQuestion }, type: 'snapshot-loaded' });

      expect(next.question).toBe(formQuestion);
      expect(reduce(next, { snapshot, type: 'snapshot-loaded' }).question).toBeNull();
    });

    it('settings-loaded keeps the settings', () => {
      expect(reduce(loaded, { settings: settingsView, type: 'settings-loaded' }).settings).toBe(settingsView);
    });

    it('a setting-changed sets the value and clears its problem', () => {
      const withSettings = reduce(loaded, { settings: settingsView, type: 'settings-loaded' });

      const next = reduce(withSettings, { key: 'demo.flag', type: 'setting-changed', value: false });
      const flag = next.settings?.settings.find((setting) => setting.key === 'demo.flag');

      expect(flag?.value).toBe(false);
      expect(flag?.problem).toBeNull();
      expect(next.settings?.settings.find((setting) => setting.key === 'core.ui.divider')?.value).toBe(500);
    });

    it('replaces a panel on panel-changed', () => {
      const next = reduce(loaded, events.panelChanged);

      expect(next.snapshot?.left.cursor?.entry).toBe(FILE_ENTRIES[0]?.id);
      expect(next.snapshot?.right).toBe(snapshot.right);
    });

    it('moves the active panel', () => {
      expect(reduce(loaded, events.activePanelChanged).snapshot?.active).toBe('right');
    });

    it('replaces the zones', () => {
      expect(reduce(loaded, events.zonesChanged).snapshot?.zones).toHaveLength(1);
    });

    it('adds a view on module-shows and removes it on view-closed', () => {
      const shown = reduce(loaded, events.moduleShows);

      expect(shown.views).toEqual([{ content: events.moduleShows.content, id: 7, module: 'demo' }]);
      expect(reduce(shown, events.viewClosed).views).toEqual([]);
    });

    it('replaces a view shown again and keeps the others', () => {
      const other = { ...events.moduleShows, view: 8 };
      const shown = reduce(reduce(loaded, events.moduleShows), other);
      const content = { ...events.moduleShows.content, title: text('demo.view.other') };

      const next = reduce(shown, { ...events.moduleShows, content });

      expect(next.views.map((view) => view.id)).toEqual([7, 8]);
      expect(next.views[0]?.content).toBe(content);
      expect(next.views[1]?.content).toBe(other.content);
    });

    it('stores a started operation', () => {
      expect(reduce(loaded, events.operationStarted).operation).toEqual({
        id: 3,
        kind: 'copy',
        progress: null,
        title: events.operationStarted.title,
      });
    });

    it('keeps the title across progress', () => {
      const running = reduce(reduce(loaded, events.operationStarted), events.operationProgress);

      expect(running.operation).toEqual(runningOperation);
      expect(running.operation?.progress).toBe(progress);
    });

    it('stores the summary with the outcome', () => {
      const running = reduce(reduce(loaded, events.operationStarted), events.operationProgress);

      const finished = reduce(running, events.operationFinished);

      expect(finished.operation).toBeNull();
      expect(finished.lastOutcome).toEqual({
        display: 'strip',
        id: 3,
        outcome: events.operationFinished.outcome,
        summary: events.operationFinished.summary,
      });
    });

    it('clears the last outcome when the next operation starts', () => {
      const finished = reduce(reduce(loaded, events.operationStarted), events.operationFinished);

      const next = reduce(finished, { ...events.operationStarted, operation: 4 });

      expect(next.lastOutcome).toBeNull();
      expect(next.operation?.id).toBe(4);
    });

    it('takes the running operation from the snapshot', () => {
      const next = reduce(initialState, {
        snapshot: { ...snapshot, operation: runningOperation },
        type: 'snapshot-loaded',
      });

      expect(next.operation).toEqual(runningOperation);
    });

    it('keymap-changed replaces the keymap and the actions', () => {
      const next = reduce(loaded, events.keymapChanged).snapshot;

      expect(next?.keymap).toEqual(events.keymapChanged.keymap);
      expect(next?.actions).toEqual(events.keymapChanged.actions);
      expect(next?.left).toBe(snapshot.left);
    });

    it('both keymaps are kept', () => {
      const next = reduce(loaded, events.keymapChanged).snapshot;

      expect(next?.keymap).toEqual(events.keymapChanged.keymap);
      expect(next?.viewerKeymap).toEqual(events.keymapChanged.viewerKeymap);
      expect(next?.viewerKeymap).not.toEqual(snapshot.viewerKeymap);
    });

    it('keymap-changed replaces the menu too', () => {
      const next = reduce(loaded, events.keymapChanged).snapshot;

      expect(next?.menu).toEqual(events.keymapChanged.menu);
      expect(next?.menu).not.toEqual(snapshot.menu);
    });

    it("a breakdown-changed sets the snapshot's breakdown, and null closes it", () => {
      const opened = reduce(loaded, events.breakdownChanged);
      expect(opened.snapshot?.breakdown).toEqual(events.breakdownChanged.breakdown);
      expect(opened.snapshot?.left).toBe(snapshot.left);

      const closed = reduce(opened, { breakdown: null, type: 'breakdown-changed' });
      expect(closed.snapshot?.breakdown).toBeNull();
    });

    it('a quick view that is on is kept in the snapshot beside the viewer', () => {
      const on = reduce(reduce(loaded, events.viewerChanged), events.quickViewChanged);

      expect(on.snapshot?.quickView).toEqual(events.quickViewChanged.quickView);
      expect(on.snapshot?.viewer).toEqual(events.viewerChanged.viewer);
    });

    it('an open viewer is kept in the snapshot', () => {
      const opened = reduce(loaded, events.viewerChanged);

      expect(opened.snapshot?.viewer).toEqual(events.viewerChanged.viewer);
      expect(opened.snapshot?.left).toBe(snapshot.left);
    });

    it("a picker-changed sets the snapshot's picker, and null closes it", () => {
      const picker: PickerView = {
        editable: false,
        group: null,
        groupFavourite: null,
        items: [],
        kind: 'places',
        panel: 'left',
        title: text('core.picker.places'),
        typed: '',
      };

      const opened = reduce(loaded, { picker, type: 'picker-changed' });
      expect(opened.snapshot?.picker).toEqual(picker);
      expect(opened.snapshot?.left).toBe(snapshot.left);

      const closed = reduce(opened, { picker: null, type: 'picker-changed' });
      expect(closed.snapshot?.picker).toBeNull();
    });

    it('buttons-changed replaces the bar', () => {
      const next = reduce(loaded, events.buttonsChanged).snapshot;

      expect(next?.buttons).toEqual(events.buttonsChanged.buttons);
      expect(next?.menu).toBe(snapshot.menu);
      expect(next?.left).toBe(snapshot.left);
    });

    it('menu-changed replaces the menu', () => {
      const next = reduce(loaded, events.menuChanged).snapshot;

      expect(next?.menu).toEqual(events.menuChanged.menu);
      expect(next?.keymap).toBe(snapshot.keymap);
      expect(next?.left).toBe(snapshot.left);
    });

    it('function-keys-changed replaces the preference', () => {
      const next = reduce(loaded, events.functionKeysChanged).snapshot;

      expect(next?.functionKeys).toBe('media');
      expect(next?.left).toBe(snapshot.left);
    });

    it('updates the theme and the locale', () => {
      expect(reduce(loaded, events.themeChanged).snapshot?.theme).toBe('dark');
      expect(reduce(loaded, events.localeChanged).snapshot?.locale).toBe('ru');
    });

    it('action-failed sets the notice to its reason', () => {
      expect(reduce(loaded, events.actionFailed).notice).toBe(events.actionFailed.reason);
    });

    it('program-failed sets the notice to its reason', () => {
      expect(reduce(loaded, events.programFailed).notice).toBe(events.programFailed.reason);
    });

    it('open-failed sets the notice to its reason', () => {
      expect(reduce(loaded, events.openFailed).notice).toBe(events.openFailed.reason);
    });

    it('linked-changed sets the link and says its reason', () => {
      const linked = reduce(loaded, { linked: true, reason: null, type: 'linked-changed' });
      const reason = text('core.linked.off', { name: { kind: 'text', value: 'c' } });

      const next = reduce(linked, { linked: false, reason, type: 'linked-changed' });

      expect(next.snapshot?.linked).toBe(false);
      expect(next.snapshot?.left).toBe(snapshot.left);
      expect(next.notice).toBe(reason);
    });

    it('favourites-changed sets the tabs and says its notice', () => {
      const favourites = { readOnly: false, tabs: [] };
      const removed = text('core.favourites.broken');

      const next = reduce(loaded, { favourites, removed, type: 'favourites-changed' });

      expect(next.snapshot?.favourites).toBe(favourites);
      expect(next.snapshot?.left).toBe(snapshot.left);
      expect(next.notice).toBe(removed);
    });

    it('zone-act-failed sets the notice to its reason', () => {
      expect(reduce(loaded, events.zoneActFailed).notice).toBe(events.zoneActFailed.reason);
    });

    it('a successful command clears the notice', () => {
      const noticed = reduce(loaded, events.actionFailed);

      const next = reduce(noticed, { before: noticed.notice, type: 'command-done' });

      expect(next.notice).toBeNull();
      expect(next.refusal).toBeNull();
    });
  });
});
