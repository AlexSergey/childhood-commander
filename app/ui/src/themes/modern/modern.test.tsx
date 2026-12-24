import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ActionModel, ZoneTabModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { modernKit } from './index';

const { ActionBar, Dialog, Frame, ModuleView, ZoneTabs } = modernKit;

const settingsButton = { label: 'Settings', press: (): void => undefined, pressed: false };

const show = (ui: React.ReactElement): ReturnType<typeof render> =>
  render(
    <I18nProvider core={dictionary} locale="en">
      {ui}
    </I18nProvider>,
  );

// happy-dom has no modal dialog: showModal opens it and focuses its first control, as a browser does.
const shimShowModal = (): void => {
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
    within(this).getAllByRole('button', { hidden: true })[0]?.focus();
  };
};

describe('modern kit', () => {
  describe('negative cases', () => {
    it('the dialog stays open on a key other than Escape', () => {
      const onClose = vi.fn();
      show(
        <Dialog onClose={onClose} title="Title">
          body
        </Dialog>,
      );

      fireEvent.keyDown(screen.getByText('body'), { key: 'a' });

      expect(onClose).not.toHaveBeenCalled();
    });

    it('a key prevented by onKeyDown does not close', () => {
      const onClose = vi.fn();
      show(
        <Dialog
          onClose={onClose}
          onKeyDown={(event) => {
            event.preventDefault();
          }}
          title="Title"
        >
          body
        </Dialog>,
      );

      fireEvent.keyDown(screen.getByText('body'), { key: 'Escape' });

      expect(onClose).not.toHaveBeenCalled();
    });

    it('the zone tabs draw no free space when there is none', () => {
      show(
        <ZoneTabs
          addLabel="Add"
          favourites={[]}
          favouritesReadOnly={false}
          freeSpace={null}
          onAdd={vi.fn()}
          onMove={vi.fn()}
          tabs={[]}
        />,
      );

      expect(screen.getByRole('tablist', { name: 'Places' })).toHaveTextContent('');
    });

    it('a progress with no cancel draws no cancel button', () => {
      show(<modernKit.Progress current={null} detail={null} done={1} label="1 of 4 done" onCancel={null} total={4} />);

      expect(screen.queryByRole('button', { name: 'Cancel' })).not.toBeInTheDocument();
      expect(screen.getByRole('progressbar', { name: '1 of 4 done' })).toHaveAttribute('max', '4');
    });

    it('nothing outside the title strip is a drag region', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice="N"
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      // eslint-disable-next-line testing-library/no-node-access -- an attribute has no role to query
      const regions = Array.from(document.querySelectorAll('[data-tauri-drag-region]'));

      expect(regions.map((region) => region.tagName)).toEqual(['HEADER', 'H1']);
    });

    it('no banner is drawn for null', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      expect(screen.queryByRole('note')).toBeNull();
    });

    it('the frame draws no button bar slot when the bar is hidden', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      expect(screen.queryByRole('toolbar')).toBeNull();
    });

    it('the frame draws no notice when there is none', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      expect(screen.queryByRole('status')).toBeNull();
    });

    it('the notice line has no text under its title', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice="Refused"
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      // eslint-disable-next-line testing-library/no-node-access -- the notice's parts have no role to query
      expect(document.querySelector('.mk-notice-text')).toBeNull();
    });

    it('the panels are inert and hidden while the settings are shown', () => {
      const frame = (settings: React.ReactNode): React.ReactElement => (
        <Frame
          actionBar={<p>actions</p>}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={<p>left</p>}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={settings}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />
      );
      const { rerender } = show(frame(null));
      const panels = screen.getByRole('main');
      // eslint-disable-next-line testing-library/no-node-access -- the action bar's row has no role of its own
      const actions = screen.getByText('actions').parentElement;

      for (const covered of [panels, actions]) {
        expect(covered).not.toHaveAttribute('inert');
        expect(covered).not.toHaveAttribute('data-covered');
      }

      rerender(
        <I18nProvider core={dictionary} locale="en">
          {frame(<p>screen</p>)}
        </I18nProvider>,
      );

      for (const covered of [panels, actions]) {
        expect(covered).toHaveAttribute('inert');
        expect(covered).toHaveAttribute('data-covered');
      }
      expect(screen.getByText('left')).toBeInTheDocument();
      expect(screen.getByText('screen')).toBeInTheDocument();
    });

    it('an action without a key draws no key caption', () => {
      const action: ActionModel = { description: 'd', id: 'x', key: null, name: 'Peek', run: vi.fn() };
      show(<ActionBar actions={[action]} />);

      expect(screen.getByRole('button').textContent).toBe('Peek');
    });
  });

  describe('positive cases', () => {
    it('the frame draws the button bar above the panels and leaves it inert under the settings', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={<div role="toolbar">Bar</div>}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={<p>Settings</p>}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      const bar = screen.getByText('Bar', { selector: '[role="toolbar"]' });
      // eslint-disable-next-line testing-library/no-node-access -- the bar's row has no role of its own
      const frame = bar.closest('.mk-frame-buttons');

      expect(frame).toHaveAttribute('data-covered');
      expect(frame?.compareDocumentPosition(screen.getByRole('main', { hidden: true })) ?? 0).toBe(
        Node.DOCUMENT_POSITION_FOLLOWING,
      );
    });

    it('the settings button is outside the drag region and presses the gear', () => {
      const press = vi.fn();
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={<p>screen</p>}
          settingsButton={{ label: 'Settings', press, pressed: true }}
          title="App"
          viewer={null}
          views={null}
        />,
      );
      const button = screen.getByRole('button', { name: 'Settings' });

      fireEvent.click(button);

      expect(press).toHaveBeenCalledOnce();
      expect(button).not.toHaveAttribute('data-tauri-drag-region');
      expect(within(screen.getByRole('banner')).getByRole('button', { name: 'Settings' })).toBe(button);
      // eslint-disable-next-line testing-library/no-node-access -- the slot has no role of its own
      expect(screen.getByText('screen').parentElement).toHaveClass('mk-frame-settings');
    });

    it('the gear shows pressed while the settings are open', () => {
      let focusedAtPress = false;
      const frame = (pressed: boolean): React.ReactElement => (
        <I18nProvider core={dictionary} locale="en">
          <Frame
            actionBar={null}
            agent={null}
            banner={null}
            buttonBar={null}
            divider={null}
            left={null}
            notice={null}
            operation={null}
            question={null}
            right={null}
            settings={null}
            settingsButton={{
              label: 'Settings',
              press: () => {
                focusedAtPress = screen.getByRole('button', { name: 'Settings' }).matches(':focus');
              },
              pressed,
            }}
            title="App"
            viewer={null}
            views={null}
          />
        </I18nProvider>
      );
      const { rerender } = render(frame(false));

      expect(screen.getByRole('button', { name: 'Settings' })).toHaveAttribute('aria-pressed', 'false');

      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
      rerender(frame(true));

      expect(focusedAtPress).toBe(true);
      expect(screen.getByRole('button', { name: 'Settings' })).toHaveAttribute('aria-pressed', 'true');
    });

    it('closing the dialog returns the focus to where it was', () => {
      shimShowModal();
      render(<button type="button">opener</button>);
      screen.getByRole('button', { name: 'opener' }).focus();
      const { unmount } = show(
        <Dialog onClose={vi.fn()} title="T">
          body
        </Dialog>,
      );

      expect(screen.getByRole('button', { name: 'opener' })).not.toHaveFocus();
      unmount();

      expect(screen.getByRole('button', { name: 'opener' })).toHaveFocus();
    });

    it('an action is a small ghost button', () => {
      show(<ActionBar actions={[{ description: 'd', id: 'c', key: 'F5', name: 'Copy', run: vi.fn() }]} />);

      expect(screen.getByRole('button')).toHaveAttribute('data-variant', 'ghost');
      expect(screen.getByRole('button')).toHaveAttribute('data-size', 'small');
    });

    it('the action bar shows keys and names and runs the action', () => {
      const run = vi.fn();
      show(<ActionBar actions={[{ description: 'Copy it', id: 'c', key: 'F5', name: 'Copy', run }]} />);

      fireEvent.click(screen.getByRole('button', { name: /Copy/ }));

      expect(screen.getByText('F5')).toBeTruthy();
      expect(run).toHaveBeenCalledOnce();
    });

    it('the module view draws text, list and progress', () => {
      const base = { close: vi.fn(), id: 1, title: 'View' };
      const view = (body: React.ComponentProps<typeof ModuleView>['view']['body']): React.ReactElement => (
        <ModuleView view={{ ...base, body }} />
      );
      const { unmount: first } = show(view({ kind: 'text', text: 'Hello' }));
      expect(screen.getByText('Hello')).toBeTruthy();
      first();

      const { unmount: second } = show(view({ items: ['x', 'y'], kind: 'list' }));
      expect(screen.getAllByRole('listitem')).toHaveLength(2);
      second();

      const { unmount: third } = show(view({ done: 1, kind: 'progress', label: '1 of 4 done', total: 4 }));
      expect(screen.getByText('1 of 4 done')).toBeTruthy();
      third();
    });

    it("a dialog's close is an icon button named Close", () => {
      show(
        <Dialog onClose={vi.fn()} title="Title">
          body
        </Dialog>,
      );

      expect(screen.getByRole('button', { name: 'Close' })).toHaveClass('mk-icon-button');
    });

    it('the gear is an icon button', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      expect(screen.getByRole('button', { name: 'Settings' })).toHaveClass('mk-icon-button');
    });

    it('the dialog closes on Escape', () => {
      const onClose = vi.fn();
      show(
        <Dialog onClose={onClose} title="Title">
          body
        </Dialog>,
      );

      fireEvent.keyDown(screen.getByText('body'), { key: 'Escape' });

      expect(onClose).toHaveBeenCalledOnce();
    });

    it('the dialog closes on a cancel request and on its close button', () => {
      const onClose = vi.fn();
      show(
        <Dialog onClose={onClose} title="Title">
          body
        </Dialog>,
      );

      fireEvent(screen.getByRole('dialog', { hidden: true }), new Event('cancel', { cancelable: true }));
      fireEvent.click(screen.getByRole('button', { name: 'Close' }));

      expect(onClose).toHaveBeenCalledTimes(2);
    });

    it('Dialog takes a role, a description and busy', () => {
      const keys = vi.fn();
      show(
        <Dialog busy describedBy="said" onClose={vi.fn()} onKeyDown={keys} role="alertdialog" title="Title">
          <p id="said">What it is about</p>
        </Dialog>,
      );
      const dialog = screen.getByRole('alertdialog', { name: 'Title' });

      fireEvent.keyDown(screen.getByText('What it is about'), { key: 'x' });

      expect(dialog).toHaveAccessibleDescription('What it is about');
      expect(dialog).toHaveAttribute('aria-busy', 'true');
      expect(keys).toHaveBeenCalledOnce();
      expect(keys.mock.calls[0]?.[0]).toBeInstanceOf(KeyboardEvent);
    });

    it('Dialog without the new props draws as before', () => {
      show(
        <Dialog onClose={vi.fn()} title="Title">
          body
        </Dialog>,
      );
      const dialog = screen.getByRole('dialog', { name: 'Title' });

      expect(dialog).not.toHaveAttribute('role');
      expect(dialog).not.toHaveAttribute('aria-busy');
      expect(dialog).not.toHaveAttribute('aria-describedby');
    });

    it('the zone tabs mark the current zone', () => {
      const tab = (id: number, current: boolean): ZoneTabModel => ({
        current,
        eject: null,
        id,
        kind: 'volume',
        menu: vi.fn(),
        name: `Zone ${id}`,
        notice: null,
        open: vi.fn(),
        parts: null,
        volume: null,
      });
      show(
        <ZoneTabs
          addLabel="Add"
          favourites={[]}
          favouritesReadOnly={false}
          freeSpace="1 GB free"
          onAdd={vi.fn()}
          onMove={vi.fn()}
          tabs={[tab(1, true), tab(2, false)]}
        />,
      );
      const tabs = within(screen.getByRole('tablist', { name: 'Places' })).getAllByRole('tab');

      expect(tabs.map((t) => t.getAttribute('aria-selected'))).toEqual(['true', 'false']);
      expect(screen.getByText('1 GB free')).toBeTruthy();
    });

    it('the progress draws the current item and the detail under its title', () => {
      show(
        <modernKit.Progress
          current="holiday.mov"
          detail="3 kB of 8 kB, about 3 minutes left"
          done={3000}
          label="Copying 4 items"
          onCancel={null}
          total={8000}
        />,
      );

      expect(screen.getByRole('progressbar', { name: 'Copying 4 items' })).toHaveAttribute('max', '8000');
      expect(screen.getByText('holiday.mov')).toHaveClass('mk-progress-current');
      expect(screen.getByText('3 kB of 8 kB, about 3 minutes left')).toHaveClass('mk-progress-detail');
    });

    it('the progress shows a cancel button when it can be cancelled', () => {
      const onCancel = vi.fn();
      show(
        <modernKit.Progress current={null} detail={null} done={1} label="1 of ?" onCancel={onCancel} total={null} />,
      );

      fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

      expect(onCancel).toHaveBeenCalledOnce();
    });

    it('the operation and the action bar sit in their own frame areas', () => {
      show(
        <Frame
          actionBar={<p>bar</p>}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={<p>running</p>}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      // eslint-disable-next-line testing-library/no-node-access -- the grid area is a class of the parent
      expect(screen.getByText('running').parentElement).toHaveClass('mk-frame-operation');
      // eslint-disable-next-line testing-library/no-node-access -- the grid area is a class of the parent
      expect(screen.getByText('bar').parentElement).toHaveClass('mk-frame-actions');
    });

    it('the banner is a note under the title strip with the whole path in its title', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner="Sandbox · /Users/me/repo/sandbox/demo"
          buttonBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );
      const note = screen.getByRole('note');

      expect(note).toHaveTextContent('Sandbox · /Users/me/repo/sandbox/demo');
      expect(note).toHaveAttribute('title', 'Sandbox · /Users/me/repo/sandbox/demo');
      // eslint-disable-next-line testing-library/no-node-access -- the place in the layout is the sibling order
      expect(screen.getByRole('banner').nextElementSibling).toBe(note);
      expect(note).not.toHaveAttribute('data-tauri-drag-region');
      // eslint-disable-next-line testing-library/no-node-access -- an attribute has no role to query
      const regions = Array.from(document.querySelectorAll('[data-tauri-drag-region]'));

      expect(regions.map((region) => region.tagName)).toEqual(['HEADER', 'H1']);
    });

    it('the title strip is a drag region and holds the title', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );
      const strip = screen.getByRole('banner');

      expect(strip).toHaveAttribute('data-tauri-drag-region');
      expect(within(strip).getByRole('heading', { name: 'App' })).toBeTruthy();
    });

    it('the frame lays the panels out by the divider, in whole per mille', () => {
      const divider = {
        commit: (): void => undefined,
        fraction: 0.2,
        label: 'Divider',
        max: 0.8,
        min: 0.2,
        steps: 1000,
      };

      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={divider}
          left={null}
          notice={null}
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      expect(screen.getByRole('main').style.gridTemplateColumns).toBe(
        'minmax(0, 200fr) var(--size-divider) minmax(0, 800fr)',
      );
    });

    it('the notice line is the warning notice with its icon', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice="Refused"
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      /* eslint-disable testing-library/no-node-access -- the notice's parts have no role to query */
      const notice = document.querySelector(".mk-notice[data-tone='warning']");

      expect(notice?.querySelectorAll('svg[aria-hidden="true"]')).toHaveLength(1);
      /* eslint-enable testing-library/no-node-access */
    });

    it('the frame shows the notice', () => {
      show(
        <Frame
          actionBar={null}
          agent={null}
          banner={null}
          buttonBar={null}
          divider={null}
          left={null}
          notice="Refused"
          operation={null}
          question={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          viewer={null}
          views={null}
        />,
      );

      expect(screen.getByRole('status').textContent).toBe('Refused');
    });
  });
});
