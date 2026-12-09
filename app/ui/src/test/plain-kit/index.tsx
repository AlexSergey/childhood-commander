import { Fragment, type ReactElement, useId } from 'react';

import type { ThemeKit } from '../../kit';
import type {
  FieldModel,
  ItemModel,
  QuestionBodyModel,
  QuestionModel,
  SettingRowModel,
  TextPart,
} from '../../logic/models';

import { useI18n } from '../../i18n';

// A test-only kit of plain unstyled elements and a different layout: the action bar first, the panels stacked.
// It borrows a shipped name for the type and is never a theme choice. It keeps the roles and the labels of the
// modern kit, which is what the swap proof compares.
export const plainKit = {
  ActionBar: ({ actions }): ReactElement => {
    const { t } = useI18n();

    return (
      <div aria-label={t('ui.kit.actions')} role="toolbar">
        {actions.map((action) => (
          <button key={action.id} onClick={action.run} type="button">
            {action.name}
          </button>
        ))}
      </div>
    );
  },
  Dialog: ({ busy, children, describedBy, onClose, onKeyDown, role, title }): ReactElement => {
    const { t } = useI18n();

    return (
      // eslint-disable-next-line jsx-a11y-x/no-noninteractive-element-interactions -- a dialog takes its question's keys
      <section
        aria-busy={busy}
        aria-describedby={describedBy}
        aria-label={title}
        onKeyDown={(event) => {
          onKeyDown?.(event.nativeEvent);
          if (event.key === 'Escape' && !event.nativeEvent.defaultPrevented) {
            onClose();
          }
        }}
        role={role ?? 'dialog'}
      >
        <button onClick={onClose} type="button">
          {t('ui.kit.close')}
        </button>
        {children}
      </section>
    );
  },
  EntryRow: ({ entry, onOpen, onPoint, position, setSize }): ReactElement => (
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the keys are the keymap's job
    <li
      aria-posinset={position}
      aria-selected={entry.atCursor}
      aria-setsize={setSize}
      data-hidden={entry.hidden ? '' : undefined}
      onClick={onPoint}
      onDoubleClick={onOpen}
      role="option"
    >
      <span>{entry.name}</span>
      <span>{entry.size}</span>
    </li>
  ),
  Frame: ({
    actionBar,
    banner,
    left,
    notice,
    operation,
    question,
    right,
    settings,
    settingsButton,
    title,
    views,
  }): ReactElement => {
    const covered = settings !== null;

    return (
      <div data-testid="kit-plain">
        {banner === null ? null : <p role="note">{banner}</p>}
        <div hidden={covered}>{actionBar}</div>
        <h1>{title}</h1>
        <button aria-pressed={settingsButton.pressed} onClick={settingsButton.press} type="button">
          {settingsButton.label}
        </button>
        {notice === null ? null : <p role="status">{notice}</p>}
        {operation}
        {settings}
        <div hidden={covered}>{left}</div>
        <div hidden={covered}>{right}</div>
        {views}
        {question}
      </div>
    );
  },
  ModuleView: ({ view }): ReactElement => {
    const { t } = useI18n();
    const { body } = view;

    return (
      <section aria-label={view.title} role="dialog">
        <button onClick={view.close} type="button">
          {t('ui.kit.close')}
        </button>
        {body.kind === 'text' ? <p>{body.text}</p> : null}
        {body.kind === 'list' ? (
          <ul>
            {body.items.map((item, index) => (
              // eslint-disable-next-line @eslint-react/no-array-index-key -- lines may repeat
              <li key={`${index}-${item}`}>{item}</li>
            ))}
          </ul>
        ) : null}
        {body.kind === 'progress' ? (
          <progress
            aria-label={body.label}
            max={body.total ?? undefined}
            value={body.total === null ? undefined : body.done}
          >
            {body.label}
          </progress>
        ) : null}
      </section>
    );
  },
  name: 'modern',
  Outcome: ({ outcome }): ReactElement => {
    const { t } = useI18n();

    return (
      <div role="status">
        <p>{outcome.summary}</p>
        {outcome.dryRun === null ? null : <p>{outcome.dryRun}</p>}
        {outcome.lines.length === 0 ? null : (
          <details open={outcome.linesOpen}>
            <summary>{t('ui.outcome.lines')}</summary>
            <ul>
              {outcome.lines.map((line, index) => (
                // eslint-disable-next-line @eslint-react/no-array-index-key -- lines may repeat
                <li key={`${index}-${line.text}`}>
                  <span>{line.label}</span> <span>{line.text}</span>
                </li>
              ))}
            </ul>
          </details>
        )}
        <button onClick={outcome.close} type="button">
          {t('ui.outcome.close')}
        </button>
      </div>
    );
  },
  OutcomeDialog: ({ outcome }): ReactElement => {
    const { t } = useI18n();

    return (
      <plainKit.Dialog
        onClose={outcome.close}
        onKeyDown={(event) => {
          if (event.key === 'Enter') {
            event.preventDefault();
            outcome.close();
          }
        }}
        role="alertdialog"
        title={outcome.summary}
      >
        {outcome.dryRun === null ? null : <p>{outcome.dryRun}</p>}
        <ul>
          {outcome.lines.map((line, index) => (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- lines may repeat
            <li key={`${index}-${line.text}`}>
              <span>{line.label}</span> <span>{line.text}</span>
            </li>
          ))}
        </ul>
        <button onClick={outcome.close} type="button">
          {t('ui.outcome.ok')}
        </button>
      </plainKit.Dialog>
    );
  },
  Panel: ({ panel, zoneTabs }): ReactElement => {
    const { t } = useI18n();

    return (
      // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events, jsx-a11y-x/no-noninteractive-element-interactions -- a click activates the panel; keys are the keymap's job
      <section
        aria-label={t(panel.id === 'left' ? 'ui.kit.panel-left' : 'ui.kit.panel-right')}
        onClick={panel.activate}
      >
        {zoneTabs}
        <p aria-label={t('ui.kit.path')}>
          {panel.path.map((segment, index) => (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- a path may repeat a name
            <button key={`${index}-${segment.name}`} onClick={segment.open} type="button">
              {segment.name}
            </button>
          ))}
        </p>
        <ul aria-label={t('ui.kit.entries')} role="listbox">
          {Array.from({ length: panel.total }, (_, index) => {
            const entry = panel.rowAt(index);

            return entry === null ? null : (
              <plainKit.EntryRow
                entry={entry}
                key={entry.id}
                onOpen={() => {
                  panel.open(entry.id);
                }}
                onPoint={() => {
                  panel.moveCursorTo(entry.id);
                }}
                panelActive={panel.active}
                position={index + 1}
                setSize={panel.total}
              />
            );
          })}
        </ul>
        <plainKit.StatusBar text={panel.status} />
      </section>
    );
  },
  Progress: ({ current, detail, done, label, onCancel, total }): ReactElement => {
    const { t } = useI18n();

    return (
      <div>
        <progress aria-label={label} max={total ?? undefined} value={total === null ? undefined : done}>
          {label}
        </progress>
        {current === null ? null : <p>{current}</p>}
        {detail === null ? null : <p>{detail}</p>}
        {onCancel === null ? null : (
          <button onClick={onCancel} type="button">
            {t('ui.kit.cancel')}
          </button>
        )}
      </div>
    );
  },
  Question: ({ question }): ReactElement => <PlainQuestion question={question} />,
  SettingsScreen: ({ model }): ReactElement => {
    const { t } = useI18n();
    const { page, search } = model;

    return (
      <section aria-label={model.title}>
        <button onClick={model.close} type="button">
          {t('ui.settings.back')}
        </button>
        <input
          aria-label={t('ui.settings.search.label')}
          onChange={(event) => {
            search.change(event.target.value);
          }}
          type="search"
          value={search.query}
        />
        <nav aria-label={t('ui.settings.sections')}>
          {model.sections.map((section) => (
            <button
              aria-current={section.current ? 'page' : undefined}
              key={section.id}
              onClick={section.open}
              type="button"
            >
              {section.title}
              {section.matches === null || section.matches === 0 ? null : (
                <span
                  aria-label={t('ui.settings.search.matches', { count: { kind: 'count', value: section.matches } })}
                >
                  {section.matches}
                </span>
              )}
            </button>
          ))}
        </nav>
        {page === null ? (
          <h1>{search.nothing}</h1>
        ) : (
          <div>
            <h1>
              <PlainMarked parts={page.title} />
            </h1>
            <p>{page.description}</p>
            {model.notice === null ? null : (
              <p role="status">
                <span>{model.notice.title}</span>
                <span>{model.notice.text}</span>
              </p>
            )}
            {page.rows.map((row) => (
              <PlainRow key={row.key} row={row} />
            ))}
          </div>
        )}
      </section>
    );
  },
  StatusBar: ({ text }): ReactElement => <p>{text}</p>,
  ZoneTabs: ({ freeSpace, tabs }): ReactElement => {
    const { t } = useI18n();

    return (
      <div aria-label={t('ui.kit.zones')} role="tablist">
        {tabs.map((tab) => (
          <button aria-selected={tab.current} key={tab.id} onClick={tab.open} role="tab" type="button">
            {tab.name}
          </button>
        ))}
        {freeSpace === null ? null : <span>{freeSpace}</span>}
      </div>
    );
  },
} satisfies ThemeKit;

