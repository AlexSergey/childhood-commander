/* eslint-disable testing-library/no-node-access -- the icon is hidden from assistive technology: the test reads the DOM */
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { FavouriteTabModel, VolumeModel, ZoneTabModel } from '../../logic/models';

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

// No favourites: the places alone, then `+`.
const NO_FAVOURITES = {
  addLabel: 'Add',
  favourites: [],
  favouritesReadOnly: false,
  onAdd: vi.fn(),
  onMove: vi.fn(),
} as const;

const TABS = [tab(1, 'Macintosh HD', { kind: 'startup-disk' }), tab(2, 'Backup', { current: true }), tab(3, 'Photos')];

const show = (freeSpace: null | string = null, onWindowKey = vi.fn()): void => {
  window.addEventListener('keydown', onWindowKey, { once: true });
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs {...NO_FAVOURITES} freeSpace={freeSpace} tabs={TABS} />
    </I18nProvider>,
  );
};

const LOCKED = 'Unlock the phone and allow access to its files, or choose File transfer in its USB notification.';

// The tabs with a phone that is not ready after them.
const showPhone = (notice: null | string = LOCKED): ZoneTabModel => {
  const phone = tab(4, 'My phone', { kind: 'phone', notice });
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs {...NO_FAVOURITES} freeSpace={null} tabs={[...TABS, phone]} />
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
      <ZoneTabs {...NO_FAVOURITES} freeSpace={null} tabs={[...TABS, tab(5, STORAGE, { kind: 'phone', parts })]} />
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
        {...NO_FAVOURITES}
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

const favourite = (id: number, name: string, over: Partial<FavouriteTabModel> = {}): FavouriteTabModel => ({
  available: true,
  current: false,
  id,
  kind: 'folder',
  menu: vi.fn(),
  name,
  open: vi.fn(),
  ...over,
});

// The places, then the favourites `Docs` (current), `Pictures` (greyed) and the group `Work`.
const showFavourites = (onAdd = vi.fn(), onMove = vi.fn(), readOnly = false): readonly FavouriteTabModel[] => {
  const favourites = [
    favourite(11, 'Docs', { current: true }),
    favourite(12, 'Pictures', { available: false }),
    favourite(13, 'Work', { kind: 'group' }),
  ];
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs
        addLabel="Add the folder to favourites"
        favourites={favourites}
        favouritesReadOnly={readOnly}
        freeSpace={null}
        onAdd={onAdd}
        onMove={onMove}
        tabs={TABS}
      />
    </I18nProvider>,
  );

  return favourites;
};

const favouriteTab = (name: string): HTMLElement => screen.getByRole('tab', { name });

const CARD: VolumeModel = { kind: 'removable', mounted: true, readOnly: true, what: 'Removable disk' };

const NOT_MOUNTED = 'This disk is not mounted. Choose Mount in the menu of its tab.';

const UNMOUNTED: VolumeModel = { ...CARD, mounted: false, readOnly: false };

