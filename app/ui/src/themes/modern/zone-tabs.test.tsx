/* eslint-disable testing-library/no-node-access -- the icon is hidden from assistive technology: the test reads the DOM */
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { VolumeModel, ZoneTabModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { ZoneTabs } from './zone-tabs';

const tab = (id: number, name: string, over: Partial<ZoneTabModel> = {}): ZoneTabModel => ({
  current: false,
  eject: null,
  id,
  kind: 'volume',
  menu: vi.fn(),
  name,
  notice: null,
  open: vi.fn(),
  parts: null,
  volume: null,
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

const LOCKED = 'Unlock the phone and allow access to its files, or choose File transfer in its USB notification.';

// The tabs with a phone that is not ready after them.
const showPhone = (notice: null | string = LOCKED): ZoneTabModel => {
  const phone = tab(4, 'My phone', { kind: 'phone', notice });
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs freeSpace={null} tabs={[...TABS, phone]} />
    </I18nProvider>,
  );

  return phone;
};

const STORAGE = 'My phone — Card';
const storageTab = (): HTMLElement => screen.getByRole('tab', { name: STORAGE });

const showStorage = (): void => {
  const parts = { device: 'My phone', storage: 'Card' };
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs freeSpace={null} tabs={[...TABS, tab(5, STORAGE, { kind: 'phone', parts })]} />
    </I18nProvider>,
  );
};

// happy-dom lays nothing out: the text of the element does not fit it.
const cut = (element: Element): void => {
  Object.defineProperty(element, 'scrollWidth', { value: 100 });
  Object.defineProperty(element, 'clientWidth', { value: 40 });
};

// The startup disk and a card that can be ejected; `run` is what the button's press does.
const showEjectable = (run = vi.fn(), open = vi.fn()): void => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs
        freeSpace={null}
        tabs={[
          tab(1, 'Macintosh HD', { kind: 'startup-disk' }),
          tab(6, 'CARD', { current: true, eject: { label: 'Eject CARD', run }, open }),
          tab(7, 'Photos'),
        ]}
      />
    </I18nProvider>,
  );
};

const CARD: VolumeModel = { kind: 'removable', mounted: true, readOnly: true, what: 'Removable disk' };

const NOT_MOUNTED = 'This disk is not mounted. Choose Mount in the menu of its tab.';

const UNMOUNTED: VolumeModel = { ...CARD, mounted: false, readOnly: false };

// The startup disk and a volume.
const showVolume = (volume: VolumeModel, notice: null | string = null): HTMLElement => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs
        freeSpace={null}
        tabs={[tab(1, 'Macintosh HD', { kind: 'startup-disk' }), tab(6, 'CARD', { notice, volume })]}
      />
    </I18nProvider>,
  );

  return screen.getByRole('tab', { name: 'CARD' });
};

// The paragraphs of the bubble.
const said = (): readonly (null | string)[] =>
  Array.from(screen.getByRole('tooltip').children).map((line) => line.textContent);

const phoneTab = (): HTMLElement => screen.getByRole('tab', { name: 'My phone' });

const tabs = (): readonly HTMLElement[] => screen.getAllByRole('tab');

