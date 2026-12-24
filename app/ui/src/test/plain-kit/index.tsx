import { Fragment, type ReactElement, useEffect, useId, useRef } from 'react';

import type { ThemeKit, ViewerProps } from '../../kit';
import type {
  BreakdownModel,
  FieldModel,
  ItemModel,
  PaletteModel,
  PickerModel,
  QuestionBodyModel,
  QuestionModel,
  SettingRowModel,
  TableModel,
  TextFootModel,
  TextPart,
  TreeModel,
  ZoneTabModel,
} from '../../logic/models';

import { useI18n } from '../../i18n';
import { noteIds, stopMenu, useAnswerPress } from '../../kit';
import { PlainHtmlPage } from './html-page';
import { PlainMarkdownPage } from './markdown-page';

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
  AgentLog: ({ folded, lines, onToggle }): ReactElement => {
    const { t } = useI18n();

    return (
      <section>
        <button aria-expanded={!folded} onClick={onToggle} type="button">
          {t('ui.agent.log')}
        </button>
        {folded ? null : (
          <ol>
            {lines.map((line) => (
              <li key={line.number}>{`${line.number} ${line.tool} ${line.details} ${line.outcome}`}</li>
            ))}
          </ol>
        )}
      </section>
    );
  },
  AgentMark: ({ onDisconnect }): ReactElement => {
    const { t } = useI18n();

    return (
      <p role="status">
        {t('ui.agent.mark')}
        <button onClick={onDisconnect} type="button">
          {t('ui.agent.disconnect')}
        </button>
      </p>
    );
  },
  Breakdown: ({ model }): ReactElement => <PlainBreakdown model={model} />,
  ButtonBar: ({ model }): ReactElement => {
    return (
      <div aria-label={model.label} role="toolbar">
        {model.buttons.map((button) => (
          <button
            aria-disabled={button.enabled ? undefined : true}
            key={button.id}
            onClick={button.run}
            title={button.title}
            type="button"
          >
            {button.label}
          </button>
        ))}
        {model.arranging ? <p>{model.arrangeHint}</p> : null}
        <button onClick={model.arranging ? model.stopArranging : model.startArranging} type="button">
          {model.arranging ? model.doneLabel : model.arrangeLabel}
        </button>
      </div>
    );
  },
  CommandsEditor: ({ model }): ReactElement => {
    const { t } = useI18n();
    const { draft } = model;

    return (
      <div>
        {model.problem === null ? null : <p role="alert">{model.problem}</p>}
        {model.commands.length === 0 ? <p>{t('ui.commands.none')}</p> : null}
        <ul>
          {model.commands.map((command) => (
            <li key={command.id}>
              <span>{command.name}</span>
              <span>{command.program}</span>
              {command.group === null ? null : (
                <span>{t('ui.commands.group.shown', { group: { kind: 'text', value: command.group } })}</span>
              )}
              <button onClick={command.edit} type="button">
                {t('ui.commands.edit')}
              </button>
              <button disabled={command.moveUp === null} onClick={command.moveUp ?? undefined} type="button">
                {t('ui.commands.up')}
              </button>
              <button disabled={command.moveDown === null} onClick={command.moveDown ?? undefined} type="button">
                {t('ui.commands.down')}
              </button>
              <button onClick={command.remove} type="button">
                {t('ui.commands.remove')}
              </button>
            </li>
          ))}
        </ul>
        <button onClick={model.create} type="button">
          {t('ui.commands.new')}
        </button>
        {draft === null ? null : (
          <form
            onSubmit={(event) => {
              event.preventDefault();
              draft.save();
            }}
          >
            <label>
              {t('ui.commands.name')}
              <input
                aria-invalid={draft.name.problem === null ? undefined : true}
                onChange={(event) => {
                  draft.name.change(event.target.value);
                }}
                value={draft.name.value}
              />
            </label>
            {draft.name.problem === null ? null : <p>{draft.name.problem}</p>}
            <label>
              {t('ui.commands.program')}
              <input
                aria-invalid={draft.program.problem === null ? undefined : true}
                onChange={(event) => {
                  draft.program.change(event.target.value);
                }}
                value={draft.program.value}
              />
            </label>
            {draft.program.problem === null ? null : <p>{draft.program.problem}</p>}
            <p>{t('ui.commands.args-hint')}</p>
            {draft.argsProblem === null ? null : <p role="alert">{draft.argsProblem}</p>}
            <button onClick={draft.addText} type="button">
              {t('ui.commands.add-text')}
            </button>
            <button type="submit">{t('ui.commands.save')}</button>
            <button onClick={draft.cancel} type="button">
              {t('ui.commands.cancel')}
            </button>
          </form>
        )}
        {model.buttons.map((button) => (
          <form
            key={button.id ?? 'new'}
            onSubmit={(event) => {
              event.preventDefault();
              button.save();
            }}
          >
            <label>
              {t('ui.buttons.label')}
              <input
                onChange={(event) => {
                  button.setLabel(event.target.value);
                }}
                value={button.label}
              />
            </label>
            <label>
              {t('ui.buttons.symbol')}
              <select
                onChange={(event) => {
                  button.setSymbol(
                    button.symbols.find((choice) => choice.symbol === event.target.value)?.symbol ?? null,
                  );
                }}
                value={button.symbol ?? ''}
              >
                <option value="">{t('ui.buttons.symbol.none')}</option>
                {button.symbols.map((choice) => (
                  <option key={choice.symbol} value={choice.symbol}>
                    {choice.label}
                  </option>
                ))}
              </select>
            </label>
            <label>
              {t('ui.buttons.runs')}
              <select
                onChange={(event) => {
                  button.setRuns(event.target.value);
                }}
                value={button.runs}
              >
                {button.runnable.map((line) => (
                  <option key={line.key} value={line.key}>
                    {line.title}
                  </option>
                ))}
              </select>
            </label>
            {button.problems.runs === undefined ? null : <p role="alert">{button.problems.runs}</p>}
            <button type="submit">{t('ui.commands.save')}</button>
            <button disabled={button.id === null} onClick={button.remove} type="button">
              {t('ui.commands.remove')}
            </button>
            <button disabled={button.id === null} onClick={button.up} type="button">
              {t('ui.commands.up')}
            </button>
            <button disabled={button.id === null} onClick={button.down} type="button">
              {t('ui.commands.down')}
            </button>
          </form>
        ))}
        <button onClick={model.newButton} type="button">
          {t('ui.buttons.new')}
        </button>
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
  EntryRow: ({ entry, onMenu, onOpen, onPoint, position, setSize }): ReactElement => (
    // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the keys are the keymap's job
    <li
      aria-posinset={position}
      aria-selected={entry.atCursor}
      aria-setsize={setSize}
      data-hidden={entry.hidden ? '' : undefined}
      onClick={onPoint}
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
        onMenu({ x: event.clientX, y: event.clientY });
      }}
      onDoubleClick={onOpen}
      role="option"
    >
      <span>{entry.name}</span>
      <span>{entry.size}</span>
    </li>
  ),
  FilterBar: ({ model }): ReactElement => (
    <div>
      <input
        aria-label={model.fieldLabel}
        data-filter-field=""
        onChange={(event) => {
          model.setText(event.target.value);
        }}
        onKeyDown={(event) => {
          model.onKeyDown(event.nativeEvent);
        }}
        type="search"
        value={model.text}
      />
      {model.mask === null ? null : (
        <button aria-label={`${model.clearLabel} ${model.mask}`} onClick={model.clearMask} type="button">
          {model.mask}
        </button>
      )}
      {model.leftOut === null ? null : <span>{model.leftOut}</span>}
      <button aria-label={model.clearLabel} onClick={model.clear} type="button" />
    </div>
  ),
  FindBar: ({ model }): ReactElement => {
    const { t } = useI18n();
    const fieldRef = useRef<HTMLInputElement>(null);
    const { onFocus } = model;

    useEffect(
      () =>
        onFocus(() => {
          fieldRef.current?.select();
          fieldRef.current?.focus();
        }),
      [onFocus],
    );

    return (
      <div aria-label={model.label} role="search">
        <input
          aria-label={model.label}
          data-find-field=""
          maxLength={1_024}
          onChange={(event) => {
            model.setText(event.target.value);
          }}
          onKeyDown={(event) => {
            model.onKeyDown(event.nativeEvent);
          }}
          ref={fieldRef}
          type="search"
          value={model.text}
        />
        {model.search === null ? null : (
          <>
            {model.search.switches.map(({ id, label, on, toggle }) => (
              <button aria-pressed={on} key={id} onClick={toggle} type="button">
                {label}
              </button>
            ))}
            <button onClick={model.search.previous} type="button">
              {t('ui.viewer.find.previous')}
            </button>
            <button onClick={model.search.next} type="button">
              {t('ui.viewer.find.next')}
            </button>
          </>
        )}
        <p aria-live={model.state?.isPassing === true ? 'off' : 'polite'} role="status">
          {model.state?.text}
        </p>
        <button onClick={model.close} type="button">
          {t('ui.viewer.find.close')}
        </button>
      </div>
    );
  },
  Frame: ({
    actionBar,
    agent,
    banner,
    buttonBar,
    left,
    notice,
    operation,
    question,
    right,
    settings,
    settingsButton,
    title,
    viewer,
    views,
  }): ReactElement => {
    const covered = settings !== null || viewer !== null;

    return (
      <div data-testid="kit-plain">
        {banner === null ? null : <p role="note">{banner}</p>}
        <div hidden={covered}>{actionBar}</div>
        <div hidden={covered}>{buttonBar}</div>
        <h1>{title}</h1>
        <button aria-pressed={settingsButton.pressed} onClick={settingsButton.press} type="button">
          {settingsButton.label}
        </button>
        {notice === null ? null : <p role="status">{notice}</p>}
        {operation}
        {settings}
        {settings === null ? viewer : null}
        <div hidden={covered}>{left}</div>
        <div hidden={covered}>{right}</div>
        {agent === null ? null : agent.mark}
        {agent === null ? null : agent.log}
        {views}
        {question}
      </div>
    );
  },
  HexRows: ({ model: { label, rows, said } }): ReactElement => (
    <>
      <div aria-label={label} role="document">
        {rows.map((row) => (
          <p key={row.offset}>
            <span aria-hidden="true">{row.offset.toString(16)}</span>
            {row.bytes.map((byte) => byte.toString(16).padStart(2, '0')).join(' ')} {row.text}
          </p>
        ))}
      </div>
      <p aria-live="polite">{said}</p>
    </>
  ),
  HtmlPage: PlainHtmlPage,
  KeyEditor: ({ model }): ReactElement => {
    const { t } = useI18n();

    return (
      <div>
        {model.notice === null ? null : <p role="status">{model.notice}</p>}
        <input
          aria-label={t('ui.keys.search')}
          onChange={(event) => {
            model.search(event.target.value);
          }}
          type="search"
          value={model.query}
        />
        <ul>
          {model.rows.map((row, index) => (
            <li key={row.id}>
              {row.context === model.rows[index - 1]?.context ? null : <h2>{t(`ui.keys.context.${row.context}`)}</h2>}
              <PlainMarked parts={row.title} />
              <PlainMarked parts={row.description} />
              {row.changed ? <span>{t('ui.keys.changed')}</span> : null}
              {row.chords.length === 0 ? <span>{t('ui.keys.none')}</span> : null}
              {row.chords.map((chord) => (
                <span key={chord.label}>
                  <kbd>{chord.label}</kbd>
                  <button aria-label={chord.removeLabel} onClick={chord.remove} type="button" />
                  {chord.warning === null ? null : <span>{chord.warning}</span>}
                </span>
              ))}
              <button onClick={row.record} type="button">
                {row.recording ? t('ui.keys.recording') : t('ui.keys.record')}
              </button>
              {row.problem === null ? null : <p role="alert">{row.problem}</p>}
            </li>
          ))}
        </ul>
        {model.dropped.length === 0 ? null : (
          <ul>
            {model.dropped.map((sentence) => (
              <li key={sentence}>{sentence}</li>
            ))}
          </ul>
        )}
        <button onClick={model.reset} type="button">
          {t('ui.keys.reset')}
        </button>
      </div>
    );
  },
  MarkdownPage: PlainMarkdownPage,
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
  Palette: ({ model }): ReactElement => <PlainPalette model={model} />,
  Panel: ({ cover, filterBar, panel, quickSearch, zoneTabs }): ReactElement => {
    const { t } = useI18n();

    return (
      <>
        {/* eslint-disable-next-line jsx-a11y-x/click-events-have-key-events, jsx-a11y-x/no-noninteractive-element-interactions -- a click activates the panel; keys are the keymap's job */}
        <section
          aria-label={t(panel.id === 'left' ? 'ui.kit.panel-left' : 'ui.kit.panel-right')}
          data-covered={cover === null ? undefined : ''}
          data-panel={panel.id}
          inert={cover !== null}
          onClick={panel.activate}
          onContextMenu={(event) => {
            event.preventDefault();
            panel.contextMenu(null, { x: event.clientX, y: event.clientY });
          }}
          style={cover === null ? undefined : { visibility: 'hidden' }}
        >
          {zoneTabs}
          <p aria-label={t('ui.kit.path')}>
            {panel.path.map((segment, index) => (
              <button
                // eslint-disable-next-line @eslint-react/no-array-index-key -- a path may repeat a name
                key={`${index}-${segment.name}`}
                onClick={segment.open}
                title={panel.stale && index === panel.path.length - 1 ? t('ui.panel.list-again') : undefined}
                type="button"
              >
                {segment.name}
              </button>
            ))}
          </p>
          {filterBar}
          {panel.breakdown === null && panel.picker === null ? (
            <div aria-label={t('ui.kit.columns')} role="table">
              <div role="row">
                {panel.columns.map((column) => (
                  <span aria-sort={column.sorted ?? undefined} key={column.id} role="columnheader">
                    <button
                      onClick={column.sort}
                      onMouseDown={(event) => {
                        event.preventDefault();
                      }}
                      type="button"
                    >
                      {column.label}
                    </button>
                  </span>
                ))}
              </div>
            </div>
          ) : null}
          {panel.breakdown === null && panel.picker === null ? (
            <ul aria-label={t('ui.kit.entries')} role="listbox">
              {Array.from({ length: panel.total }, (_, index) => {
                const entry = panel.rowAt(index);

                return entry === null ? null : (
                  <plainKit.EntryRow
                    entry={entry}
                    key={entry.id}
                    onMenu={(point) => {
                      panel.contextMenu(entry.id, point);
                    }}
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
          ) : panel.breakdown === null ? (
            panel.picker === null ? null : (
              <plainKit.Picker model={panel.picker} />
            )
          ) : (
            <plainKit.Breakdown model={panel.breakdown} />
          )}
          <plainKit.StatusBar stale={panel.stale} text={panel.status} />
          {quickSearch}
        </section>
        {cover}
      </>
    );
  },
  Picker: ({ model }): ReactElement => <PlainPicker model={model} />,
  Picture: ({ model }): ReactElement => {
    const { t } = useI18n();

    return model.failed ? (
      <p role="alert">{t('ui.viewer.picture-failed')}</p>
    ) : (
      <div onContextMenu={stopMenu} ref={model.onArea}>
        <img
          alt={model.label}
          key={model.address}
          onError={model.onFailed}
          onLoad={(event) => {
            model.onLoaded(event.currentTarget);
          }}
          ref={model.onImage}
          src={model.address}
        />
        <p role="status">{model.reading ? t('ui.viewer.opening') : null}</p>
      </div>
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
  QuickSearch: ({ model }): ReactElement => (
    <p aria-label={model.label} role="status">
      {model.text}
      {model.notFound === null ? null : ` ${model.notFound}`}
    </p>
  ),
  SettingsScreen: ({ editor, model }): ReactElement => {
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
            {editor}
          </div>
        )}
      </section>
    );
  },
  StatusBar: ({ stale, text }): ReactElement => {
    const { t } = useI18n();

    return (
      <p>
        <span aria-live="polite">{stale ? <strong>{t('ui.panel.not-current')}</strong> : null}</span> {text}
      </p>
    );
  },
  Table: ({ model }): ReactElement => <PlainTable model={model} />,
  TextRows: ({ model: { foot, label, rows } }): ReactElement => (
    <>
      <div aria-label={label} role="document">
        {rows.map((row) => (
          <p key={row.offset}>
            <span aria-hidden="true">{row.line}</span>
            {row.text}
          </p>
        ))}
      </div>
      <PlainEncoding encoding={foot.encoding} />
      <p>{foot.endings}</p>
      <p aria-live="polite">{foot.said}</p>
    </>
  ),
  Tree: ({ model }): ReactElement => <PlainTree model={model} />,
  Viewer: ({ model }): ReactElement =>
    model.quick ? <PlainQuickViewer model={model} /> : <PlainViewer model={model} />,
  ViewerInfo: ({ facts, preview, quickLook }): ReactElement => (
    <>
      <dl>
        {facts.map((fact) => (
          <div key={fact.label}>
            <dt>{fact.label}</dt>
            <dd>{fact.value}</dd>
          </div>
        ))}
      </dl>
      {quickLook === null ? null : <PlainQuickLook open={quickLook} />}
      {preview === null ? null : <img alt="" src={preview} />}
    </>
  ),
  ZoneTabs: ({ addLabel, favourites, favouritesReadOnly, freeSpace, onAdd, tabs }): ReactElement => {
    const { t } = useI18n();

    return (
      <>
        <div aria-label={t('ui.kit.zones')} role="tablist">
          {tabs.map((tab) => (
            <PlainTab key={tab.id} tab={tab} />
          ))}
          {favourites.map((tab) => (
            <button
              aria-current={tab.current ? 'true' : undefined}
              aria-disabled={tab.available ? undefined : true}
              aria-selected={false}
              data-favourite={tab.id}
              key={tab.id}
              onClick={(event) => {
                tab.open({ x: event.clientX, y: event.clientY });
              }}
              onContextMenu={(event) => {
                event.preventDefault();
                event.stopPropagation();
                tab.menu({ x: event.clientX, y: event.clientY });
              }}
              role="tab"
              type="button"
            >
              {tab.name}
            </button>
          ))}
          {freeSpace === null ? null : <span>{freeSpace}</span>}
        </div>
        <button aria-label={addLabel} disabled={favouritesReadOnly} onClick={onAdd} type="button" />
      </>
    );
  },
} satisfies ThemeKit;

function PlainBody({
  body,
  notesId,
}: {
  readonly body: QuestionBodyModel;
  readonly notesId: string;
}): null | ReactElement {
  const { t } = useI18n();

  switch (body.kind) {
    case 'address':
    case 'form': {
      return null;
    }
    case 'conflict': {
      return (
        <ul>
          <PlainItem heading={t('ui.question.existing')} item={body.existing} />
          <PlainItem heading={t('ui.question.incoming')} item={body.incoming} />
        </ul>
      );
    }
    case 'delete': {
      return (
        <>
          <PlainNames more={body.more} names={body.names} />
          <PlainNotes ids={noteIds(body, notesId)} notes={body.notes} />
        </>
      );
    }
    case 'error': {
      return (
        <>
          <PlainNames more={null} names={[body.item]} />
          <p>{body.reason}</p>
        </>
      );
    }
    case 'notes': {
      return <PlainNotes ids={noteIds(body, notesId)} notes={body.notes} />;
    }
    case 'program': {
      return (
        <>
          <p>{t('ui.question.program')}</p>
          <p>{body.program}</p>
          <p>{t('ui.question.arguments')}</p>
          <PlainNames more={null} names={body.args.map((arg) => arg.text)} />
          <p>{t('ui.question.folder')}</p>
          <p>{body.folder}</p>
          <p>{body.note}</p>
        </>
      );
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
          <PlainNotes ids={noteIds(body, notesId)} notes={body.notes} />
        </>
      );
    }
  }
}

function PlainBreakdown({ model }: { readonly model: BreakdownModel }): ReactElement {
  const { t } = useI18n();
  const listRef = useRef<HTMLUListElement>(null);

  useEffect(() => {
    listRef.current?.focus();
  }, [model.focusKey]);

  return (
    <section aria-label={t('ui.kit.breakdown')}>
      <h2>{model.title}</h2>
      <p>{model.total}</p>
      {model.back === null ? null : (
        <button onClick={model.back} type="button">
          {t('ui.breakdown.back')}
        </button>
      )}
      <button onClick={model.close} type="button">
        {t('ui.breakdown.close')}
      </button>
      {model.note === null ? null : <p>{model.note}</p>}
      <ul aria-label={model.title} ref={listRef} role="listbox" tabIndex={0}>
        {model.lines.map((line) => (
          // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the model has the keys
          <li
            aria-selected={line.highlighted}
            key={line.line}
            onClick={line.press}
            onDoubleClick={line.open ?? undefined}
            role="option"
          >
            {line.name} <span>{line.size}</span> <span>{line.share}</span>
          </li>
        ))}
      </ul>
      {model.others === null ? null : (
        <p>
          {model.others.name} <span>{model.others.size}</span> <span>{model.others.share}</span>
        </p>
      )}
    </section>
  );
}

function PlainField({ disabled, field }: { readonly disabled: boolean; readonly field: FieldModel }): ReactElement {
  const { t } = useI18n();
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
        <>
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
          {field.kind === 'text' && field.completions.length > 0 ? (
            <ul aria-label={t('ui.question.completions')}>
              {field.completions.map((text) => (
                <li key={text}>
                  <button
                    disabled={disabled}
                    onClick={() => {
                      change(text);
                    }}
                    type="button"
                  >
                    {text}
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
          {field.kind === 'text' && field.suggestions.length > 0 ? (
            <ul aria-label={t('ui.question.suggestions')}>
              {field.suggestions.map((text) => (
                <li key={text}>
                  <button
                    disabled={disabled}
                    onClick={() => {
                      change(text);
                    }}
                    type="button"
                  >
                    {text}
                  </button>
                </li>
              ))}
            </ul>
          ) : null}
        </>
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

function PlainNotes({
  ids,
  notes,
}: {
  readonly ids: readonly string[];
  readonly notes: readonly string[];
}): ReactElement {
  return (
    <>
      {notes.map((note, index) => (
        // eslint-disable-next-line @eslint-react/no-array-index-key -- notes may repeat
        <p id={ids[index]} key={`${index}-${note}`}>
          {note}
        </p>
      ))}
    </>
  );
}

function PlainPalette({ model }: { readonly model: PaletteModel }): ReactElement {
  const listId = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const active = model.lines.findIndex((line) => line.highlighted);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  return (
    // eslint-disable-next-line jsx-a11y-x/no-noninteractive-element-interactions -- the palette takes its own keys
    <section
      aria-label={model.placeholder}
      onKeyDown={(event) => {
        model.onKeyDown(event.nativeEvent);
      }}
      role="dialog"
    >
      <input
        aria-activedescendant={active < 0 ? undefined : `${listId}-${active}`}
        aria-controls={model.lines.length === 0 ? undefined : listId}
        aria-expanded={model.lines.length > 0}
        onChange={(event) => {
          model.setQuery(event.target.value);
        }}
        placeholder={model.placeholder}
        ref={inputRef}
        role="combobox"
        type="text"
        value={model.query}
      />
      {model.lines.length === 0 ? null : (
        <ul aria-label={model.placeholder} id={listId} role="listbox">
          {model.lines.map((line, index) => (
            // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the field has the keys
            <li
              aria-disabled={!line.enabled}
              aria-selected={line.highlighted}
              id={`${listId}-${index}`}
              key={line.key}
              onClick={line.choose}
              role="option"
            >
              <PlainMarked parts={line.title} /> <span>{line.place.join(' › ')}</span> <kbd>{line.chord}</kbd>
            </li>
          ))}
        </ul>
      )}
      {model.empty === null ? null : <p role="status">{model.empty}</p>}
    </section>
  );
}

function PlainPicker({ model }: { readonly model: PickerModel }): ReactElement {
  return (
    <section aria-label={model.title}>
      <h2>{model.title}</h2>
      <p>{model.typed === '' ? model.placeholder : model.typed}</p>
      <ul aria-label={model.title} role="listbox">
        {model.rows.map((row) => (
          // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events -- the model has the keys
          <li
            aria-disabled={row.state === 'here' ? undefined : true}
            aria-selected={row.highlighted}
            key={row.id}
            onClick={() => {
              model.pick(row.id);
            }}
            onContextMenu={(event) => {
              event.preventDefault();
              model.edits?.menu(row.id, { x: event.clientX, y: event.clientY });
            }}
            role="option"
          >
            {row.letter} {row.label} {row.detail} {row.stateText}
          </li>
        ))}
      </ul>
      {model.empty === null ? null : <p>{model.empty}</p>}
      {model.edits === null ? null : <p>{model.edits.hint}</p>}
    </section>
  );
}

function PlainQuestion({ question }: { readonly question: QuestionModel }): ReactElement {
  const { danger, forAll, message, pending } = question;
  const messageId = useId();
  const dangerId = useId();
  const notesId = useId();
  const pressOf = useAnswerPress(question);
  const described = [
    ...(message === null ? [] : [messageId]),
    ...noteIds(question.body, notesId),
    ...(danger === null ? [] : [dangerId]),
  ];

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
      {message === null ? null : (
        <p dir={question.body.kind === 'address' ? 'ltr' : undefined} id={messageId}>
          {message}
        </p>
      )}
      <PlainBody body={question.body} notesId={notesId} />
      {question.fields.map((field) => (
        <PlainField disabled={pending} field={field} key={field.id} />
      ))}
      {danger === null ? null : <p id={dangerId}>{danger}</p>}
      {question.answers.map((answer) => (
        <button
          aria-keyshortcuts={answer.letter ?? undefined}
          disabled={pending}
          key={answer.key}
          type="button"
          {...pressOf(answer)}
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
      ) : control.kind === 'number' ? (
        <input
          aria-label={label}
          disabled={control.disabled}
          max={control.max}
          min={control.min}
          onChange={(event) => {
            void control.set(event.target.valueAsNumber);
          }}
          type="number"
          value={control.value}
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

function PlainTab({ tab }: { readonly tab: ZoneTabModel }): ReactElement {
  const { t } = useI18n();
  const noticeId = useId();
  const { notice, volume } = tab;
  const said = [volume?.what ?? null, volume?.readOnly === true ? t('ui.zone.read-only') : null, notice]
    .filter((line) => line !== null)
    .join(' ');

  return (
    <>
      <button
        aria-describedby={said === '' ? undefined : noticeId}
        aria-label={tab.parts === null ? undefined : tab.name}
        aria-selected={tab.current}
        data-zone={tab.id}
        onClick={tab.open}
        onContextMenu={(event) => {
          event.preventDefault();
          event.stopPropagation();
          tab.menu({ x: event.clientX, y: event.clientY });
        }}
        role="tab"
        type="button"
      >
        {tab.parts === null ? (
          tab.name
        ) : (
          <>
            <span>{tab.parts.device}</span> <span>{tab.parts.storage}</span>
          </>
        )}
        {notice === null || volume?.mounted === false ? null : <span aria-hidden="true">!</span>}
      </button>
      {tab.eject === null ? null : (
        <button aria-hidden="true" onClick={tab.eject.run} tabIndex={-1} title={tab.eject.label} type="button">
          {tab.eject.label}
        </button>
      )}
      {said === '' ? null : <span id={noticeId}>{said}</span>}
    </>
  );
}

// It draws the first rows, and says that they are seen.
const PLAIN_ROWS = 10;

function PlainEncoding({ encoding }: { readonly encoding: TextFootModel['encoding'] }): ReactElement {
  const { choose, label, options, value } = encoding;

  if (choose === null) {
    return (
      <p>
        {label} {options.find((option) => option.value === value)?.label}
      </p>
    );
  }

  return (
    <select
      aria-label={label}
      onChange={(event) => {
        choose(event.target.value);
      }}
      value={value}
    >
      {options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

function PlainQuickLook({ open }: { readonly open: () => void }): ReactElement {
  const { t } = useI18n();

  return (
    <button
      onClick={open}
      onKeyDown={(event) => {
        if (event.repeat) {
          event.preventDefault();
        }
      }}
      type="button"
    >
      {t('ui.viewer.quick-look')}
    </button>
  );
}

function PlainQuickViewer({ model }: ViewerProps): ReactElement {
  const { t } = useI18n();
  const { name, tabs } = model;

  return (
    // eslint-disable-next-line jsx-a11y-x/no-noninteractive-element-interactions -- the press only keeps the focus where it is
    <section
      aria-label={
        name === '' ? t('ui.viewer.quick-empty') : t('ui.viewer.quick', { name: { kind: 'text', value: name } })
      }
      data-quick-view=""
      onMouseDown={(event) => {
        event.preventDefault();
      }}
    >
      <PlainTabs tabs={tabs} />
      <PlainViewerBody model={model} />
    </section>
  );
}

function PlainTable({ model }: { readonly model: TableModel }): ReactElement {
  const { t } = useI18n();
  const { all, columns, cursor, label, point, rowAt, said, showRows, total } = model;
  const count = Math.min(total, PLAIN_ROWS);
  const places = [...columns.keys()];

  useEffect(() => {
    showRows(0, count);
  }, [count, showRows]);

  return (
    <>
      <table aria-label={label} aria-rowcount={total + 1} role="grid">
        <thead>
          <tr>
            <th>{t('ui.viewer.table.row')}</th>
            {places.map((column) => (
              <th aria-sort={columns[column]?.sort ?? undefined} key={column}>
                <button onClick={columns[column]?.sortBy} type="button">
                  {columns[column]?.name}
                </button>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {Array.from({ length: count }, (_, at) => (
            <tr aria-selected={all || (cursor?.at === at && cursor.column === null)} key={at}>
              <th
                onClick={() => {
                  point(at, null);
                }}
                scope="row"
              >
                {rowAt(at)?.number}
              </th>
              {places.map((column) => (
                <td
                  aria-selected={all || (cursor?.at === at && cursor.column === column)}
                  key={column}
                  onClick={() => {
                    point(at, column);
                  }}
                  role="gridcell"
                >
                  {rowAt(at)?.cells[column]}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      <p aria-live="polite">{said}</p>
    </>
  );
}

function PlainTabs({ tabs }: { readonly tabs: ViewerProps['model']['tabs'] }): ReactElement {
  return (
    <>
      {tabs.map((tab) => (
        <button aria-selected={tab.selected} key={tab.mode} onClick={tab.select} role="tab" type="button">
          {tab.label}
        </button>
      ))}
    </>
  );
}

function PlainTree({ model }: { readonly model: TreeModel }): ReactElement {
  const { t } = useI18n();
  const { all, cursor, label, point, rowAt, said, showRows, total } = model;
  const count = Math.min(total, PLAIN_ROWS);

  useEffect(() => {
    showRows(0, count);
  }, [count, showRows]);

  return (
    <>
      <div aria-label={label} role="tree" tabIndex={0}>
        {Array.from({ length: count }, (_, at) => {
          const row = rowAt(at);
          const toggle = row?.toggle ?? null;

          return (
            <div
              aria-expanded={toggle === null ? undefined : row?.open}
              aria-level={(row?.depth ?? 0) + 1}
              aria-selected={all || cursor === at}
              key={at}
              onMouseDown={() => {
                point(at);
              }}
              role="treeitem"
              tabIndex={-1}
            >
              {toggle === null ? null : (
                <span
                  aria-hidden="true"
                  onMouseDown={(event) => {
                    event.stopPropagation();
                    toggle();
                  }}
                  title={t(row?.open === true ? 'ui.viewer.collapse' : 'ui.viewer.expand')}
                />
              )}
              {typeof row?.name === 'string' ? `${row.name}${row.value === '' ? '' : row.joint}` : null}
              {row?.value}
            </div>
          );
        })}
      </div>
      <p aria-live="polite">{said}</p>
    </>
  );
}

function PlainViewer({ model }: ViewerProps): ReactElement {
  const { t } = useI18n();

  return (
    <section aria-label={t('ui.viewer.label')}>
      {model.back === null ? null : (
        <button onClick={model.back} type="button">
          {t('ui.viewer.back')}
        </button>
      )}
      <h2>{model.name}</h2>
      {model.place === null ? null : (
        <p role="status">
          {model.place.at} {model.place.marked}
        </p>
      )}
      {model.slideshow === null ? null : (
        <button onClick={model.slideshow.stop} type="button">
          {t('ui.viewer.slideshow-stop')}
        </button>
      )}
      <PlainTabs tabs={model.tabs} />
      <button aria-label={t('ui.viewer.close')} onClick={model.close} type="button" />
      <PlainViewerBody model={model} />
      <p aria-live="polite">{model.said}</p>
    </section>
  );
}

function PlainViewerBody({ model }: ViewerProps): ReactElement {
  const { t } = useI18n();

  return (
    <>
      {model.notes.map((note) => (
        <p key={note}>{note}</p>
      ))}
      {model.body.kind === 'failed' ? <p role="alert">{model.body.reason}</p> : null}
      {model.body.kind === 'image' ? <plainKit.Picture model={model.body.picture} /> : null}
      {model.find === null ? null : <plainKit.FindBar model={model.find} />}
      {model.body.kind === 'hex' ? <plainKit.HexRows model={model.body.rows} /> : null}
      {model.body.kind === 'html' ? <plainKit.HtmlPage model={model.body.page} /> : null}
      {model.body.kind === 'markdown' ? <plainKit.MarkdownPage model={model.body.document} /> : null}
      {model.body.kind === 'table' ? <plainKit.Table model={model.body.table} /> : null}
      {model.body.kind === 'tree' ? <plainKit.Tree model={model.body.tree} /> : null}
      {model.body.kind === 'text' ? <plainKit.TextRows model={model.body.rows} /> : null}
      {model.body.kind === 'opening' ? <p>{t('ui.viewer.opening')}</p> : null}
      {model.body.kind === 'failed' ? (
        <plainKit.ViewerInfo facts={model.facts} preview={null} quickLook={null} />
      ) : null}
      {model.body.kind === 'info' ? (
        <plainKit.ViewerInfo facts={model.facts} preview={model.body.preview} quickLook={model.body.quickLook} />
      ) : null}
    </>
  );
}