// The startup disk and a volume.
const showVolume = (volume: VolumeModel, notice: null | string = null): HTMLElement => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <ZoneTabs
        {...NO_FAVOURITES}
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
    it('a drop of a tab on itself moves nothing, nor a drop that was not dragged from a favourite', () => {
      const onMove = vi.fn();
      showFavourites(vi.fn(), onMove);

      fireEvent.dragStart(favouriteTab('Docs'));
      fireEvent.drop(favouriteTab('Docs'));
      fireEvent.drop(favouriteTab('Work'));

      expect(onMove).not.toHaveBeenCalled();
    });

    it('a read-only list disables `+` and drags no tab', () => {
      const onAdd = vi.fn();
      showFavourites(onAdd, vi.fn(), true);

      const add = screen.getByRole('button', { name: 'Add the folder to favourites' });
      expect(add).toHaveAttribute('aria-disabled', 'true');
      // Not `disabled`, which would drop the focus it has.
      expect(add).toBeEnabled();
      expect(favouriteTab('Docs')).toHaveAttribute('draggable', 'false');
      fireEvent.click(add);
      expect(onAdd).not.toHaveBeenCalled();
    });

    it('`+` is no tab of the row, and two tabs are never both selected', () => {
      showFavourites();

      const add = screen.getByRole('button', { name: 'Add the folder to favourites' });
      expect(screen.getByRole('tablist')).not.toContainElement(add);
      expect(screen.getAllByRole('tab', { selected: true })).toEqual([screen.getByRole('tab', { name: 'Backup' })]);
    });

    it('a greyed favourite is drawn greyed and says it is not usable', () => {
      showFavourites();

      expect(favouriteTab('Pictures')).toHaveClass('mk-favourite-greyed');
      expect(favouriteTab('Pictures')).toHaveAttribute('aria-disabled', 'true');
      expect(favouriteTab('Docs')).not.toHaveAttribute('aria-disabled');
    });
    it('shows no button for a place that cannot be ejected', () => {
      show();

      expect(screen.queryByTitle(/^Eject/u)).toBeNull();
    });

    it('the button is not in the tab order', () => {
      showEjectable();

      expect(screen.getByTitle('Eject CARD')).toHaveAttribute('tabindex', '-1');
    });

    it('the button is hidden from assistive technology', () => {
      showEjectable();

      expect(screen.getByTitle('Eject CARD')).toHaveAttribute('aria-hidden', 'true');
      expect(screen.queryByRole('button', { name: 'Eject CARD' })).toBeNull();
      expect(screen.getAllByRole('button').map((button) => button.getAttribute('aria-label'))).toEqual(['Add']);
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
            <ZoneTabs {...NO_FAVOURITES} freeSpace={null} tabs={[tab(1, 'Macintosh HD', { menu })]} />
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
    it('draws the favourites after the places, `+` last, the current one marked', () => {
      showFavourites();

      const names = screen.getAllByRole('tab').map((one) => one.textContent);
      expect(names).toEqual(['Macintosh HD', 'Backup', 'Photos', 'Docs', 'Pictures', 'Work']);
      expect(favouriteTab('Docs')).toHaveAttribute('aria-current', 'true');
      expect(favouriteTab('Work')).not.toHaveAttribute('aria-current');
      const add = screen.getByRole('button', { name: 'Add the folder to favourites' });
      expect(add).toHaveAttribute('title', 'Add the folder to favourites');
      expect(add.tabIndex).toBe(0);
      const buttons = screen.getAllByRole('button', { hidden: true });
      expect(buttons.at(-1)).toBe(add);
    });

    it('a click opens a favourite, a right-click pops its menu, `+` adds', () => {
      const onAdd = vi.fn();
      const [docs, , work] = showFavourites(onAdd);

      fireEvent.click(favouriteTab('Docs'));
      fireEvent.click(favouriteTab('Work'));
      fireEvent.contextMenu(favouriteTab('Docs'), { clientX: 3, clientY: 4 });
      fireEvent.click(screen.getByRole('button', { name: 'Add the folder to favourites' }));

      expect(docs?.open).toHaveBeenCalledTimes(1);
      expect(work?.open).toHaveBeenCalledTimes(1);
      expect(docs?.menu).toHaveBeenCalledWith({ x: 3, y: 4 });
      expect(onAdd).toHaveBeenCalledTimes(1);
    });

    it('a tab dragged onto another moves to its place among the favourites', () => {
      const onMove = vi.fn();
      showFavourites(vi.fn(), onMove);

      const setData = vi.fn();
      fireEvent.dragStart(favouriteTab('Work'), { dataTransfer: { effectAllowed: 'none', setData } });
      fireEvent.dragOver(favouriteTab('Docs'));
      fireEvent.drop(favouriteTab('Docs'));

      expect(onMove).toHaveBeenCalledWith(13, 0);
      expect(setData).toHaveBeenCalledWith('text/plain', '13');
    });

    it('an end of the row with more behind it is marked, and only that one', () => {
      showFavourites();
      const row = screen.getByRole('tablist');
      expect(row).not.toHaveAttribute('data-more');
      Object.defineProperty(row, 'scrollWidth', { value: 100 });
      Object.defineProperty(row, 'clientWidth', { value: 40 });

      const marks = [0, 30, 60].map((at) => {
        row.scrollLeft = at;
        fireEvent.scroll(row);

        return row.dataset.more;
      });

      expect(marks).toEqual(['end', 'start end', 'start']);
    });

    it('the arrows go on from the places to the favourites', () => {
      showFavourites();
      act(() => {
        screen.getByRole('tab', { name: 'Photos' }).focus();
      });

      fireEvent.keyDown(screen.getByRole('tab', { name: 'Photos' }), { key: 'ArrowRight' });
      expect(favouriteTab('Docs')).toHaveFocus();
      fireEvent.keyDown(favouriteTab('Docs'), { key: 'End' });
      expect(favouriteTab('Work')).toHaveFocus();
    });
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
          <ZoneTabs
            {...NO_FAVOURITES}
            freeSpace={null}
            tabs={[tab(1, 'Macintosh HD', { menu }), tab(6, 'CARD', { menu: vi.fn() })]}
          />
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

    it('the free space is drawn after the tabs, outside the part that scrolls', () => {
      show('400 kB free of 1 MB');

      const space = screen.getByText('400 kB free of 1 MB');

      expect(screen.getByRole('tablist')).toHaveTextContent('Macintosh HDBackupPhotos');
      expect(screen.getByRole('tablist').nextElementSibling).toBe(space);
      expect(space.nextElementSibling).toBe(screen.getByRole('button', { name: 'Add' }));
    });
  });
});
