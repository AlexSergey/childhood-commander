import { type ReactElement, useEffect, useId, useRef, useState } from 'react';

import type { ArgModel, CommandDraftModel, DraftText } from '../../logic/models';

import { useI18n } from '../../i18n';
import { SettingControl } from './setting-control';

/** The command being edited: its fields, its arguments in order, the folder, the output, Save and Cancel. */
export function CommandForm({ draft }: { readonly draft: CommandDraftModel }): ReactElement {
  const { t } = useI18n();
  const hintId = useId();
  const argsProblemId = useId();
  const folderId = useId();
  const outputId = useId();
  const formRef = useRef<HTMLFormElement>(null);

  // Escape cancels the draft first; the settings screen leaves an Escape that was handled.
  useEffect(() => {
    const form = formRef.current;
    const onKeyDown = (event: KeyboardEvent): void => {
      // An open placeholder menu takes its own Escape.
      const menu = event.target instanceof Element ? event.target.closest('.mk-command-menu') : null;

      if (event.key === 'Escape' && menu?.querySelector('[role="menu"]') == null) {
        event.preventDefault();
        draft.cancel();
      }
    };

    form?.addEventListener('keydown', onKeyDown);

    return (): void => {
      form?.removeEventListener('keydown', onKeyDown);
    };
  }, [draft]);

  return (
    <form
      className="mk-command-form"
      onSubmit={(event) => {
        event.preventDefault();
        draft.save();
      }}
      ref={formRef}
    >
      <TextField label={t('ui.commands.name')} text={draft.name} />
      <TextField label={t('ui.commands.program')} text={draft.program} />
      <TextField label={t('ui.commands.group')} text={draft.group} />
      <div className="mk-field">
        <p className="mk-field-label">{t('ui.commands.args')}</p>
        <ul aria-describedby={hintId} aria-label={t('ui.commands.args')} className="mk-command-args">
          {draft.args.map((arg) => (
            <li className="mk-command-arg" key={arg.id}>
              <ArgField arg={arg} />
            </li>
          ))}
        </ul>
        <p className="mk-field-hint" id={hintId}>
          {t('ui.commands.args-hint')}
        </p>
        {draft.argsProblem !== null && (
          <p className="mk-field-problem" id={argsProblemId} role="alert">
            {draft.argsProblem}
          </p>
        )}
        <div className="mk-command-add">
          <button
            className="mk-button"
            data-size="small"
            data-variant="secondary"
            onClick={draft.addText}
            type="button"
          >
            {t('ui.commands.add-text')}
          </button>
          <PlaceholderMenu placeholders={draft.placeholders} />
        </div>
      </div>
      <div className="mk-field mk-command-choice">
        <p className="mk-field-label" id={folderId}>
          {t('ui.commands.folder')}
        </p>
        <SettingControl
          control={{
            choose: (value): void => {
              if (value === 'active-folder' || value === 'fixed' || value === 'other-folder') {
                draft.folder.choose(value);
              }
            },
            disabled: false,
            kind: 'choice',
            options: [
              { label: t('ui.commands.folder.active'), value: 'active-folder' },
              { label: t('ui.commands.folder.other-panel'), value: 'other-folder' },
              { label: t('ui.commands.folder.fixed'), value: 'fixed' },
            ],
            value: draft.folder.choice,
          }}
          describedBy={undefined}
          labelId={folderId}
        />
        {draft.folder.choice === 'fixed' && (
          <TextField label={t('ui.commands.folder.fixed')} text={draft.folder.path} />
        )}
      </div>
      <div className="mk-field mk-command-choice">
        <p className="mk-field-label" id={outputId}>
          {t('ui.commands.output')}
        </p>
        <SettingControl
          control={{
            choose: (value): void => {
              if (value === 'hidden' || value === 'shown') {
                draft.setOutput(value);
              }
            },
            disabled: false,
            kind: 'choice',
            options: [
              { label: t('ui.commands.output.hidden'), value: 'hidden' },
              { label: t('ui.commands.output.shown'), value: 'shown' },
            ],
            value: draft.output,
          }}
          describedBy={undefined}
          labelId={outputId}
        />
      </div>
      <div className="mk-command-form-buttons">
        <button className="mk-button" data-variant="primary" type="submit">
          {t('ui.commands.save')}
        </button>
        <button className="mk-button" data-variant="secondary" onClick={draft.cancel} type="button">
          {t('ui.commands.cancel')}
        </button>
      </div>
    </form>
  );
}

function ArgField({ arg }: { readonly arg: ArgModel }): ReactElement {
  const { t } = useI18n();

  return (
    <>
      {arg.kind === 'text' && (
        <input
          aria-label={t('ui.commands.args')}
          className="mk-field-input"
          onChange={(event) => {
            arg.text.change(event.target.value);
          }}
          type="text"
          value={arg.text.value}
        />
      )}
      {arg.kind === 'placeholder' && <span className="mk-command-arg-label">{arg.label}</span>}
      {arg.kind === 'asked' && (
        <>
          <span className="mk-command-arg-label">{arg.label}</span>
          <input
            aria-label={t('ui.commands.prompt')}
            className="mk-field-input"
            onChange={(event) => {
              arg.prompt.change(event.target.value);
            }}
            type="text"
            value={arg.prompt.value}
          />
        </>
      )}
      <button className="mk-button" data-size="small" data-variant="ghost" onClick={arg.remove} type="button">
        {t('ui.commands.remove')}
      </button>
    </>
  );
}

function PlaceholderMenu({ placeholders }: { readonly placeholders: CommandDraftModel['placeholders'] }): ReactElement {
  const { t } = useI18n();
  const [open, setOpen] = useState(false);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open) {
      listRef.current?.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    }
  }, [open]);

  const close = (): void => {
    setOpen(false);
    buttonRef.current?.focus();
  };

  return (
    <div
      className="mk-command-menu"
      onKeyDown={(event) => {
        if (open && event.key === 'Escape') {
          event.stopPropagation();
          close();
        }
      }}
      role="presentation"
    >
      <button
        aria-expanded={open}
        aria-haspopup="menu"
        className="mk-button"
        data-size="small"
        data-variant="secondary"
        onClick={() => {
          setOpen((was) => !was);
        }}
        ref={buttonRef}
        type="button"
      >
        {t('ui.commands.add-placeholder')}
      </button>
      {open && (
        <div className="mk-command-menu-list" ref={listRef} role="menu">
          {placeholders.map((placeholder) => (
            <button
              className="mk-command-menu-item"
              key={placeholder.label}
              onClick={() => {
                placeholder.add();
                close();
              }}
              role="menuitem"
              type="button"
            >
              {placeholder.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function TextField({ label, text }: { readonly label: string; readonly text: DraftText }): ReactElement {
  const id = useId();
  const problemId = useId();

  return (
    <div className="mk-field">
      <label htmlFor={id}>{label}</label>
      <input
        aria-describedby={text.problem === null ? undefined : problemId}
        aria-invalid={text.problem === null ? undefined : true}
        className="mk-field-input"
        id={id}
        onChange={(event) => {
          text.change(event.target.value);
        }}
        type="text"
        value={text.value}
      />
      {text.problem !== null && (
        <p className="mk-field-problem" id={problemId}>
          {text.problem}
        </p>
      )}
    </div>
  );
}
