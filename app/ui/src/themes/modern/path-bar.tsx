import { type ReactElement, useCallback, useLayoutEffect, useRef, useState } from 'react';

import type { PathSegmentModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { collapsePath } from './collapse-path';

type Measures = { readonly available: number; readonly more: number; readonly widths: readonly number[] };

const UNMEASURED: Measures = { available: Infinity, more: 0, widths: [] };

type Props = { readonly linked: boolean; readonly path: readonly PathSegmentModel[]; readonly stale: boolean };

/**
 * The panel's path: the folders as buttons, the current one last, a button only when the panel is stale, to list it
 * again; the middle collapses when the row does not fit. While the panels are linked, the row ends with a mark in words.
 */
export function PathBar({ linked, path, stale }: Props): ReactElement {
  const { t } = useI18n();
  const pathRef = useRef<HTMLOListElement>(null);
  const copyRef = useRef<HTMLOListElement>(null);
  const [measures, setMeasures] = useState<Measures>(UNMEASURED);
  const names = JSON.stringify(path.map((segment) => segment.name));

  const measure = useCallback((): void => {
    const shown = pathRef.current;
    const items = copyRef.current?.children;
    if (shown === null || items === undefined || items.length === 0) {
      return;
    }
    const sizes = Array.from(items, (item) => (item instanceof HTMLElement ? item.offsetWidth : 0));
    // The path's own width: the bar's, less the link's mark when there is one.
    const next = { available: shown.clientWidth, more: sizes.pop() ?? 0, widths: sizes };
    setMeasures((previous) =>
      previous.available === next.available &&
      previous.more === next.more &&
      previous.widths.length === next.widths.length &&
      previous.widths.every((width, index) => width === next.widths[index])
        ? previous
        : next,
    );
  }, []);

  useLayoutEffect(() => {
    measure();
    const shown = pathRef.current;
    const observer = typeof ResizeObserver === 'undefined' || shown === null ? null : new ResizeObserver(measure);
    if (shown !== null) {
      observer?.observe(shown);
    }

    return (): void => {
      observer?.disconnect();
    };
  }, [measure, names, linked]);

  const parts =
    measures.widths.length === path.length
      ? collapsePath(measures.widths, measures.available, measures.more)
      : collapsePath(
          path.map(() => 0),
          Infinity,
          0,
        );
  const last = path.length - 1;

  return (
    <nav aria-label={t('ui.kit.path')} className="mk-path-bar">
      <ol className="mk-path" ref={pathRef}>
        {parts.map((part) => {
          if (part.kind === 'more') {
            return (
              <li key="more">
                <span className="mk-path-name" title={path.map((segment) => segment.name).join('/')}>
                  {t('ui.kit.path-more')}
                </span>
              </li>
            );
          }
          const segment = path[part.index];
          if (segment === undefined) {
            return null;
          }

          return (
            <li key={`${part.index}-${segment.name}`}>
              {part.index === last && stale ? (
                <button
                  aria-current="location"
                  className="mk-path-name mk-path-current"
                  onClick={segment.open}
                  title={t('ui.panel.list-again')}
                  type="button"
                >
                  {segment.name}
                </button>
              ) : part.index === last ? (
                <span aria-current="location" className="mk-path-name mk-path-current">
                  {segment.name}
                </span>
              ) : (
                <button className="mk-path-name" onClick={segment.open} type="button">
                  {segment.name}
                </button>
              )}
            </li>
          );
        })}
      </ol>
      {linked ? <span className="mk-path-linked">{t('ui.panel.linked')}</span> : null}
      <ol aria-hidden className="mk-path mk-path-copy" ref={copyRef}>
        {path.map((segment, index) => (
          // eslint-disable-next-line @eslint-react/no-array-index-key -- a path may repeat a name
          <li key={`${index}-${segment.name}`}>
            <span className={index === last ? 'mk-path-name mk-path-current' : 'mk-path-name'}>{segment.name}</span>
          </li>
        ))}
        <li>
          <span className="mk-path-name">{t('ui.kit.path-more')}</span>
        </li>
      </ol>
    </nav>
  );
}
