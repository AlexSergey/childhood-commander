import type { ReactElement } from 'react';

import type { ViewerInfoProps } from '../../kit';

import { useI18n } from '../../i18n';
import { pressOnce } from './column-button';
import { oneLine } from './one-line';

/**
 * The facts of a file: each a term and its value; then the button of the Quick Look panel and the system's thumbnail.
 */
export function ViewerInfo({ facts, preview, quickLook }: ViewerInfoProps): null | ReactElement {
  const { t } = useI18n();

  if (facts.length === 0) {
    return null;
  }

  return (
    <>
      <dl className="mk-viewer-facts">
        {facts.map((fact) => (
          <div className="mk-viewer-fact" key={fact.label}>
            <dt>{fact.label}</dt>
            <dd>{oneLine(fact.value)}</dd>
          </div>
        ))}
      </dl>
      {quickLook === null ? null : (
        <button
          className="mk-button mk-viewer-quick-look"
          data-size="small"
          data-variant="secondary"
          onClick={quickLook}
          onKeyDown={pressOnce}
          type="button"
        >
          {t('ui.viewer.quick-look')}
        </button>
      )}
      {/* eslint-disable-next-line no-restricted-syntax -- an empty text is no words: the facts name the file */}
      {preview === null ? null : <img alt="" className="mk-viewer-preview" src={preview} />}
    </>
  );
}
