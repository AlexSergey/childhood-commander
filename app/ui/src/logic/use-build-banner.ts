import { useI18n } from '../i18n';
import { useCore } from '../state/store';

/**
 * The development build's banner: `ui.app.banner.dry-run` in a dry run, `ui.app.banner.sandbox` with the sandbox's
 * path in a sandbox; null in a release build and until the app's info is known.
 */
export const useBuildBanner = (): null | string => {
  const build = useCore((state) => state.appInfo?.build ?? null);
  const { t } = useI18n();

  switch (build?.kind) {
    case 'dry-run':
      return t('ui.app.banner.dry-run');
    case 'release':
    case undefined:
      return null;
    case 'sandbox':
      return t('ui.app.banner.sandbox', { path: { kind: 'path', value: build.path } });
  }
};
