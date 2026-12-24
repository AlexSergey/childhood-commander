import { type ReactElement, useCallback, useEffect, useId, useLayoutEffect, useRef } from 'react';

import type { ViewerProps } from '../../kit';

import { useI18n } from '../../i18n';
import { nextFocus } from '../../kit';
import { FindBar } from './find-bar';
import { Icon } from './icons';
import { oneLine } from './one-line';
import { QuickViewer } from './quick-viewer';
import { hasTabs, isOfRows, ViewerBody, ViewerNotes, ViewerTabs } from './viewer-body';

/** What Tab goes through inside the viewer. */
const FOCUSABLE = 'button:not([tabindex="-1"]), iframe, input:not(:disabled), select, summary, [tabindex="0"]';

// How much of a long name's end is kept whole, in characters as they are seen.
const NAME_TAIL = 12;

/**
 * A name on one line, its line breaks drawn as spaces: a head that may be cut with an ellipsis and a tail kept whole,
 * so that it is cut in the middle.
 */
const cutName = (name: string): { readonly head: string; readonly tail: string } => {
  const characters = Array.from(new Intl.Segmenter().segment(oneLine(name)), (part) => part.segment);

  return characters.length <= NAME_TAIL * 2
    ? { head: characters.join(''), tail: '' }
    : { head: characters.slice(0, -NAME_TAIL).join(''), tail: characters.slice(-NAME_TAIL).join('') };
};

/**
 * Keeps Tab and Shift+Tab inside `ref`, wherever the focus is but in a dialog: what is covered or around the viewer is
 * not reached by them.
 */
const useTabInside = (ref: { readonly current: HTMLElement | null }): void => {
  useEffect(() => {
    const onKeyDown = (event: globalThis.KeyboardEvent): void => {
      const inDialog = event.target instanceof Element && event.target.closest('dialog') !== null;

      if (event.key !== 'Tab' || event.ctrlKey || event.metaKey || inDialog) {
        return;
      }
      const controls = [...(ref.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [])];
      const current = controls.findIndex((control) => control === document.activeElement);

      event.preventDefault();
      // What is in closed details takes no focus: the next one does.
      for (let at = current, left = controls.length; left > 0; left -= 1) {
        at = nextFocus(controls.length, at, event.shiftKey);
        const control = controls[at];

        control?.focus();
        if (control === document.activeElement) {
          break;
        }
      }
    };

    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [ref]);
};

/** The viewer of one file, over both panels or, as the quick view, over one. */
export function Viewer({ model }: ViewerProps): ReactElement {
  return model.quick ? <QuickViewer model={model} /> : <FullViewer model={model} />;
}

/**
 * The viewer of one file: the header with the way back, the name, the modes and the close button, the notes, and the
 * body, which has the focus as the viewer is drawn and scrolls by the browser's own keys.
 */
function FullViewer({ model }: ViewerProps): ReactElement {
  const { t } = useI18n();
  const sectionRef = useRef<HTMLElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const bodyId = useId();
  const { back, body, close, find, name, notes, place, said, slideshow, tabs, viewer } = model;
  const { head, tail } = cutName(name);

  const rowsKind = isOfRows(body) ? body.kind : null;
  const pageAddress = body.kind === 'html' ? body.page.address : null;
  const hasFind = find !== null;

  useTabInside(sectionRef);

  // A text, a Markdown file and a page have a document of their own, a table a grid and a tree itself.
  const focusBody = useCallback((): void => {
    sectionRef.current?.querySelector<HTMLElement>('[role="document"], [role="grid"], [role="tree"]')?.focus();
  }, []);

  // Once, as it is drawn: a view that changes under an open viewer moves no focus.
  useEffect(focusBody, [focusBody]);

  // But where the document, the file or the frame of a page is another one, or the bar that searches is gone, and took
  // the focus with it.
  useLayoutEffect(() => {
    if (document.activeElement === null || document.activeElement === document.body) {
      focusBody();
    }
  }, [focusBody, hasFind, pageAddress, rowsKind, viewer]);

  // Another file starts at its top.
  useLayoutEffect(() => {
    if (bodyRef.current !== null) {
      bodyRef.current.scrollTop = 0;
    }
  }, [viewer]);

  return (
    // A press of the mouse in it leaves the focus in the body, so the keys keep scrolling (no key: the click only
    // moves the focus).
    /* eslint-disable-next-line jsx-a11y-x/click-events-have-key-events,
       jsx-a11y-x/no-noninteractive-element-interactions -- the click only moves the focus */
    <section
      aria-label={t('ui.viewer.label')}
      className="mk-viewer"
      onClick={(event) => {
        // A list has the focus while something is chosen in it, and so has the field while its bar is used.
        const isKept = event.target instanceof Element && event.target.closest('select, [role="search"]') !== null;

        if (event.detail > 0 && !isKept) {
          focusBody();
        }
      }}
      ref={sectionRef}
    >
      <header className="mk-viewer-header">
        {back === null ? null : (
          <button aria-label={t('ui.viewer.back')} className="mk-icon-button" onClick={back} type="button">
            <Icon name="chevron-left" />
          </button>
        )}
        <h2 aria-label={name} className="mk-viewer-name" id={titleId} title={name}>
          <span className="mk-viewer-name-head">{head}</span>
          {tail === '' ? null : <span className="mk-viewer-name-tail">{tail}</span>}
        </h2>
        {place === null ? null : (
          // The place changes with each picture of a slideshow: said aloud, it would never be quiet.
          <p aria-live={slideshow === null ? undefined : 'off'} className="mk-viewer-place" role="status">
            <span>{place.at}</span>
            {place.marked === null ? null : (
              <>
                {' '}
                <span className="mk-viewer-marked">{place.marked}</span>
              </>
            )}
          </p>
        )}
        {slideshow === null ? null : (
          <div className="mk-viewer-slideshow">
            <span>{t('ui.viewer.slideshow')}</span>
            <button
              className="mk-button"
              data-size="small"
              data-variant="secondary"
              onClick={() => {
                slideshow.stop();
                // The button goes: its focus goes back to where the keys scroll.
                focusBody();
              }}
              type="button"
            >
              {t('ui.viewer.slideshow-stop')}
            </button>
          </div>
        )}
        {hasTabs(tabs) ? <ViewerTabs body={bodyId} tabs={tabs} /> : null}
        <button aria-label={t('ui.viewer.close')} className="mk-icon-button" onClick={close} type="button">
          <Icon name="close" />
        </button>
      </header>
      <ViewerNotes notes={notes} takesFocus />
      {find === null ? null : <FindBar model={find} />}
      <ViewerBody
        body={body}
        bodyRef={bodyRef}
        facts={model.facts}
        id={bodyId}
        named={{ 'aria-labelledby': titleId }}
        tabs={tabs}
        takesFocus
      />
      {/* Always there: a live region that comes with its words is not said. */}
      <p aria-live="polite" className="mk-viewer-said">
        {said}
      </p>
    </section>
  );
}
