import type { ReactElement } from 'react';

import type { PictureProps } from '../../kit';

import { useI18n } from '../../i18n';
import { stopMenu } from '../../kit';

/**
 * A picture in its area, or why it is not drawn. Where and how large it lies is the logic's to set; a new element for
 * each address, so the picture of the file before never stands under this one's name.
 */
export function Picture({ model }: PictureProps): ReactElement {
  const { t } = useI18n();

  return model.failed ? (
    <p className="mk-viewer-failed" role="alert">
      {t('ui.viewer.picture-failed')}
    </p>
  ) : (
    <div className="mk-picture" onContextMenu={stopMenu} ref={model.onArea}>
      <img
        alt={model.label}
        className="mk-picture-image"
        decoding="async"
        draggable={false}
        key={model.address}
        onError={model.onFailed}
        onLoad={(event) => {
          model.onLoaded(event.currentTarget);
        }}
        ref={model.onImage}
        src={model.address}
      />
      {/* There from the start and empty, so that VoiceOver hears the words as they come. */}
      <p className="mk-viewer-opening" role="status">
        {model.reading ? t('ui.viewer.opening') : null}
      </p>
    </div>
  );
}