function PlainBody({ body }: { readonly body: QuestionBodyModel }): null | ReactElement {
  const { t } = useI18n();

  switch (body.kind) {
    case 'conflict': {
      return (
        <ul>
          <PlainItem heading={t('ui.question.existing')} item={body.existing} />
          <PlainItem heading={t('ui.question.incoming')} item={body.incoming} />
        </ul>
      );
    }
    case 'delete': {
      return <PlainNames more={body.more} names={body.names} />;
    }
    case 'error': {
      return (
        <>
          <PlainNames more={null} names={[body.item]} />
          <p>{body.reason}</p>
        </>
      );
    }
    case 'form': {
      return null;
    }
    case 'protected': {
      return <PlainNames more={null} names={[body.item]} />;
    }
    case 'transfer': {
      return (
        <>
          <PlainNames more={body.more} names={body.names} />
          {body.refused.length === 0 ? null : (
            <ul>
              {body.refused.map((item, index) => (
                // eslint-disable-next-line @eslint-react/no-array-index-key -- names may repeat
                <li key={`${index}-${item.name}`}>
                  <span>{item.name}</span> <span>{item.reason}</span>
                </li>
              ))}
            </ul>
          )}
          {body.moreRefused === null ? null : <p>{body.moreRefused}</p>}
          {body.notes.map((note, index) => (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- notes may repeat
            <p key={`${index}-${note}`}>{note}</p>
          ))}
        </>
      );
    }
  }
}

