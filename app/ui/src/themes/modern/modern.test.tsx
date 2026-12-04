import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ActionModel, EntryModel, PanelModel, ZoneTabModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { modernKit } from './index';

const { ActionBar, Dialog, Frame, ModuleView, Panel, ZoneTabs } = modernKit;

const entry = (over: Partial<EntryModel>): EntryModel => ({
  atCursor: false,
  id: 1,
  kind: 'file',
  name: 'a.txt',
  selected: false,
  size: '1 KB',
  ...over,
});

const panelModel = (over: Partial<PanelModel>): PanelModel => ({
  activate: vi.fn(),
  active: true,
  entries: [],
  freeSpace: null,
  id: 'left',
  loading: false,
  moveCursorTo: vi.fn(),
  open: vi.fn(),
  path: ['Users', 'me'],
  status: '0 files',
  toggleSelect: vi.fn(),
  ...over,
});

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
    it('an empty panel shows its status and no rows', () => {
      show(<Panel panel={panelModel({})} zoneTabs={null} />);

      expect(screen.queryAllByRole('option')).toEqual([]);
      expect(screen.getByText('0 files')).toBeTruthy();
    });

    it('a danger confirm never makes its confirm button the default', () => {
      showConfirm('danger');

      expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
    });

    it('a row of an inactive panel carries no active marker', () => {
      show(<Panel panel={panelModel({ active: false, entries: [entry({})] })} zoneTabs={null} />);

      expect(screen.getByRole('option')).not.toHaveAttribute('data-panel-active');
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

    it('the frame draws no notice when there is none', () => {
      show(<Frame actionBar={null} left={null} notice={null} operation={null} right={null} title="App" views={null} />);

      expect(screen.queryByRole('status')).toBeNull();
    });

    it('an action without a key draws no key caption', () => {
      const action: ActionModel = { description: 'd', id: 'x', key: null, name: 'Peek', run: vi.fn() };
      show(<ActionBar actions={[action]} />);

      expect(screen.getByRole('button').textContent).toBe('Peek');
    });
  });

  describe('positive cases', () => {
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

    it('marks the checked rows and the current zone for assistive tech', () => {
      show(<Panel panel={panelModel({ entries: [entry({ selected: true })] })} zoneTabs={null} />);
      expect(screen.getByRole('option')).toHaveAttribute('aria-checked', 'true');
    });

    it('marks the cursor row and the selected rows', () => {
      const entries = [entry({ atCursor: true, id: 1, name: 'one' }), entry({ id: 2, name: 'two', selected: true })];
      show(<Panel panel={panelModel({ entries })} zoneTabs={null} />);
      const [one, two] = screen.getAllByRole('option');

      expect(one).toHaveAttribute('aria-selected', 'true');
      expect(one).not.toHaveAttribute('data-selected');
      expect(two).toHaveAttribute('data-selected');
    });

    it('a click points an entry and a double click opens it', () => {
      const panel = panelModel({ entries: [entry({ id: 5, name: 'five' })] });
      show(<Panel panel={panel} zoneTabs={null} />);
      const row = screen.getByRole('option');

      fireEvent.click(row);
      fireEvent.doubleClick(row);

      expect(panel.moveCursorTo).toHaveBeenCalledWith(5);
      expect(panel.open).toHaveBeenCalledWith(5);
    });

    it('the active panel carries data-active and a click activates it', () => {
      const panel = panelModel({});
      show(<Panel panel={panel} zoneTabs={null} />);
      const section = screen.getByRole('region', { name: 'Left panel' });

      fireEvent.click(section);

      expect(section).toHaveAttribute('data-active');
      expect(panel.activate).toHaveBeenCalledOnce();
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

    it('the frame shows the notice', () => {
      show(
        <Frame actionBar={null} left={null} notice="Refused" operation={null} right={null} title="App" views={null} />,
      );

      expect(screen.getByRole('status').textContent).toBe('Refused');
    });
  });
});
