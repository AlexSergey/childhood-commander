import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ActionModel, ZoneTabModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { modernKit } from './index';

const { ActionBar, Dialog, Frame, ModuleView, ZoneTabs } = modernKit;

const settingsButton = { label: 'Settings', open: (): void => undefined };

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

const showConfirm = (tone: 'danger' | 'normal'): void => {
  shimShowModal();
  show(
    <ModuleView
      view={{
        body: { answer: vi.fn(), confirm: 'Copy', items: ['a'], kind: 'confirm', question: 'Go?', tone },
        close: vi.fn(),
        id: 1,
        title: 'T',
      }}
    />,
  );
};

describe('modern kit', () => {
  describe('negative cases', () => {
    it('a danger confirm never makes its confirm button the default', () => {
      showConfirm('danger');

      expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
    });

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

    it('the zone tabs draw no free space when there is none', () => {
      show(<ZoneTabs freeSpace={null} tabs={[]} />);

      expect(screen.getByRole('tablist', { name: 'Places' })).toBeEmptyDOMElement();
    });

    it('a progress with no cancel draws no cancel button', () => {
      show(<modernKit.Progress done={1} label="1 of 4 done" onCancel={null} total={4} />);

      expect(screen.queryByRole('button', { name: 'Cancel' })).not.toBeInTheDocument();
      expect(screen.getByRole('progressbar', { name: '1 of 4 done' })).toHaveAttribute('max', '4');
    });

    it('nothing outside the title strip is a drag region', () => {
      show(
        <Frame
          actionBar={null}
          divider={null}
          left={null}
          notice="N"
          operation={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          views={null}
        />,
      );

      // eslint-disable-next-line testing-library/no-node-access -- an attribute has no role to query
      const regions = Array.from(document.querySelectorAll('[data-tauri-drag-region]'));

      expect(regions.map((region) => region.tagName)).toEqual(['HEADER', 'H1']);
    });

    it('the frame draws no notice when there is none', () => {
      show(
        <Frame
          actionBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          views={null}
        />,
      );

      expect(screen.queryByRole('status')).toBeNull();
    });

    it('an action without a key draws no key caption', () => {
      const action: ActionModel = { description: 'd', id: 'x', key: null, name: 'Peek', run: vi.fn() };
      show(<ActionBar actions={[action]} />);

      expect(screen.getByRole('button').textContent).toBe('Peek');
    });
  });

  describe('positive cases', () => {
    it('the settings button is outside the drag region and opens the settings', () => {
      const open = vi.fn();
      show(
        <Frame
          actionBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          right={null}
          settings={<p>sheet</p>}
          settingsButton={{ label: 'Settings', open }}
          title="App"
          views={null}
        />,
      );
      const button = screen.getByRole('button', { name: 'Settings' });

      fireEvent.click(button);

      expect(open).toHaveBeenCalledOnce();
      expect(button).not.toHaveAttribute('data-tauri-drag-region');
      expect(within(screen.getByRole('banner')).getByRole('button', { name: 'Settings' })).toBe(button);
      expect(screen.getByText('sheet')).toBeInTheDocument();
    });

    it('the settings button takes the focus before it opens the settings, so the sheet can give it back', () => {
      let focusedAtOpen = false;
      show(
        <Frame
          actionBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          right={null}
          settings={null}
          settingsButton={{
            label: 'Settings',
            open: () => {
              focusedAtOpen = screen.getByRole('button', { name: 'Settings' }).matches(':focus');
            },
          }}
          title="App"
          views={null}
        />,
      );
      fireEvent.click(screen.getByRole('button', { name: 'Settings' }));

      expect(focusedAtOpen).toBe(true);
    });

    it('a normal confirm focuses its confirm button', () => {
      showConfirm('normal');

      expect(screen.getByRole('button', { name: 'Copy' })).toHaveFocus();
    });

    it('closing the dialog returns the focus to where it was', () => {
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

    it('the action bar shows keys and names and runs the action', () => {
      const run = vi.fn();
      show(<ActionBar actions={[{ description: 'Copy it', id: 'c', key: 'F5', name: 'Copy', run }]} />);

      fireEvent.click(screen.getByRole('button', { name: /Copy/ }));

      expect(screen.getByText('F5')).toBeTruthy();
      expect(run).toHaveBeenCalledOnce();
    });

    it('the module view draws text, list, progress and confirm', () => {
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

      const answer = vi.fn();
      show(view({ answer, confirm: 'Yes', items: ['f'], kind: 'confirm', question: 'Sure?', tone: 'normal' }));
      fireEvent.click(screen.getByRole('button', { name: 'Yes' }));
      expect(answer).toHaveBeenCalledOnce();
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

    it('the zone tabs mark the current zone', () => {
      const tab = (id: number, current: boolean): ZoneTabModel => ({
        current,
        id,
        kind: 'volume',
        name: `Zone ${id}`,
        open: vi.fn(),
      });
      show(<ZoneTabs freeSpace="1 GB free" tabs={[tab(1, true), tab(2, false)]} />);
      const tabs = within(screen.getByRole('tablist', { name: 'Places' })).getAllByRole('tab');

      expect(tabs.map((t) => t.getAttribute('aria-selected'))).toEqual(['true', 'false']);
      expect(screen.getByText('1 GB free')).toBeTruthy();
    });

    it('the progress shows a cancel button when it can be cancelled', () => {
      const onCancel = vi.fn();
      show(<modernKit.Progress done={1} label="1 of ?" onCancel={onCancel} total={null} />);

      fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));

      expect(onCancel).toHaveBeenCalledOnce();
    });

    it('the operation and the action bar sit in their own frame areas', () => {
      show(
        <Frame
          actionBar={<p>bar</p>}
          divider={null}
          left={null}
          notice={null}
          operation={<p>running</p>}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          views={null}
        />,
      );

      // eslint-disable-next-line testing-library/no-node-access -- the grid area is a class of the parent
      expect(screen.getByText('running').parentElement).toHaveClass('mk-frame-operation');
      // eslint-disable-next-line testing-library/no-node-access -- the grid area is a class of the parent
      expect(screen.getByText('bar').parentElement).toHaveClass('mk-frame-actions');
    });

    it('the title strip is a drag region and holds the title', () => {
      show(
        <Frame
          actionBar={null}
          divider={null}
          left={null}
          notice={null}
          operation={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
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
          divider={divider}
          left={null}
          notice={null}
          operation={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          views={null}
        />,
      );

      expect(screen.getByRole('main').style.gridTemplateColumns).toBe(
        'minmax(0, 200fr) var(--size-divider) minmax(0, 800fr)',
      );
    });

    it('the frame shows the notice', () => {
      show(
        <Frame
          actionBar={null}
          divider={null}
          left={null}
          notice="Refused"
          operation={null}
          right={null}
          settings={null}
          settingsButton={settingsButton}
          title="App"
          views={null}
        />,
      );

      expect(screen.getByRole('status').textContent).toBe('Refused');
    });
  });
});