describe('ZoneTabs', () => {
  describe('negative cases', () => {
    it('shows no button for a place that cannot be ejected', () => {
      show();

      expect(screen.queryByRole('button', { hidden: true })).toBeNull();
    });

    it('the button is not in the tab order', () => {
      showEjectable();

      expect(screen.getByTitle('Eject CARD')).toHaveAttribute('tabindex', '-1');
    });

    it('the button is hidden from assistive technology', () => {
      showEjectable();

      expect(screen.getByTitle('Eject CARD')).toHaveAttribute('aria-hidden', 'true');
      expect(screen.queryByRole('button', { name: 'Eject CARD' })).toBeNull();
      expect(screen.queryByRole('button')).toBeNull();
    });

    it('a tab does not say it is current twice', () => {
      showEjectable();

      expect(screen.getByRole('tab', { name: 'CARD' })).not.toHaveAttribute('aria-current');
    });

    it("a right-click on a tab does not ask for the panel's menu", () => {
      const menu = vi.fn();
      const panelMenu = vi.fn();
      render(
        <I18nProvider core={dictionary} locale="en">
          <div onContextMenu={panelMenu}>
            <ZoneTabs freeSpace={null} tabs={[tab(1, 'Macintosh HD', { menu })]} />
          </div>
        </I18nProvider>,
      );

      const notPrevented = fireEvent.contextMenu(screen.getByRole('tab'));

      expect(notPrevented).toBe(false);
      expect(panelMenu).not.toHaveBeenCalled();
      expect(menu).toHaveBeenCalledTimes(1);
    });

    it('the button does not open the place', () => {
      const open = vi.fn();
      const run = vi.fn();
      showEjectable(run, open);

      fireEvent.click(screen.getByTitle('Eject CARD'));

      expect(run).toHaveBeenCalledTimes(1);
      expect(open).not.toHaveBeenCalled();
    });

    it('a press of the button does not take the focus', () => {
      showEjectable();

      const notPrevented = fireEvent.mouseDown(screen.getByTitle('Eject CARD'));

      expect(notPrevented).toBe(false);
    });

    it('only the current tab is raised', () => {
      show();

      const raised = tabs().filter((one) => one.parentElement?.classList.contains('mk-track-segment') === true);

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

    it('Space never presses a tab: it goes on to the window for the keymap', () => {
      const onWindowKey = vi.fn<(event: KeyboardEvent) => void>();
      show(null, onWindowKey);
      tabs()[2]?.focus();

      const pressedDown = fireEvent.keyDown(tabs()[2] as HTMLElement, { key: ' ' });
      const pressedUp = fireEvent.keyUp(tabs()[2] as HTMLElement, { key: ' ' });

      expect([pressedDown, pressedUp]).toEqual([false, false]);
      expect(onWindowKey).toHaveBeenCalledTimes(1);
      expect(TABS[2]?.open).not.toHaveBeenCalled();
    });

    it('a tab with a notice is described by it and is not drawn by colour alone', () => {
      showPhone();

      expect(phoneTab()).toHaveAccessibleDescription(LOCKED);
      expect(phoneTab().querySelector('.mk-zone-mark svg.mk-icon')).not.toBeNull();
      expect(phoneTab().lastElementChild).toHaveClass('mk-zone-mark');
    });

    it('a tab with a notice is not disabled', () => {
      showPhone();

      expect(phoneTab()).toBeEnabled();
      expect(phoneTab()).not.toHaveAttribute('aria-disabled');
    });

    it('a ready tab has no mark and no message', () => {
      showPhone();
      const ready = screen.getByRole('tab', { name: 'Photos' });

      fireEvent.mouseEnter(ready);

      expect(ready.querySelector('.mk-zone-mark')).toBeNull();
      expect(ready).not.toHaveAttribute('aria-describedby');
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    });

    it('a writable volume has no lock', () => {
      const card = showVolume({ ...CARD, readOnly: false });

      expect(card.querySelector('.mk-zone-lock')).toBeNull();
      expect(card).toHaveAccessibleDescription('Removable disk');
    });

    it('the startup disk has nothing to say', () => {
      showVolume(CARD);
      const disk = screen.getByRole('tab', { name: 'Macintosh HD' });

      fireEvent.mouseEnter(disk);

      expect(disk).not.toHaveAttribute('aria-describedby');
      expect(disk.querySelector('.mk-zone-lock')).toBeNull();
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    });

    it('a kind is no warning', () => {
      const card = showVolume(CARD);

      fireEvent.mouseEnter(card);

      expect(screen.getByRole('tooltip')).not.toHaveAttribute('data-tone');
      expect(card.querySelector('.mk-zone-mark')).toBeNull();
    });

    it('has no exclamation mark and no button when it is not mounted', () => {
      const card = showVolume(UNMOUNTED, NOT_MOUNTED);

      fireEvent.mouseEnter(card);

      expect(card.querySelector('.mk-zone-mark')).toBeNull();
      expect(document.querySelector('.mk-zone-eject')).toBeNull();
      expect(screen.getByRole('tooltip')).not.toHaveAttribute('data-tone');
      expect(card).toBeEnabled();
    });

    it('a name that fits is not said again', () => {
      showStorage();

      fireEvent.mouseEnter(storageTab());

      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    });

    it('a pointer on a tab with nothing to say leaves the message of the focused one', () => {
      showPhone();
      act(() => {
        phoneTab().focus();
      });

      fireEvent.mouseEnter(screen.getByRole('tab', { name: 'Photos' }));

      expect(screen.getByRole('tooltip')).toHaveTextContent(LOCKED);
    });

    it('Escape on the tab takes the message away and goes no further', () => {
      const onWindowKey = vi.fn();
      window.addEventListener('keydown', onWindowKey, { once: true });
      showPhone();
      act(() => {
        phoneTab().focus();
      });

      fireEvent.keyDown(phoneTab(), { key: 'Escape' });
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
      expect(onWindowKey).not.toHaveBeenCalled();

      fireEvent.keyDown(phoneTab(), { key: 'Escape' });
      expect(onWindowKey).toHaveBeenCalledTimes(1);
    });

    it('the message goes with the pointer and with the focus', () => {
      showPhone();

      fireEvent.mouseEnter(phoneTab());
      fireEvent.mouseLeave(phoneTab());
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();

      act(() => {
        phoneTab().focus();
      });
      expect(screen.getByRole('tooltip')).toBeInTheDocument();
      act(() => {
        phoneTab().blur();
      });
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    });
  });

  describe('positive cases', () => {
    it('a read-only volume has a lock and is described by it', () => {
      const card = showVolume(CARD);

      expect(card.querySelector('.mk-zone-name')?.nextElementSibling).toHaveClass('mk-zone-lock');
      expect(card.querySelector('.mk-zone-lock svg.mk-icon')).not.toBeNull();
      expect(card).toHaveAccessibleDescription('Removable disk Read only');
    });

    it('the kind shows on hover though the name fits', () => {
      const card = showVolume({ ...CARD, readOnly: false });

      fireEvent.mouseEnter(card);
      expect(said()).toEqual(['Removable disk']);
      fireEvent.mouseLeave(card);
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();

      act(() => {
        card.focus();
      });
      expect(said()).toEqual(['Removable disk']);
    });

    it('the kind, read only and the notice are said together', () => {
      const card = showVolume(CARD, LOCKED);
      cut(within(card).getByText('CARD'));

      fireEvent.mouseEnter(card);

      expect(said()).toEqual(['CARD', 'Removable disk', 'Read only', LOCKED]);
      expect(screen.getByRole('tooltip')).toHaveAttribute('data-tone', 'warning');
      expect(card).toHaveAccessibleDescription(`Removable disk Read only ${LOCKED}`);
    });

    it('is drawn muted and describes itself by its notice', () => {
      const card = showVolume(UNMOUNTED, NOT_MOUNTED);

      fireEvent.mouseEnter(card);

      expect(card).toHaveClass('mk-zone-unmounted');
      expect(card.querySelector('svg.mk-icon')).not.toBeNull();
      expect(card).toHaveAccessibleDescription(`Removable disk ${NOT_MOUNTED}`);
      expect(said()).toEqual(['Removable disk', NOT_MOUNTED]);
      expect(screen.getByRole('tab', { name: 'Macintosh HD' })).not.toHaveClass('mk-zone-unmounted');
    });

    it('a click on it opens it', () => {
      const phone = showPhone();

      fireEvent.click(phoneTab());

      expect(phone.open).toHaveBeenCalledTimes(1);
    });

    it('the message shows on hover', () => {
      showPhone();

      fireEvent.mouseEnter(phoneTab());

      expect(screen.getByRole('tooltip')).toHaveTextContent(LOCKED);
      expect(phoneTab().closest('.mk-track')).not.toContainElement(screen.getByRole('tooltip'));
    });

    it("a storage's tab has the phone and the storage apart", () => {
      showStorage();

      expect(within(storageTab()).getByText('My phone')).toBeInTheDocument();
      expect(within(storageTab()).getByText('Card')).toBeInTheDocument();
    });

    it.each(['My phone', 'Card'])('the whole name shows on hover and on focus when %s is cut', (part) => {
      showStorage();
      cut(within(storageTab()).getByText(part));

      fireEvent.mouseEnter(storageTab());
      expect(screen.getByRole('tooltip')).toHaveTextContent(STORAGE);
      fireEvent.mouseLeave(storageTab());

      act(() => {
        storageTab().focus();
      });
      expect(screen.getByRole('tooltip')).toHaveTextContent(STORAGE);
    });

    it('a name that the window cuts under the pointer is said then', () => {
      showStorage();
      fireEvent.mouseEnter(storageTab());
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();

      cut(within(storageTab()).getByText('My phone'));
      fireEvent(window, new Event('resize'));

      expect(screen.getByRole('tooltip')).toHaveTextContent(STORAGE);
    });

    it('a cut name and a notice are said together', () => {
      showPhone();
      cut(within(phoneTab()).getByText('My phone'));

      fireEvent.mouseEnter(phoneTab());

      expect(screen.getByRole('tooltip')).toHaveTextContent(`My phone${LOCKED}`);
    });

    it('the message shows on keyboard focus', () => {
      showPhone();
      act(() => {
        tabs()[2]?.focus();
      });

      fireEvent.keyDown(tabs()[2] as HTMLElement, { key: 'ArrowRight' });

      expect(phoneTab()).toHaveFocus();
      expect(screen.getByRole('tooltip')).toHaveTextContent(LOCKED);
    });

    it.each([
      LOCKED,
      'The phone is only charging. Choose File transfer in its USB notification.',
      'Another program is using the phone. Close Image Capture or Photos, then open this place again.',
      'The phone stopped answering. Unplug it and plug it in again.',
    ])('every state with a notice is marked: %s', (notice) => {
      showPhone(notice);

      expect(phoneTab()).toHaveAccessibleDescription(notice);
      expect(phoneTab().querySelector('.mk-zone-mark')).not.toBeNull();
    });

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

    it("a right-click asks for the tab's menu at the pointer", () => {
      const menu = vi.fn();
      render(
        <I18nProvider core={dictionary} locale="en">
          <ZoneTabs freeSpace={null} tabs={[tab(1, 'Macintosh HD', { menu }), tab(6, 'CARD', { menu: vi.fn() })]} />
        </I18nProvider>,
      );

      fireEvent.contextMenu(screen.getByRole('tab', { name: 'Macintosh HD' }), { clientX: 30, clientY: 40 });

      expect(menu).toHaveBeenCalledExactlyOnceWith({ x: 30, y: 40 });
    });

    it('each tab is marked with its zone', () => {
      show();

      expect(tabs().map((one) => one.getAttribute('data-zone'))).toEqual(['1', '2', '3']);
    });

    it('the button names its place', () => {
      showEjectable();

      const button = screen.getByTitle('Eject CARD');

      expect(button).toHaveAttribute('title', 'Eject CARD');
      expect(button).toHaveAttribute('type', 'button');
      expect(button.closest('tab')).toBeNull();
      expect(button.parentElement).toBe(screen.getByRole('tab', { name: 'CARD' }).parentElement);
      expect(button.querySelector('svg.mk-icon')).not.toBeNull();
    });

    it('the arrows go from tab to tab over the buttons', () => {
      showEjectable();
      const [first, card, photos] = screen.getAllByRole('tab');
      card?.focus();

      fireEvent.keyDown(card as HTMLElement, { key: 'ArrowRight' });
      expect(photos).toHaveFocus();

      fireEvent.keyDown(card as HTMLElement, { key: 'ArrowLeft' });
      expect(first).toHaveFocus();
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

    it('Enter on a tab is left to it, which opens it', () => {
      const onWindowKey = vi.fn();
      show(null, onWindowKey);

      const notPrevented = fireEvent.keyDown(tabs()[2] as HTMLElement, { key: 'Enter' });

      expect(notPrevented).toBe(true);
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
