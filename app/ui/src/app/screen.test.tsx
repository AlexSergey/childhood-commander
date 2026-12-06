import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import type { ThemeKit } from '../kit';

import { I18nProvider } from '../i18n';
import { calls, mockCore } from '../ipc/mock';
import { KitProvider } from '../kit';
import { CoreContext, createCoreStore } from '../state/store';
import { appInfo, dictionary, settingsView, snapshot } from '../test/fixtures';
import { plainKit } from '../test/plain-kit';
import { modernKit } from '../themes/modern';
import { Screen } from './screen';

const show = (store = createCoreStore(), themeNotice: null | string = null, kit: ThemeKit = plainKit): void => {
  render(
    <CoreContext value={store}>
      <I18nProvider core={dictionary} locale="en">
        <KitProvider kit={kit}>
          <Screen themeNotice={themeNotice} />
        </KitProvider>
      </I18nProvider>
    </CoreContext>,
  );
};

// A store as after the start: the snapshot with its keys (the comma opens the settings), the settings and the info.
const started = (withSettings = true): ReturnType<typeof createCoreStore> => {
  const store = createCoreStore();

  store.dispatch({
    snapshot: {
      ...snapshot,
      keymap: [
        ...snapshot.keymap,
        { chord: { key: 'ArrowDown', modifiers: [] }, command: { kind: 'move-cursor', to: { kind: 'next' } } },
      ],
    },
    type: 'snapshot-loaded',
  });
  store.dispatch({ info: appInfo, type: 'app-info-loaded' });

  if (withSettings) {
    store.dispatch({ settings: settingsView, type: 'settings-loaded' });
  }

  return store;
};

beforeEach(() => {
  // happy-dom has no modal dialog: showModal opens it.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
  };
});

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

    it('keys do not reach the core while the sheet is open', () => {
      mockCore({});
      show(started(), null, modernKit);
      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));

      fireEvent.keyDown(document.body, { key: 'ArrowDown' });
      fireEvent.keyDown(document.body, { key: ',', metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('with the settings refused at the start the sheet opens empty and closes on Escape', () => {
      show(started(false), null, modernKit);

      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
      const dialog = screen.getByRole('dialog', { name: 'Settings' });

      expect(within(dialog).queryByRole('listitem')).not.toBeInTheDocument();
      expect(within(dialog).getByRole('button', { name: 'Close' })).toBeInTheDocument();

      fireEvent.keyDown(dialog, { key: 'Escape' });

      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });

    it('opening the sheet sends no command', () => {
      mockCore({});
      show(started());

      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));

      expect(calls()).toEqual([]);
    });

    it('draws no sheet before the button is used', () => {
      show(started());

      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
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

    it('the button opens the sheet with the settings', () => {
      show(started());

      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));

      const dialog = screen.getByRole('dialog', { name: 'Settings' });
      expect(within(dialog).getByText('Language')).toBeInTheDocument();
      expect(within(dialog).getByText('Demo flag')).toBeInTheDocument();
      expect(within(dialog).queryByText('Divider position')).not.toBeInTheDocument();
    });

    it('command-comma opens the sheet', () => {
      show(started());

      fireEvent.keyDown(document.body, { key: ',', metaKey: true });

      expect(screen.getByRole('dialog', { name: 'Settings' })).toBeInTheDocument();
    });

    it('Escape and the close button close it and give the focus back to the button', () => {
      show(started(), null, modernKit);
      const button = screen.getByRole('button', { name: 'Settings' });
      button.focus();

      fireEvent.click(button);
      fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });

      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      expect(button).toHaveFocus();

      fireEvent.click(button);
      fireEvent.click(screen.getByRole('button', { name: 'Close' }));

      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      expect(button).toHaveFocus();
    });
  });
});
