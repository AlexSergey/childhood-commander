import type { AgentLine, AgentView, Event, Snapshot } from '../../src/ipc/bindings.generated';

import { browseSnapshot } from './browse';

/** An agent's session as the core shows it: session 1, on the real disk, no command yet. */
const AGENT: AgentView = { dropped: 0, lines: [], place: 'real-disk', session: 1 };

/** The start of the app with an agent already connected. */
export const agentSnapshot = (): Snapshot => ({ ...browseSnapshot(), agent: AGENT });

export const agentConnected: Event = { agent: AGENT, type: 'agent-connected' };

export const agentDisconnected: Event = { session: AGENT.session, type: 'agent-disconnected' };

/** An agent's command as the core lists it. */
export const agentLine = (
  number: number,
  tool: string,
  outcome: AgentLine['outcome'],
  details: readonly string[] = [],
): AgentLine => ({ details: [...details], number, outcome, tool: { args: {}, key: `core.agent.tool.${tool}` } });

/** `agent-command`: the line, as it happens. */
export const agentCommand = (line: AgentLine): Event => ({ line, type: 'agent-command' });

/** The session with these lines already listed, and how many older ones the core did not keep. */
export const agentListing = (lines: readonly AgentLine[], dropped = 0): Snapshot => ({
  ...browseSnapshot(),
  agent: { ...AGENT, dropped, lines: [...lines] },
});

/** Each outcome of a command once: done, refused, still running, not reached in time. */
export const everyOutcome: readonly AgentLine[] = [
  agentLine(1, 'open', { kind: 'done' }, ['left', 'Documents']),
  agentLine(2, 'answer', { kind: 'refused', reason: { args: {}, key: 'core.error.needs-the-user' } }, ['Copy']),
  agentLine(3, 'run-command', { kind: 'running' }, ['copy']),
  agentLine(4, 'wait-until', { kind: 'not-reached' }, ['operation-finished']),
];
