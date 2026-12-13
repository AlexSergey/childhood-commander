import { useState } from 'react';

import type { UiKey } from '../i18n/keys';
import type { LineKind, OperationId, OperationOutcome, ReportLine } from '../ipc/bindings.generated';
import type { OutcomeModel, OutcomeTone } from './models';

import { useI18n } from '../i18n';
import { useCore } from '../state/store';

const DRY_RUN = { args: {}, key: 'core.operation.dry-run' } as const;

const KIND_LABELS: Readonly<Record<LineKind, UiKey>> = {
  'deleted-permanently': 'ui.outcome.kind.deleted-permanently',
  failed: 'ui.outcome.kind.failed',
  'kept-partly': 'ui.outcome.kind.kept-partly',
  note: 'ui.outcome.kind.note',
  refused: 'ui.outcome.kind.refused',
  skipped: 'ui.outcome.kind.skipped',
};

// The tone of an end, and its lines: a failure's or a refusal's reason first.
const shapeOf = (outcome: OperationOutcome): { readonly lines: readonly ReportLine[]; readonly tone: OutcomeTone } => {
  switch (outcome.kind) {
    case 'cancelled': {
      return { lines: outcome.report.lines, tone: 'cancelled' };
    }
    case 'done': {
      return { lines: outcome.report.lines, tone: outcome.report.lines.length === 0 ? 'done' : 'warning' };
    }
    case 'failed': {
      return { lines: [{ kind: 'failed', text: outcome.reason }, ...outcome.report.lines], tone: 'failed' };
    }
    case 'refused': {
      return { lines: [{ kind: 'refused', text: outcome.reason }], tone: 'refused' };
    }
  }
};

/** The last outcome until Close or the next operation starts (the closed one's id kept in React state). */
export const useOutcome = (): null | OutcomeModel => {
  const last = useCore((state) => state.lastOutcome);
  const { t, tText } = useI18n();
  const [closed, setClosed] = useState<null | OperationId>(null);

  if (last === null || last.id === closed) {
    return null;
  }
  const { lines, tone } = shapeOf(last.outcome);
  const dryRun = last.outcome.kind !== 'refused' && last.outcome.report.dryRun;

  return {
    close: (): void => {
      setClosed(last.id);
    },
    display: last.display,
    dryRun: dryRun ? tText(DRY_RUN) : null,
    lines: lines.map((line) => ({ kind: line.kind, label: t(KIND_LABELS[line.kind]), text: tText(line.text) })),
    linesOpen: tone === 'failed' || tone === 'refused',
    summary: tText(last.summary),
    tone,
  };
};
