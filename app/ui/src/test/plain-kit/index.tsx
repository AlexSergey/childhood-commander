import { Fragment, type ReactElement } from 'react';

import type { ThemeKit } from '../../kit';
import type { SettingRowModel, TextPart } from '../../logic/models';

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
  Confirm: ({ confirm, items, onCancel, onConfirm, question }): ReactElement => {
    const { t } = useI18n();

    return (
      <div>
        <p>{question}</p>
        <ul>
          {items.map((item) => (
            <li key={item}>{item}</li>
          ))}
        </ul>
        <button onClick={onCancel} type="button">
          {t('ui.kit.cancel')}
        </button>
        <button onClick={onConfirm} type="button">
          {confirm}
        </button>
      </div>
    );
  },
  Dialog: ({ children, onClose, title }): ReactElement => {
    const { t } = useI18n();

    return (
      <section aria-label={title} role="dialog">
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
        {body.kind === 'confirm' ? (
          <div>
            <p>{body.question}</p>
            <button onClick={view.close} type="button">
              {t('ui.kit.cancel')}
            </button>
            <button onClick={body.answer} type="button">
              {body.confirm}
            </button>
          </div>
        ) : null}
      </section>
    );
  },
  name: 'modern',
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
  Progress: ({ done, label, total }): ReactElement => (
    <progress aria-label={label} max={total ?? undefined} value={total === null ? undefined : done}>
      {label}
    </progress>
  ),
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
      {control.kind === 'toggle' ? (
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
