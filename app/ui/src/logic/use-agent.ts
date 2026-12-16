import { useCallback, useMemo, useState } from 'react';

import type { AgentLine, AgentView } from '../ipc/bindings.generated';
import type { AgentLineModel, AgentModel } from './models';

import { type I18n, useI18n } from '../i18n';
import { disconnectAgent } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';

const DETAILS_SEPARATOR = ' · ';

const outcomeOf = (line: AgentLine, { t, tText }: I18n): string => {
  switch (line.outcome.kind) {
    case 'done': {
      return t('ui.agent.done');
    }
    case 'not-reached': {
      return t('ui.agent.not-reached');
    }
    case 'refused': {
      return t('ui.agent.refused', { reason: { kind: 'text', value: tText(line.outcome.reason) } });
    }
    case 'running': {
      return t('ui.agent.running');
    }
  }
};

const lineOf = (line: AgentLine, i18n: I18n): AgentLineModel => ({
  details: line.details.join(DETAILS_SEPARATOR),
  kind: line.outcome.kind,
  number: line.number,
  outcome: outcomeOf(line, i18n),
  tool: i18n.tText(line.tool),
});

const droppedOf = ({ dropped }: AgentView, { t }: I18n): null | string =>
  dropped === 0 ? null : t('ui.agent.dropped', { count: { kind: 'count', value: dropped } });

/** The agent's session from `snapshot.agent`, or null: none connected, or no snapshot yet. */
export const useAgent = (): AgentModel | null => {
  const agent = useCore((state) => state.snapshot?.agent ?? null);
  const send = useSend();
  const i18n = useI18n();
  const [foldedSession, setFoldedSession] = useState<null | number>(null);
  const session = agent?.session ?? null;
  const folded = session !== null && session === foldedSession;
  const toggle = useCallback(() => {
    setFoldedSession((was) => (was === session ? null : session));
  }, [session]);

  // The fold is the session's: with no session it is gone, so the next one starts unfolded.
  if (session === null && foldedSession !== null) {
    setFoldedSession(null);
  }

  return useMemo(
    () =>
      agent === null
        ? null
        : {
            disconnect: (): void => {
              send(disconnectAgent);
            },
            log: {
              dropped: droppedOf(agent, i18n),
              folded,
              lines: agent.lines.map((line) => lineOf(line, i18n)),
              toggle,
            },
          },
    [agent, folded, i18n, send, toggle],
  );
};
