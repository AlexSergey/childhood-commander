import { type ReactElement, useId, useLayoutEffect, useRef } from 'react';

import type { ViewerProps } from '../../kit';

import { useI18n } from '../../i18n';
import { stopMenu } from '../../kit';
import { hasTabs, ViewerBody, ViewerNotes, ViewerTabs } from './viewer-body';

/**
 * The quick view of one file: the tabs of its modes, its notes and what the mode shows. The keyboard stays the panel's:
 * nothing of it takes the focus, and a press in it does nothing but what it is on.
 */
export function QuickViewer({ model: { body, facts, name, notes, tabs, viewer } }: ViewerProps): ReactElement {
  const { t } = useI18n();
  const bodyRef = useRef<HTMLDivElement>(null);
  const bodyId = useId();
  const label =
    name === '' ? t('ui.viewer.quick-empty') : t('ui.viewer.quick', { name: { kind: 'text', value: name } });

  // Another file starts at its top.
  useLayoutEffect(() => {
    if (bodyRef.current !== null) {
      bodyRef.current.scrollTop = 0;
    }
  }, [viewer]);

  return (
    // eslint-disable-next-line jsx-a11y-x/no-noninteractive-element-interactions -- the press only keeps the focus where it is
    <section
      aria-label={label}
      className="mk-viewer mk-quick"
      data-quick-view=""
      onContextMenu={stopMenu}
      onMouseDown={(event) => {
        event.preventDefault();
      }}
    >
      {/* Kept without tabs too: a file still being read has one mode, and the body would jump. */}
      <header className="mk-viewer-header">{hasTabs(tabs) ? <ViewerTabs body={bodyId} tabs={tabs} /> : null}</header>
      <ViewerNotes notes={notes} takesFocus={false} />
      <ViewerBody
        body={body}
        bodyRef={bodyRef}
        facts={facts}
        id={bodyId}
        named={{ 'aria-label': label }}
        tabs={tabs}
        takesFocus={false}
      />
    </section>
  );
}
