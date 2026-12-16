import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { AgentLine, AgentView } from '../ipc/bindings.generated';

import { calls, mockCore, refuse } from '../ipc/mock';
import { createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { events, snapshot, text } from '../test/fixtures';
import { useAgent } from './use-agent';

const withAgent = (): ReturnType<typeof createCoreStore> =>
  storeWith({ ...snapshot, agent: events.agentConnected.agent });

const line = (number: number, over: Partial<AgentLine> = {}): AgentLine => ({
  ...events.agentCommand.line,
  number,
  ...over,
});

const withLines = (lines: readonly AgentLine[], dropped = 0): ReturnType<typeof createCoreStore> => {
  const agent: AgentView = { ...events.agentConnected.agent, dropped, lines: [...lines] };

  return storeWith({ ...snapshot, agent });
};

describe('useAgent', () => {
  describe('negative cases', () => {
    it('is null without an agent', () => {
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(storeWith(snapshot)) });

      expect(result.current).toBeNull();
    });

    it('is null before the snapshot', () => {
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });

    it('is null again after the agent disconnected', () => {
      const store = withAgent();
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(store) });

      act(() => {
        store.dispatch(events.agentDisconnected);
      });

      expect(result.current).toBeNull();
    });

    it('shows a refused disconnect in the notice line', async () => {
      mockCore({ disconnectAgent: () => refuse('no-agent') });
      const store = withAgent();
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(store) });

      result.current?.disconnect();

      await waitFor(() => {
        expect(store.getState().notice).not.toBeNull();
      });
    });

    it('says nothing of earlier lines when none were dropped', () => {
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(withLines([line(1)])) });

      expect(result.current?.log.dropped).toBeNull();
    });

    it('an empty session has no lines', () => {
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(withAgent()) });

      expect(result.current?.log.lines).toEqual([]);
    });

    it('the fold is gone when one session replaces another', () => {
      const store = withAgent();
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(store) });
      act(() => {
        result.current?.log.toggle();
      });

      act(() => {
        store.dispatch({ agent: { ...events.agentConnected.agent, session: 2 }, type: 'agent-connected' });
      });

      expect(result.current?.log.folded).toBe(false);
    });

    it('the fold is gone with the session', () => {
      const store = withAgent();
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(store) });
      act(() => {
        result.current?.log.toggle();
      });
      expect(result.current?.log.folded).toBe(true);

      act(() => {
        store.dispatch(events.agentDisconnected);
      });
      act(() => {
        store.dispatch(events.agentConnected);
      });

      expect(result.current?.log.folded).toBe(false);
    });
  });

  describe('positive cases', () => {
    it('is set by a snapshot that holds an agent', () => {
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(withAgent()) });

      expect(result.current).not.toBeNull();
    });

    it('is set by agent-connected', () => {
      const store = storeWith(snapshot);
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(store) });

      act(() => {
        store.dispatch(events.agentConnected);
      });

      expect(result.current).not.toBeNull();
    });

    it('disconnects through the core', async () => {
      mockCore({ disconnectAgent: () => null });
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(withAgent()) });

      result.current?.disconnect();

      await waitFor(() => {
        expect(calls()).toEqual([{ args: {}, command: 'disconnect_agent' }]);
      });
    });

    it('words each line: its number, its tool, its details joined and its outcome', () => {
      const lines = [line(1), line(2, { details: [], tool: text('core.agent.tool.read-window') })];
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(withLines(lines)) });

      expect(result.current?.log.lines).toEqual([
        { details: 'left · docs', kind: 'done', number: 1, outcome: 'Done', tool: 'Opened a folder' },
        { details: '', kind: 'done', number: 2, outcome: 'Done', tool: 'Read the window' },
      ]);
    });

    it('words a refusal with its reason', () => {
      const refused = line(1, {
        outcome: { kind: 'refused', reason: text('core.error.needs-the-user') },
        tool: text('core.agent.tool.answer'),
      });
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(withLines([refused])) });

      expect(result.current?.log.lines[0]).toMatchObject({
        kind: 'refused',
        outcome: 'Refused: Only you can answer this. The question stays in the window for you.',
      });
    });

    it('words a line still running and one not reached', () => {
      const lines = [line(1, { outcome: { kind: 'running' } }), line(2, { outcome: { kind: 'not-reached' } })];
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(withLines(lines)) });

      expect(result.current?.log.lines.map((each) => [each.kind, each.outcome])).toEqual([
        ['running', 'Still running'],
        ['not-reached', 'Not reached in time'],
      ]);
    });

    it('says how many earlier lines are not shown', () => {
      const { result: one } = renderHook(() => useAgent(), { wrapper: coreWrapper(withLines([line(2)], 1)) });
      const { result: many } = renderHook(() => useAgent(), { wrapper: coreWrapper(withLines([line(13)], 12)) });

      expect(one.current?.log.dropped).toBe('1 earlier line is not shown');
      expect(many.current?.log.dropped).toBe('12 earlier lines are not shown');
    });

    it('folds and unfolds the list', () => {
      const { result } = renderHook(() => useAgent(), { wrapper: coreWrapper(withAgent()) });
      expect(result.current?.log.folded).toBe(false);

      act(() => {
        result.current?.log.toggle();
      });
      expect(result.current?.log.folded).toBe(true);

      act(() => {
        result.current?.log.toggle();
      });
      expect(result.current?.log.folded).toBe(false);
    });
  });
});
