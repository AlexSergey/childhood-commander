import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { I18nProvider } from '../i18n';
import { KitProvider } from '../kit';
import { CoreContext, createCoreStore } from '../state/store';
import { appInfo, dictionary } from '../test/fixtures';
import { plainKit } from '../test/plain-kit';
import { Screen } from './screen';

const show = (store = createCoreStore(), themeNotice: null | string = null): void => {
  render(
    <CoreContext value={store}>
      <I18nProvider core={dictionary} locale="en">
        <KitProvider kit={plainKit}>
          <Screen themeNotice={themeNotice} />
        </KitProvider>
      </I18nProvider>
    </CoreContext>,
  );
};

describe('Screen', () => {
  describe('negative cases', () => {
    it('draws no panel and an empty title before the core has answered', () => {
      show();

      expect(screen.queryByRole('region')).not.toBeInTheDocument();
      expect(screen.getByRole('heading')).toBeEmptyDOMElement();
    });

    it('draws no progress while no operation runs', () => {
      show();

      expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
    });
  });

  describe('positive cases', () => {
    it('draws the title once the app info is in', () => {
      const store = createCoreStore();

      store.dispatch({ info: appInfo, type: 'app-info-loaded' });
      show(store);

      expect(screen.getByRole('heading')).toHaveTextContent('Childhood Commander');
    });

    it('draws the notice of a theme that failed', () => {
      show(createCoreStore(), 'The theme failed');

      expect(screen.getByRole('status')).toHaveTextContent('The theme failed');
    });
  });
});
