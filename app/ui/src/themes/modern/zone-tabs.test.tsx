/* eslint-disable testing-library/no-node-access -- the icon is hidden from assistive technology: the test reads the DOM */
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ZoneTabModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { ZoneTabs } from './zone-tabs';

const tab = (id: number, name: string, over: Partial<ZoneTabModel> = {}): ZoneTabModel => ({
  current: false,
  id,
  kind: 'volume',
  name,
  open: vi.fn(),
  ...over,
});

const TABS = [tab(1, 'Macintosh HD', { kind: 'startup-disk' }), tab(2, 'Backup', { current: true }), tab(3, 'Photos')];

const show = (freeSpace: null | string = null, onWindowKey = vi.fn()): void => {
  window.addEventListener('keydown', onWindowKey, { once: true });
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs freeSpace={freeSpace} tabs={TABS} />
    </I18nProvider>,
  );
};

const tabs = (): readonly HTMLElement[] => screen.getAllByRole('tab');

describe('ZoneTabs', () => {
  describe('negative cases', () => {
    it('only the current tab is raised', () => {
      show();

      const raised = tabs().filter((one) => one.classList.contains('mk-track-segment'));

      expect(raised).toEqual([tabs()[1]]);
      expect(raised[0]).toHaveAttribute('aria-selected', 'true');
    });

    it('only the current tab is in the tab order', () => {
      show();

      expect(tabs().map((one) => one.tabIndex)).toEqual([-1, 0, -1]);
    });

    it("Home in the tabs does not move the panel's cursor", () => {
      const onWindowKey = vi.fn();
      show(null, onWindowKey);
      tabs()[1]?.focus();

      fireEvent.keyDown(tabs()[1] as HTMLElement, { key: 'Home' });

      expect(onWindowKey).not.toHaveBeenCalled();
      expect(tabs()[0]).toHaveFocus();
    });

    it('an arrow at the last tab wraps, it does not leave the tabs', () => {
      show();
      tabs()[2]?.focus();

      fireEvent.keyDown(tabs()[2] as HTMLElement, { key: 'ArrowRight' });

      expect(tabs()[0]).toHaveFocus();
    });

    it('a key the tabs do not handle goes on to the window', () => {
      const onWindowKey = vi.fn();
      show(null, onWindowKey);

      fireEvent.keyDown(tabs()[1] as HTMLElement, { key: 'ArrowDown' });

      expect(onWindowKey).toHaveBeenCalledTimes(1);
    });
  });

  describe('positive cases', () => {
    it('ArrowRight and ArrowLeft move the focus', () => {
      show();
      tabs()[1]?.focus();

      fireEvent.keyDown(tabs()[1] as HTMLElement, { key: 'ArrowRight' });
      expect(tabs()[2]).toHaveFocus();

      fireEvent.keyDown(tabs()[2] as HTMLElement, { key: 'ArrowLeft' });
      expect(tabs()[1]).toHaveFocus();

      fireEvent.keyDown(tabs()[1] as HTMLElement, { key: 'ArrowLeft' });
      fireEvent.keyDown(tabs()[0] as HTMLElement, { key: 'ArrowLeft' });
      expect(tabs()[2]).toHaveFocus();
    });

    it('Home and End focus the first and the last tab', () => {
      show();
      tabs()[1]?.focus();

      fireEvent.keyDown(tabs()[1] as HTMLElement, { key: 'End' });
      expect(tabs()[2]).toHaveFocus();

      fireEvent.keyDown(tabs()[2] as HTMLElement, { key: 'Home' });
      expect(tabs()[0]).toHaveFocus();
    });

    it("each tab has its kind's icon", () => {
      show();

      for (const one of tabs()) {
        expect(one.querySelector('svg.mk-icon')).not.toBeNull();
      }
    });

    it('a click opens the tab', () => {
      show();

      fireEvent.click(tabs()[2] as HTMLElement);

      expect(TABS[2]?.open).toHaveBeenCalledTimes(1);
    });

    it('the tabs sit in a track', () => {
      show();

      for (const one of tabs()) {
        expect(one.closest('.mk-track')).not.toBeNull();
      }
    });

    it('the free space is drawn after the tabs', () => {
      show('400 kB free of 1 MB');

      const order = screen.getByRole('tablist').textContent;

      expect(order).toBe('Macintosh HDBackupPhotos400 kB free of 1 MB');
    });
  });
});
