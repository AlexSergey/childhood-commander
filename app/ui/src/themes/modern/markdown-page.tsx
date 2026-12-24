import { type ReactElement, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';

import type { MarkdownPageProps } from '../../kit';
import type { DocumentModel } from '../../logic/models';

import { DocumentOutline } from './document-outline';
import { type DocumentStart, footnotePlace, startOf } from './document-start';
import { Blocks, type PageActs, PageContext } from './markdown-blocks';

/** How far before its end is seen the next step is drawn. */
const AHEAD = '600px';

/** How many steps a frame draws on the way to a place further down: the window answers between two. */
const JUMP = 10;

/** Scroll events with less than this between them are of one scroll, in milliseconds. */
const SAME_SCROLL = 150;

/** The keys that are held for another one. */
const HELD_KEYS: ReadonlySet<string> = new Set(['Alt', 'CapsLock', 'Control', 'Meta', 'Shift']);

/** The keys that scroll, whether or not anything moves. */
const SCROLL_KEYS = /^(?:Arrow|End$|Home$|Page)/u;

/**
 * A place to be drawn up to, and what is done there. It is one wish: done once it is reached, and ended by whatever the
 * user does on the way, a scroll, a key, a press or another mode.
 */
type Way = { readonly arrive: () => void; readonly isReached: (start: DocumentStart, steps: number) => boolean };

/**
 * A Markdown file as a finished document, drawn a step at a time as its end comes near. What was drawn stays.
 */
export function MarkdownPage({ model }: MarkdownPageProps): ReactElement {
  const { all, name, outline, press, said } = model;
  const scrollerRef = useRef<HTMLDivElement>(null);
  const isOpen = outline !== null;
  const wasOpenRef = useRef(isOpen);

  // Closed, the outline takes the focus with it.
  useLayoutEffect(() => {
    if (wasOpenRef.current && !isOpen) {
      scrollerRef.current?.focus();
    }
    wasOpenRef.current = isOpen;
  }, [isOpen]);

  return (
    <div className="mk-text">
      <div className="mk-text-area mk-md-area">
        {/* The press only says that a selection begins: the focus and the selection are the browser's. */}
        {/* eslint-disable-next-line jsx-a11y-x/no-noninteractive-element-interactions -- see above */}
        <div
          aria-label={name}
          className="mk-md"
          data-all={all || undefined}
          onMouseDown={press}
          ref={scrollerRef}
          role="document"
          // eslint-disable-next-line jsx-a11y-x/no-noninteractive-tabindex -- it scrolls by the keys, so it takes the focus
          tabIndex={0}
        >
          <Sheet key={useNumberOf(model.document)} model={model} />
        </div>
        {outline === null ? null : <DocumentOutline items={outline} />}
      </div>
      <div className="mk-text-foot mk-hex-foot">
        <span aria-live="polite" className="mk-text-said">
          {said}
        </span>
      </div>
    </div>
  );
}

/** A number that is another one for each `document`: another one is drawn anew. */
const useNumberOf = (document: DocumentModel['document']): number => {
  const [numbered, setNumbered] = useState({ document, number: 0 });

  if (numbered.document === document) {
    return numbered.number;
  }
  setNumbered({ document, number: numbered.number + 1 });

  return numbered.number + 1;
};

function Sheet({ model }: MarkdownPageProps): ReactElement {
  const { colours, document, follow, goTo: goToHeading, place, target } = model;
  const [steps, setSteps] = useState(1);
  const start = useMemo(() => startOf(document, steps), [document, steps]);
  const sheetRef = useRef<HTMLDivElement>(null);
  const endRef = useRef<HTMLDivElement>(null);
  const drawnRef = useRef({ start, steps });
  const wayRef = useRef<null | Way>(null);
  const frameRef = useRef(0);
  /** Where the way began; `isScrolling`: a scroll went on then, which is no later act of the user. */
  const beginRef = useRef({ isScrolling: false, top: 0 });
  const lastScrollRef = useRef(Number.NEGATIVE_INFINITY);
  const { blocks } = document;

  const walk = useCallback((): void => {
    const { current: way } = wayRef;
    const { current: drawn } = drawnRef;

    cancelAnimationFrame(frameRef.current);
    if (way === null) {
      return;
    }
    if (drawn.start.isWhole || way.isReached(drawn.start, drawn.steps)) {
      wayRef.current = null;
      way.arrive();

      return;
    }
    frameRef.current = requestAnimationFrame(() => {
      setSteps(drawn.steps + JUMP);
    });
  }, []);

  const begin = useCallback(
    (way: Way): void => {
      wayRef.current = way;
      beginRef.current = {
        isScrolling: performance.now() - lastScrollRef.current < SAME_SCROLL,
        top: sheetRef.current?.parentElement?.scrollTop ?? 0,
      };
      walk();
    },
    [walk],
  );

  /** Draws up to the block `at` of the top, then has `arrive` called with it. */
  const goTo = useCallback(
    (at: number, arrive: (block: Element) => void): void => {
      begin({
        arrive: (): void => {
          const block = sheetRef.current?.children[at];

          if (block !== undefined) {
            arrive(block);
          }
        },
        isReached: ({ blocks: { length } }): boolean => length > at + 1,
      });
    },
    [begin],
  );

  // Where it was before another mode was shown. What it scrolls in is its parent, which has no ref yet.
  useLayoutEffect(() => {
    const { drawn, top } = place.now();
    const scroller = sheetRef.current?.parentElement;

    if (scroller === null || scroller === undefined) {
      return;
    }
    begin({
      arrive: (): void => {
        scroller.scrollTop = top;
      },
      isReached: (_, now): boolean => now >= drawn,
    });
    const keep = (): void => {
      place.keep({ drawn: drawnRef.current.steps, top: scroller.scrollTop });
    };
    const end = (): void => {
      cancelAnimationFrame(frameRef.current);
      wayRef.current = null;
    };
    // On its way down, so before what the key itself asks for, which may be another way.
    const onAnyKey = (event: KeyboardEvent): void => {
      if (wayRef.current === null || event.repeat || HELD_KEYS.has(event.key)) {
        return;
      }
      end();
      if (SCROLL_KEYS.test(event.key)) {
        keep();
      }
    };

    // The browser's own End would go to the end of what is drawn; and from code scrolled sideways its Home and End may
    // only go to the ends of a line. A key that something in the document had is its own.
    const onKeyDown = (event: KeyboardEvent): void => {
      const isBare = !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;
      const isInside = event.target !== scroller;

      if (!isBare || event.defaultPrevented) {
        return;
      }
      if (event.key === 'Home' && isInside) {
        event.preventDefault();
        scroller.scrollTop = 0;
      }
      if (event.key !== 'End' || (drawnRef.current.start.isWhole && !isInside)) {
        return;
      }
      event.preventDefault();
      begin({
        arrive: (): void => {
          scroller.scrollTop = scroller.scrollHeight;
        },
        isReached: (): boolean => false,
      });
    };
    const onScroll = (event: Event): void => {
      const isSame = event.timeStamp - lastScrollRef.current < SAME_SCROLL;
      const began = beginRef.current;

      lastScrollRef.current = event.timeStamp;
      if (wayRef.current !== null) {
        began.isScrolling &&= isSame;
        // Nothing moved when the document under the scroll was only drawn anew.
        if (began.isScrolling || scroller.scrollTop === began.top) {
          return;
        }
        end();
      }
      keep();
    };

    window.addEventListener('keydown', onAnyKey, { capture: true });
    scroller.addEventListener('keydown', onKeyDown);
    scroller.addEventListener('mousedown', end);
    scroller.addEventListener('scroll', onScroll, { passive: true });

    return (): void => {
      cancelAnimationFrame(frameRef.current);
      window.removeEventListener('keydown', onAnyKey, { capture: true });
      scroller.removeEventListener('keydown', onKeyDown);
      scroller.removeEventListener('mousedown', end);
      scroller.removeEventListener('scroll', onScroll);
    };
  }, [begin, place]);

  useLayoutEffect(() => {
    drawnRef.current = { start, steps };
    walk();
  }, [start, steps, walk]);

  // Anew after each step: an end that is still near says so again.
  useEffect(() => {
    const end = endRef.current;

    if (end === null) {
      return;
    }
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some(({ isIntersecting }) => isIntersecting)) {
          setSteps(steps + 1);
        }
      },
      { root: end.parentElement, rootMargin: AHEAD },
    );

    observer.observe(end);

    return (): void => {
      observer.disconnect();
    };
  }, [steps]);

  useLayoutEffect(() => {
    if (target?.take() === true) {
      goTo(target.block, (block) => {
        block.scrollIntoView({ block: 'start' });
      });
    }
  }, [goTo, target]);

  const markRef = useRef<HTMLElement | null>(null);
  const acts = useMemo((): PageActs => {
    const find = (attribute: string, label: string): HTMLElement | undefined =>
      [...(sheetRef.current?.querySelectorAll<HTMLElement>(`[${attribute}]`) ?? [])].find(
        (element) => element.getAttribute(attribute) === label,
      );
    const show = (element: HTMLElement | undefined, button: HTMLElement | null | undefined): void => {
      element?.scrollIntoView({ block: 'center' });
      button?.focus({ preventScroll: true });
    };

    return {
      backToMark: (label): void => {
        const pressed = markRef.current?.dataset.footnoteMark === label ? markRef.current : undefined;
        const mark = pressed ?? find('data-footnote-mark', label);

        show(mark, mark);
      },
      colours,
      follow,
      goTo: goToHeading,
      goToFootnote: (label, mark): void => {
        markRef.current = mark;
        const at = footnotePlace(blocks, label);

        if (at !== -1) {
          goTo(at, () => {
            const note = find('data-footnote', label);

            show(note, note?.querySelector('button'));
          });
        }
      },
    };
  }, [blocks, colours, follow, goTo, goToHeading]);

  return (
    <PageContext value={acts}>
      {start.frontMatter.length === 0 ? null : (
        <table className="mk-md-front">
          <tbody>
            {start.frontMatter.map(([name, value], index) => (
              // eslint-disable-next-line @eslint-react/no-array-index-key -- a name may be there twice
              <tr key={index}>
                <th dir="auto" scope="row">
                  {name}
                </th>
                <td dir="auto">{value}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <div className="mk-md-sheet" ref={sheetRef}>
        <Blocks blocks={start.blocks} />
      </div>
      {start.isWhole ? null : <div data-end="" ref={endRef} />}
    </PageContext>
  );
}
