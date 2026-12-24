import { type KeyboardEvent, type ReactElement, type RefObject, useRef } from 'react';

import type { ViewerModel, ViewerTabModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { nextFocus } from '../../kit';
import { HexRows } from './hex-rows';
import { HtmlPage } from './html-page';
import { MarkdownPage } from './markdown-page';
import { oneLine } from './one-line';
import { Picture } from './picture';
import { Table } from './table';
import { TextRows } from './text-rows';
import { Tree } from './tree';
import { ViewerInfo } from './viewer-info';

type ContentProps = {
  readonly body: Exclude<ViewerModel['body'], RowsBody>;
  readonly facts: ViewerModel['facts'];
};

/** The modes that scroll by themselves, each in an element of its own. */
type RowsBody = Extract<
  ViewerModel['body'],
  { readonly kind: 'hex' | 'html' | 'markdown' | 'table' | 'text' | 'tree' }
>;

export const isOfRows = (body: ViewerModel['body']): body is RowsBody =>
  body.kind === 'hex' ||
  body.kind === 'html' ||
  body.kind === 'markdown' ||
  body.kind === 'table' ||
  body.kind === 'text' ||
  body.kind === 'tree';

type BodyProps = {
  readonly body: ViewerModel['body'];
  readonly bodyRef: RefObject<HTMLDivElement | null>;
  readonly facts: ViewerModel['facts'];
  /** The id of the part the tabs show. */
  readonly id: string;
  /** What names a body that is not a document of its own. */
  readonly named: { readonly 'aria-label': string } | { readonly 'aria-labelledby': string };
  readonly tabs: readonly ViewerTabModel[];
  /** Whether such a body takes the focus, to scroll by the keys. */
  readonly takesFocus: boolean;
};

/** Whether the modes have tabs: one alone has nothing to choose. */
export const hasTabs = (tabs: readonly ViewerTabModel[]): boolean => tabs.length > 1;

const tabId = (body: string, { mode }: ViewerTabModel): string => `${body}-${mode}`;

/** What the mode shows: the panel of its tab, where there are tabs. */
export function ViewerBody({ body, bodyRef, facts, id, named, tabs, takesFocus }: BodyProps): ReactElement {
  const selected = hasTabs(tabs) ? tabs.find((tab) => tab.selected) : undefined;

  return (
    <div
      className="mk-viewer-panel"
      id={id}
      {...(selected === undefined ? {} : { 'aria-labelledby': tabId(id, selected), role: 'tabpanel' })}
    >
      {isOfRows(body) ? (
        <div className="mk-viewer-text" key={body.kind}>
          <Rows body={body} />
        </div>
      ) : (
        <div
          key="body"
          {...named}
          className="mk-viewer-body"
          ref={bodyRef}
          role="document"
          // eslint-disable-next-line jsx-a11y-x/no-noninteractive-tabindex -- the body scrolls by the keys, so it takes the focus
          tabIndex={takesFocus ? 0 : undefined}
        >
          <Content body={body} facts={facts} />
        </div>
      )}
    </div>
  );
}

/** The notes of the file, said as they come; a stop of Tab where `takesFocus`, so that the keys can scroll them. */
export function ViewerNotes({
  notes,
  takesFocus,
}: {
  readonly notes: ViewerModel['notes'];
  readonly takesFocus: boolean;
}): ReactElement {
  const { t } = useI18n();

  return (
    <div
      aria-label={t('ui.viewer.notes')}
      className="mk-viewer-notes"
      role="status"
      tabIndex={takesFocus && notes.length > 0 ? 0 : undefined}
    >
      {notes.map((note) => (
        <p key={note}>{oneLine(note)}</p>
      ))}
    </div>
  );
}

/** The tabs of the modes: the arrows go through them and show the one reached; one of them is in the tab order. */
export function ViewerTabs({
  body,
  tabs,
}: {
  readonly body: string;
  readonly tabs: readonly ViewerTabModel[];
}): ReactElement {
  const { t } = useI18n();
  const listRef = useRef<HTMLDivElement>(null);

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number): void => {
    if ((event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') || event.altKey || event.metaKey) {
      return;
    }
    const to = nextFocus(tabs.length, index, event.key === 'ArrowLeft');

    event.preventDefault();
    listRef.current?.querySelectorAll<HTMLElement>('[role="tab"]')[to]?.focus();
    tabs[to]?.select();
  };

  return (
    <div aria-label={t('ui.viewer.modes')} className="mk-viewer-tabs" ref={listRef} role="tablist">
      {tabs.map((tab, index) => (
        <button
          aria-controls={body}
          aria-selected={tab.selected}
          className="mk-viewer-tab"
          id={tabId(body, tab)}
          key={tab.mode}
          onClick={tab.select}
          onKeyDown={(event) => {
            onKeyDown(event, index);
          }}
          role="tab"
          tabIndex={tab.selected ? 0 : -1}
          type="button"
        >
          {tab.label}
        </button>
      ))}
    </div>
  );
}

function Content({ body, facts }: ContentProps): ReactElement {
  const { t } = useI18n();

  switch (body.kind) {
    case 'failed': {
      return (
        <>
          <p className="mk-viewer-failed" role="alert">
            {body.reason}
          </p>
          <ViewerInfo facts={facts} preview={null} quickLook={null} />
        </>
      );
    }
    case 'image': {
      return <Picture model={body.picture} />;
    }
    case 'info': {
      return <ViewerInfo facts={facts} preview={body.preview} quickLook={body.quickLook} />;
    }
    case 'opening': {
      return <p className="mk-viewer-opening">{t('ui.viewer.opening')}</p>;
    }
  }
}

function Rows({ body }: { readonly body: RowsBody }): ReactElement {
  switch (body.kind) {
    case 'hex': {
      return <HexRows model={body.rows} />;
    }
    case 'html': {
      return <HtmlPage model={body.page} />;
    }
    case 'markdown': {
      return <MarkdownPage model={body.document} />;
    }
    case 'table': {
      return <Table model={body.table} />;
    }
    case 'text': {
      return <TextRows model={body.rows} />;
    }
    case 'tree': {
      return <Tree model={body.tree} />;
    }
  }
}
