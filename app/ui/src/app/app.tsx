import { type ReactElement, useEffect } from 'react';

import { I18nProvider, useI18n } from '../i18n';
import { KitProvider } from '../kit';
import { useNotice } from '../logic';
import { connectCore } from '../state/connect';
import { CoreContext, type CoreStore, useCore } from '../state/store';
import { Screen } from './screen';
import { THEME_LOADERS, type ThemeLoaders } from './themes';
import { useThemeKit } from './use-theme-kit';

/** The app: connects to the core once, then draws the screen through the kit of the core's theme. */
export function App({
  loaders = THEME_LOADERS,
  store,
}: {
  readonly loaders?: ThemeLoaders;
  readonly store: CoreStore;
}): ReactElement {
  useEffect(() => {
    void connectCore(store);
  }, [store]);

  return (
    <CoreContext value={store}>
      <Connected loaders={loaders} />
    </CoreContext>
  );
}

function Connected({ loaders }: { readonly loaders: ThemeLoaders }): ReactElement {
  const snapshot = useCore((state) => state.snapshot);
  const dictionary = useCore((state) => state.dictionary);

  if (snapshot === null || dictionary === null) {
    return (
      <I18nProvider core={dictionary ?? {}} locale={snapshot?.locale ?? 'en'}>
        <Connecting />
      </I18nProvider>
    );
  }

  return (
    <I18nProvider core={dictionary} locale={snapshot.locale}>
      <Themed loaders={loaders} />
    </I18nProvider>
  );
}

// Until the core answers; a start that failed shows why instead of waiting forever.
function Connecting(): ReactElement {
  const { t } = useI18n();
  const notice = useNotice();

  if (notice === null) {
    return <p>{t('ui.app.connecting')}</p>;
  }

  return (
    <div role="alert">
      <p>{t('ui.app.start-failed')}</p>
      <p>{notice}</p>
    </div>
  );
}

function Themed({ loaders }: { readonly loaders: ThemeLoaders }): ReactElement {
  const theme = useCore((state) => state.snapshot?.theme ?? 'modern');
  const { kit, problem } = useThemeKit(theme, loaders);
  const { t } = useI18n();

  if (kit === null) {
    return problem === null ? <Connecting /> : <p role="alert">{t('ui.app.kit-failed')}</p>;
  }

  return (
    <div data-theme={kit.name}>
      <KitProvider kit={kit}>
        <Screen themeNotice={problem === null ? null : t('ui.app.theme-failed')} />
      </KitProvider>
    </div>
  );
}
