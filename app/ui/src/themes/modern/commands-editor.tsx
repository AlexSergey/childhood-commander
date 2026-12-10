import type { ReactElement } from 'react';

import type { CommandsEditorProps } from '../../kit';
import type { UserCommandRowModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { ButtonDrafts } from './button-drafts';
import { CommandForm } from './command-form';
import { Icon } from './icons';

/** The commands' section after its settings: the list with its buttons, New command and the draft as a form. */
export function CommandsEditor({ model }: CommandsEditorProps): ReactElement {
  const { t } = useI18n();

  return (
    <div className="mk-commands-editor">
      {model.problem !== null && (
        <p className="mk-command-problem" role="alert">
          <Icon name="alert" />
          <span>{model.problem}</span>
        </p>
      )}
      {model.commands.length === 0 ? (
        <p className="mk-command-none">{t('ui.commands.none')}</p>
      ) : (
        <ul className="mk-command-list">
          {model.commands.map((command) => (
            <CommandRow command={command} key={command.id} />
          ))}
        </ul>
      )}
      <div className="mk-command-new">
        <button className="mk-button" data-variant="secondary" onClick={model.create} type="button">
          {t('ui.commands.new')}
        </button>
      </div>
      {model.draft !== null && <CommandForm draft={model.draft} />}
      <ButtonDrafts buttons={model.buttons} create={model.newButton} />
    </div>
  );
}

function CommandRow({ command }: { readonly command: UserCommandRowModel }): ReactElement {
  const { t } = useI18n();

  return (
    <li className="mk-command-row">
      <div className="mk-command-row-text">
        <p className="mk-command-row-name">{command.name}</p>
        <p className="mk-command-row-program">{command.program}</p>
        {command.group !== null && (
          <p className="mk-command-row-group">
            {t('ui.commands.group.shown', { group: { kind: 'text', value: command.group } })}
          </p>
        )}
      </div>
      <div className="mk-command-row-buttons">
        <button className="mk-button" data-size="small" data-variant="secondary" onClick={command.edit} type="button">
          {t('ui.commands.edit')}
        </button>
        <button
          className="mk-button"
          data-size="small"
          data-variant="secondary"
          disabled={command.moveUp === null}
          onClick={command.moveUp ?? undefined}
          type="button"
        >
          {t('ui.commands.up')}
        </button>
        <button
          className="mk-button"
          data-size="small"
          data-variant="secondary"
          disabled={command.moveDown === null}
          onClick={command.moveDown ?? undefined}
          type="button"
        >
          {t('ui.commands.down')}
        </button>
        <button className="mk-button" data-size="small" data-variant="secondary" onClick={command.remove} type="button">
          {t('ui.commands.remove')}
        </button>
      </div>
    </li>
  );
}
