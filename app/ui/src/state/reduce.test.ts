import { describe, expect, it } from 'vitest';

import { events, FILE_ENTRIES, progress, snapshot, text } from '../test/fixtures';
import { type CoreState, initialState } from './core-state';
import { reduce } from './reduce';

const loaded: CoreState = { ...initialState, snapshot };

describe('reduce', () => {
  describe('negative cases', () => {
    it('ignores a panel event before the snapshot', () => {
      expect(reduce(initialState, events.panelChanged)).toBe(initialState);
      expect(reduce(initialState, events.activePanelChanged)).toBe(initialState);
      expect(reduce(initialState, events.zonesChanged)).toBe(initialState);
      expect(reduce(initialState, events.themeChanged)).toBe(initialState);
    });

    it('leaves the state alone when a setting changes', () => {
      expect(reduce(loaded, { key: 'theme', type: 'setting-changed', value: 'dark' })).toBe(loaded);
    });

    it('ignores a view-closed of an unknown view', () => {
      expect(reduce(loaded, events.viewClosed)).toBe(loaded);
    });

    it('keeps the snapshot when a command is refused and records the refusal and its notice', () => {
      const refusal = { code: 'unknown-entry', text: text('core.error.unknown-entry') };

      const next = reduce(loaded, { refusal, type: 'command-refused' });

      expect(next.snapshot).toBe(snapshot);
      expect(next.refusal).toBe(refusal);
      expect(next.notice).toBe(refusal.text);
    });

    it('keeps a notice set after the command was sent and clears the refusal', () => {
      const refused = reduce(loaded, { refusal: { code: 'x', text: text('core.error.x') }, type: 'command-refused' });
      const before = refused.notice;
      const failed = reduce(refused, events.actionFailed);

      const next = reduce(failed, { before, type: 'command-done' });

      expect(next.notice).toBe(events.actionFailed.reason);
      expect(next.refusal).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('replaces a panel on panel-changed', () => {
      const next = reduce(loaded, events.panelChanged);

      expect(next.snapshot?.left.cursor).toBe(FILE_ENTRIES[0]?.id);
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

    it('tracks an operation from progress to finished', () => {
      const running = reduce(loaded, events.operationProgress);

      expect(running.operation).toEqual({ id: 3, progress });

      const finished = reduce(running, events.operationFinished);

      expect(finished.operation).toBeNull();
      expect(finished.lastOutcome).toEqual(events.operationFinished.outcome);
    });

    it('updates the theme and the locale', () => {
      expect(reduce(loaded, events.themeChanged).snapshot?.theme).toBe('dark');
      expect(reduce(loaded, events.localeChanged).snapshot?.locale).toBe('ru');
    });

    it('action-failed sets the notice to its reason', () => {
      expect(reduce(loaded, events.actionFailed).notice).toBe(events.actionFailed.reason);
    });

    it('a successful command clears the notice', () => {
      const noticed = reduce(loaded, events.actionFailed);

      const next = reduce(noticed, { before: noticed.notice, type: 'command-done' });

      expect(next.notice).toBeNull();
      expect(next.refusal).toBeNull();
    });
  });
});
