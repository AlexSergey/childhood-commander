import type { I18n } from '../i18n/i18n-context';
import type { SizeView } from '../ipc/bindings.generated';

import { formatSize } from '../i18n';

/** The size cell's text: bytes by `formatSize`, a partial count as `ui.size.at-least`, a sizing as
 * `ui.size.counting`, nothing for an unknown size. */
export const sizeText = (size: SizeView, i18n: Pick<I18n, 'locale' | 't'>): string => {
  switch (size.kind) {
    case 'bytes':
      return formatSize(size.bytes, i18n.locale);
    case 'counted':
      return size.partial
        ? i18n.t('ui.size.at-least', { size: { kind: 'size', value: size.bytes } })
        : formatSize(size.bytes, i18n.locale);
    case 'counting':
      return i18n.t('ui.size.counting');
    case 'unknown':
      return '';
  }
};