function PlainField({ disabled, field }: { readonly disabled: boolean; readonly field: FieldModel }): ReactElement {
  const problem = field.problem === null ? null : <p>{field.problem}</p>;

  switch (field.kind) {
    case 'check': {
      return (
        <label>
          <input checked={field.on} disabled={disabled} onChange={field.toggle} type="checkbox" />
          {field.label}
          {problem}
        </label>
      );
    }
    case 'choice': {
      return (
        <fieldset disabled={disabled}>
          <legend>{field.label}</legend>
          {field.options.map((option) => (
            <label key={option.value}>
              <input
                checked={option.value === field.selected}
                name={field.id}
                onChange={() => {
                  field.choose(option.value);
                }}
                type="radio"
              />
              {option.label}
            </label>
          ))}
          {problem}
        </fieldset>
      );
    }
    case 'secret':
    case 'text': {
      const { change } = field;

      return (
        <label>
          {field.label}
          <input
            aria-invalid={field.problem === null ? undefined : true}
            disabled={disabled}
            onChange={(event) => {
              change(event.target.value);
            }}
            type={field.kind === 'secret' ? 'password' : 'text'}
            value={field.value}
          />
          {problem}
        </label>
      );
    }
  }
}

function PlainItem({ heading, item }: { readonly heading: string; readonly item: ItemModel }): ReactElement {
  const { t } = useI18n();

  return (
    <li>
      <span>{heading}</span> <span>{item.name}</span> <span>{item.size}</span> <span>{item.modified}</span>
      {item.newer ? <span> {t('ui.question.newer')}</span> : null}
    </li>
  );
}

