import type { ReactElement } from 'react';

import type { ThemeKit } from '../../kit';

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
  Frame: ({ actionBar, left, notice, operation, right, settings, settingsButton, title, views }): ReactElement => (
    <div data-testid="kit-plain">
      {actionBar}
      <h1>{title}</h1>
      <button onClick={settingsButton.open} type="button">
        {settingsButton.label}
      </button>
      {notice === null ? null : <p role="status">{notice}</p>}
      {operation}
      <div>{left}</div>
      <div>{right}</div>
      {views}
      {settings}
    </div>
  ),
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
  SettingsSheet: ({ onClose, rows, title }): ReactElement => {
    const { t } = useI18n();

    return (
      <dialog aria-label={title} open>
        <button onClick={onClose} type="button">
          {t('ui.kit.close')}
        </button>
        {rows.map((row) => (
          <div aria-label={row.label} key={row.key} role="group">
            <span>{row.label}</span>
            {row.control.kind === 'toggle' ? (
              <input
                aria-label={row.label}
                checked={row.control.value}
                onChange={(event) => {
                  if (row.control.kind === 'toggle') {
                    row.control.set(event.target.checked);
                  }
                }}
                type="checkbox"
              />
            ) : (
              row.control.options.map((option) => (
                <label key={option.value}>
                  <input
                    checked={option.value === row.control.value}
                    name={row.key}
                    onChange={() => {
                      if (row.control.kind === 'choice') {
                        row.control.choose(option.value);
                      }
                    }}
                    type="radio"
                  />
                  {option.label}
                </label>
              ))
            )}
            {row.problem === null ? null : <p>{row.problem}</p>}
          </div>
        ))}
      </dialog>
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
