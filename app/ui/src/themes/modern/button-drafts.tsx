import { type ReactElement, useId } from 'react';

import type { ButtonDraftModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { SettingControl } from './setting-control';

const NONE = 'none';

/** The buttons of the bar after the commands: one form each, then New button. */
export function ButtonDrafts({
  buttons,
  create,
}: {
  readonly buttons: readonly ButtonDraftModel[];
  readonly create: () => void;
}): ReactElement {
  const { t } = useI18n();

  return (
    <div className="mk-button-drafts">
      {buttons.map((button) => (
        <ButtonDraft button={button} key={button.id ?? 'new'} />
      ))}
      <div className="mk-command-new">
        <button className="mk-button" data-variant="secondary" onClick={create} type="button">
          {t('ui.buttons.new')}
        </button>
      </div>
    </div>
  );
}

function ButtonDraft({ button }: { readonly button: ButtonDraftModel }): ReactElement {
  const { t } = useI18n();
  const labelId = useId();
  const symbolId = useId();
  const runsId = useId();
  const problemId = useId();
  const stored = button.id !== null;
  const problem = button.problems.runs;

  return (
    <form
      className="mk-command-form mk-button-draft"
      onSubmit={(event) => {
        event.preventDefault();
        button.save();
      }}
    >
      <div className="mk-field">
        <label htmlFor={labelId}>{t('ui.buttons.label')}</label>
        <input
          className="mk-field-input"
          id={labelId}
          onChange={(event) => {
            button.setLabel(event.target.value);
          }}
          type="text"
          value={button.label}
        />
      </div>
      <div className="mk-field mk-command-choice">
        <p className="mk-field-label" id={symbolId}>
          {t('ui.buttons.symbol')}
        </p>
        <SettingControl
          control={{
            choose: (value): void => {
              button.setSymbol(button.symbols.find((choice) => choice.symbol === value)?.symbol ?? null);
            },
            disabled: false,
            kind: 'choice',
            options: [
              { label: t('ui.buttons.symbol.none'), value: NONE },
              ...button.symbols.map((choice) => ({ label: choice.label, value: choice.symbol })),
            ],
            value: button.symbol ?? NONE,
          }}
          describedBy={undefined}
          labelId={symbolId}
        />
      </div>
      <div className="mk-field mk-command-choice">
        <p className="mk-field-label" id={runsId}>
          {t('ui.buttons.runs')}
        </p>
        <SettingControl
          control={{
            choose: button.setRuns,
            disabled: false,
            kind: 'choice',
            options: button.runnable.map((line) => ({ label: line.title, value: line.key })),
            value: button.runs,
          }}
          describedBy={problem === undefined ? undefined : problemId}
          labelId={runsId}
        />
        {problem !== undefined && (
          <p className="mk-field-problem" id={problemId} role="alert">
            {problem}
          </p>
        )}
      </div>
      <div className="mk-command-form-buttons">
        <button className="mk-button" data-variant="primary" type="submit">
          {t('ui.commands.save')}
        </button>
        <button className="mk-button" data-variant="secondary" disabled={!stored} onClick={button.remove} type="button">
          {t('ui.commands.remove')}
        </button>
        <button className="mk-button" data-variant="secondary" disabled={!stored} onClick={button.up} type="button">
          {t('ui.commands.up')}
        </button>
        <button className="mk-button" data-variant="secondary" disabled={!stored} onClick={button.down} type="button">
          {t('ui.commands.down')}
        </button>
      </div>
    </form>
  );
}