function PlainMarked({ parts }: { readonly parts: readonly TextPart[] }): ReactElement {
  return (
    <>
      {parts.map((part, index) =>
        // eslint-disable-next-line @eslint-react/no-array-index-key -- the parts of one text have no identity but their place
        part.mark ? <mark key={index}>{part.text}</mark> : <Fragment key={index}>{part.text}</Fragment>,
      )}
    </>
  );
}

function PlainNames({
  more,
  names,
}: {
  readonly more: null | string;
  readonly names: readonly string[];
}): ReactElement {
  return (
    <>
      <ul>
        {names.map((name, index) => (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- names may repeat
          <li key={`${index}-${name}`}>{name}</li>
        ))}
      </ul>
      {more === null ? null : <p>{more}</p>}
    </>
  );
}

function PlainQuestion({ question }: { readonly question: QuestionModel }): ReactElement {
  const { danger, forAll, message, pending } = question;
  const messageId = useId();
  const dangerId = useId();
  const described = [message === null ? null : messageId, danger === null ? null : dangerId].filter(
    (id) => id !== null,
  );

  return (
    <plainKit.Dialog
      busy={pending}
      key={question.id}
      {...(described.length === 0 ? {} : { describedBy: described.join(' ') })}
      onClose={question.cancel}
      onKeyDown={question.onKeyDown}
      role={danger === null ? 'dialog' : 'alertdialog'}
      title={question.title}
    >
      {message === null ? null : <p id={messageId}>{message}</p>}
      <PlainBody body={question.body} />
      {question.fields.map((field) => (
        <PlainField disabled={pending} field={field} key={field.id} />
      ))}
      {danger === null ? null : <p id={dangerId}>{danger}</p>}
      {question.answers.map((answer) => (
        <button
          aria-keyshortcuts={answer.letter ?? undefined}
          disabled={pending}
          key={answer.key}
          onClick={answer.choose}
          type="button"
        >
          {answer.label}
        </button>
      ))}
      {forAll === null ? null : (
        <label>
          <input checked={forAll.on} disabled={pending} onChange={forAll.toggle} type="checkbox" />
          {forAll.label}
        </label>
      )}
    </plainKit.Dialog>
  );
}

function PlainRow({ row }: { readonly row: SettingRowModel }): ReactElement {
  const label = row.label.map((part) => part.text).join('');
  const { control } = row;

  return (
    <div aria-label={label} role="group">
      <span>
        <PlainMarked parts={row.label} />
      </span>
      <p>
        <PlainMarked parts={row.description} />
      </p>
      {control.kind === 'always' ? (
        <span>{control.text}</span>
      ) : control.kind === 'toggle' ? (
        <input
          aria-label={label}
          checked={control.value}
          disabled={control.disabled}
          onChange={(event) => {
            control.set(event.target.checked);
          }}
          type="checkbox"
        />
      ) : (
        control.options.map((option) => (
          <label key={option.value}>
            <input
              checked={option.value === control.value}
              disabled={control.disabled}
              name={row.key}
              onChange={() => {
                control.choose(option.value);
              }}
              type="radio"
            />
            {option.label}
          </label>
        ))
      )}
      {row.problem === null ? null : <p>{row.problem}</p>}
    </div>
  );
}
