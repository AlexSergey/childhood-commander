/* eslint-disable testing-library/no-node-access -- the scroller, placeholders and <bdi> have no role: the tests read the DOM */
import type { ReactNode } from 'react';

import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { EntryModel, PanelModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import en from '../../locales/en.json' with { type: 'json' };
import { dictionary } from '../../test/fixtures';
import { withLayout } from '../../test/layout';
import { modernKit } from './index';
import { ROW_HEIGHT } from './list-metrics';

const { Panel } = modernKit;

const HEIGHT = 480;

const entry = (over: Partial<EntryModel>): EntryModel => ({
  atCursor: false,
  extension: 'txt',
  hidden: false,
  id: 1,
  kind: 'file',
  modified: '',
  name: 'a.txt',
  selected: false,
  size: '1 KB',
  ...over,
});

const rowsOf = (entries: readonly EntryModel[]): Pick<PanelModel, 'rowAt' | 'total'> => ({
  rowAt: (index) => entries[index] ?? null,
  total: entries.length,
});

// A listing of `total` rows the core has all sent, the cursor on `cursorIndex`.
const listing = (total: number, cursorIndex: null | number = null): Partial<PanelModel> => ({
  cursorIndex,
  rowAt: (index) =>
    index >= 0 && index < total
      ? entry({ atCursor: index === cursorIndex, id: index + 1, name: `file-${index}.txt` })
      : null,
  total,
});

const panelModel = (over: Partial<PanelModel>): PanelModel => ({
  activate: vi.fn(),
  active: true,
  breakdown: null,
  columns: [
    { id: 'name', label: en['ui.kit.column.name'], sort: vi.fn(), sorted: 'ascending' },
    { id: 'extension', label: en['ui.kit.column.extension'], sort: vi.fn(), sorted: null },
    { id: 'size', label: en['ui.kit.column.size'], sort: vi.fn(), sorted: null },
    { id: 'modified', label: en['ui.kit.column.date'], sort: vi.fn(), sorted: null },
  ],
  contextMenu: vi.fn(),
  cursorIndex: null,
  empty: false,
  failed: false,
  freeSpace: null,
  id: 'left',
  linked: false,
  loading: false,
  moveCursorTo: vi.fn(),
  open: vi.fn(),
  openParent: vi.fn(),
  path: [
    { name: 'Macintosh HD', open: vi.fn() },
    { name: 'Users', open: vi.fn() },
  ],
  picker: null,
  rowAt: () => null,
  showRows: vi.fn(),
  stale: false,
  status: '0 files',
  toggleSelect: vi.fn(),
  total: 0,
  ...over,
});

// Draws the panel; the returned function draws it again with another model.
const show = (panel: PanelModel, cover: ReactNode = null): ((next: PanelModel, over?: ReactNode) => void) => {
  const wrap = (model: PanelModel, over: ReactNode): React.ReactElement => (
    <I18nProvider core={dictionary} locale="en">
      <Panel cover={over} filterBar={null} panel={model} quickSearch={null} zoneTabs={null} />
    </I18nProvider>
  );
  const { rerender } = render(wrap(panel, cover));

  return (next, over = null) => {
    rerender(wrap(next, over));
  };
};

const scroller = (): HTMLElement => {
  const element = screen.getByRole('listbox').parentElement;
  if (element === null) throw new Error('the list has no scroller');

  return element;
};

const scrollTo = (top: number): void => {
  scroller().scrollTop = top;
  fireEvent.scroll(scroller());
};

const placeholders = (): readonly Element[] => Array.from(document.querySelectorAll('[data-placeholder]'));

const rowAtPosition = (index: number): HTMLElement | undefined =>
  screen.queryAllByRole('option').find((row) => row.getAttribute('aria-posinset') === String(index + 1));

const isInViewport = (index: number): boolean =>
  index * ROW_HEIGHT >= scroller().scrollTop && (index + 1) * ROW_HEIGHT <= scroller().scrollTop + HEIGHT;

const askedWindows = (panel: PanelModel): readonly (readonly [number, number])[] =>
  vi.mocked(panel.showRows).mock.calls.map(([first, count]) => [first, count] as const);

let restoreLayout: () => void = () => undefined;

beforeEach(() => {
  restoreLayout = withLayout({ height: HEIGHT });
});

afterEach(() => {
  restoreLayout();
});

describe('the modern panel', () => {
  describe('negative cases', () => {
    it('a loading panel does not say its folder is empty', () => {
      show(panelModel({ empty: true, loading: true }));

      expect(screen.queryByText(en['ui.kit.empty'])).toBeNull();
    });

    it('an empty panel shows its status and no rows', () => {
      show(panelModel({}));

      expect(screen.queryAllByRole('option')).toEqual([]);
      expect(screen.getByText('0 files')).toBeTruthy();
    });

    it('rowAt outside the window draws a placeholder, not a row', () => {
      const window = [0, 1, 2, 3, 4].map((index) => entry({ id: index + 1, name: `in-${index}` }));
      show(panelModel({ rowAt: (index) => window[index] ?? null, total: 100 }));

      expect(screen.getAllByRole('option')).toHaveLength(5);
      expect(placeholders()).toHaveLength(28 - 5);
      expect(placeholders().every((row) => row.getAttribute('aria-hidden') === 'true')).toBe(true);
    });

    it('a covered panel stays mounted and inert', () => {
      const panel = panelModel(listing(100));
      const redraw = show(panel);
      const section = screen.getByRole('region', { name: 'Left panel' });
      expect(section).not.toHaveAttribute('inert');

      redraw(panel, <p>the cover</p>);

      expect(section).toBeInTheDocument();
      expect(section).toHaveAttribute('inert');
      expect(section).toHaveAttribute('data-covered');
      expect(section).not.toContainElement(screen.getByText('the cover'));
      redraw(panel);
      expect(screen.getByRole('region', { name: 'Left panel' })).toBe(section);
      expect(section).not.toHaveAttribute('inert');
      expect(screen.queryByText('the cover')).not.toBeInTheDocument();
    });

    it('sends no row request when the cover goes', async () => {
      const panel = panelModel(listing(1000));
      const redraw = show(panel, <p>the cover</p>);
      await waitFor(() => {
        expect(panel.showRows).toHaveBeenCalledOnce();
      });

      redraw(panel);
      redraw(panel, <p>the cover</p>);
      redraw(panel);

      expect(panel.showRows).toHaveBeenCalledOnce();
    });

    it('a zero-height scroller asks for no rows', () => {
      const restore = withLayout({ height: 0 });
      try {
        const panel = panelModel(listing(100));
        show(panel);
        scrollTo(240);

        expect(panel.showRows).not.toHaveBeenCalled();
        expect(screen.queryAllByRole('option')).toEqual([]);
      } finally {
        restore();
      }
    });

    it('the same range does not ask twice', async () => {
      const panel = panelModel(listing(1000));
      const redraw = show(panel);
      await waitFor(() => {
        expect(panel.showRows).toHaveBeenCalledOnce();
      });

      redraw({ ...panel, status: '1000 files' });
      scrollTo(0);

      await waitFor(() => {
        expect(panel.showRows).toHaveBeenCalledOnce();
      });
    });

    it('a name of 255 characters keeps its extension', () => {
      const name = `${'a'.repeat(251)}.txt`;
      show(panelModel(rowsOf([entry({ name })])));

      expect(screen.getByText('.txt')).toHaveClass('mk-entry-tail');
      expect(screen.getByText('a'.repeat(251))).toHaveClass('mk-entry-stem');
    });

    it('a dot-name keeps its whole name as the stem', () => {
      show(panelModel(rowsOf([entry({ extension: '', name: '.zshrc' })])));

      expect(screen.getByText('.zshrc')).toHaveClass('mk-entry-stem');
      expect(document.querySelector('.mk-entry-tail')).toBeNull();
    });

    it('an emoji or right-to-left name is isolated', () => {
      const names = ['שלום.txt', '📁 Photos 🎉'];
      show(panelModel(rowsOf(names.map((name, index) => entry({ extension: '', id: index + 1, name })))));

      expect(screen.getAllByRole('option').map((row) => row.querySelector('bdi')?.textContent)).toEqual(names);
    });

    it('an unlinked panel has no mark', () => {
      show(panelModel({}));

      expect(screen.queryByText(en['ui.panel.linked'])).toBeNull();
      expect(screen.getByRole('region')).not.toHaveAttribute('data-linked');
    });

    it('a current panel says nothing of it', () => {
      show(panelModel(rowsOf([entry({})])));

      expect(screen.queryByText(en['ui.panel.not-current'])).toBeNull();
      expect(screen.getByRole('region')).not.toHaveAttribute('data-stale');
    });

    it('a stale panel says so before its status and not by colour alone', () => {
      show(panelModel({ stale: true, ...rowsOf([entry({ name: 'old.txt' })]) }));
      const mark = screen.getByText(en['ui.panel.not-current']);

      expect(document.querySelector('.mk-status')?.textContent).toBe(`${en['ui.panel.not-current']} 0 files`);
      expect(mark).toBeVisible();
      expect(screen.getByRole('region')).toHaveAttribute('data-stale');
      expect(screen.getByRole('option', { name: /old/ })).toBeTruthy();
    });

    it("a failed folder shows the core's text and no rows", () => {
      show(panelModel({ failed: true, status: 'The folder could not be read', total: 0 }));

      expect(screen.queryAllByRole('option')).toEqual([]);
      expect(within(scroller()).getByText('The folder could not be read')).toBeTruthy();
    });

    it('the parent row shows no size, extension or date', () => {
      show(panelModel(rowsOf([entry({ extension: '', id: 9, kind: 'parent', name: '..', size: '' })])));

      expect(screen.getByRole('option').textContent).toBe('..');
    });

    it('the header labels come from the dictionary', () => {
      show(panelModel({}));

      expect(Array.from(document.querySelectorAll('.mk-columns > span'), (cell) => cell.textContent)).toEqual([
        en['ui.kit.column.name'],
        en['ui.kit.column.extension'],
        en['ui.kit.column.size'],
        en['ui.kit.column.date'],
      ]);
    });

    it('a right-click on a row does not select it or move the cursor by itself', () => {
      const panel = panelModel(rowsOf([entry({ id: 5 })]));
      show(panel);

      fireEvent.contextMenu(screen.getByRole('option'));

      expect(panel.toggleSelect).not.toHaveBeenCalled();
      expect(panel.moveCursorTo).not.toHaveBeenCalled();
    });

    it("a click on a zone tab of the panel keeps the tab's focus", () => {
      const panel = panelModel(rowsOf([entry({ id: 5, name: 'five' })]));
      render(
        <I18nProvider core={dictionary} locale="en">
          <Panel
            cover={null}
            filterBar={null}
            panel={panel}
            quickSearch={null}
            zoneTabs={
              <div role="tablist">
                <button role="tab" type="button">
                  Disk
                </button>
              </div>
            }
          />
        </I18nProvider>,
      );
      const tab = screen.getByRole('tab', { name: 'Disk' });
      tab.focus();

      fireEvent.click(tab);

      expect(tab).toHaveFocus();
      expect(panel.activate).toHaveBeenCalledTimes(1);
    });

    it('a row of an inactive panel carries no active marker', () => {
      show(panelModel({ active: false, ...rowsOf([entry({})]) }));

      expect(screen.getByRole('option')).not.toHaveAttribute('data-panel-active');
    });
  });

  describe('positive cases', () => {
    it('a right-click on a row asks its menu at the pointer', () => {
      const panel = panelModel(rowsOf([entry({ id: 5 })]));
      show(panel);

      const notPrevented = fireEvent.contextMenu(screen.getByRole('option'), { clientX: 40, clientY: 120 });

      expect(notPrevented).toBe(false);
      expect(panel.contextMenu).toHaveBeenCalledExactlyOnceWith(5, { x: 40, y: 120 });
    });

    it("a right-click on the background asks the background's menu", () => {
      const panel = panelModel({});
      show(panel);

      const notPrevented = fireEvent.contextMenu(screen.getByRole('listbox'), { clientX: 7, clientY: 9 });

      expect(notPrevented).toBe(false);
      expect(panel.contextMenu).toHaveBeenCalledExactlyOnceWith(null, { x: 7, y: 9 });
    });

    it('draws the breakdown in place of the rows and the rows come back with a fresh list', () => {
      const breakdown = {
        back: null,
        close: vi.fn(),
        focusKey: {},
        lines: [],
        note: null,
        others: null,
        title: 'Where the space goes in “docs”',
        total: '1 kB in all',
      };
      const rerender = show(panelModel({ ...listing(3), breakdown }));

      expect(screen.getByRole('region', { name: 'Where the space goes' })).toBeInTheDocument();
      expect(screen.queryByRole('listbox', { name: 'Files' })).not.toBeInTheDocument();

      rerender(panelModel(listing(3)));

      expect(screen.queryByRole('region', { name: 'Where the space goes' })).not.toBeInTheDocument();
      expect(screen.getAllByRole('option')).toHaveLength(3);
    });

    it('draws the picker in place of the rows and the rows come back with a fresh list', () => {
      const picker = {
        close: vi.fn(),
        edits: null,
        empty: null,
        pick: vi.fn(),
        placeholder: 'Type to filter',
        rows: [],
        title: 'Places',
        typed: '',
      };
      const rerender = show(panelModel({ ...listing(3), picker }));

      expect(screen.getByRole('listbox', { name: 'Places' })).toBeInTheDocument();
      expect(screen.queryByRole('listbox', { name: 'Files' })).not.toBeInTheDocument();

      rerender(panelModel(listing(3)));

      expect(screen.queryByRole('listbox', { name: 'Places' })).not.toBeInTheDocument();
      expect(screen.getAllByRole('option')).toHaveLength(3);
    });

    it('a linked panel says so in words', () => {
      show(panelModel({ linked: true }));

      expect(within(screen.getByRole('navigation')).getByText(en['ui.panel.linked'])).toBeVisible();
      expect(screen.getByRole('region')).toHaveAttribute('data-linked');
    });

    it('the panel carries data-panel', () => {
      show(panelModel({ id: 'right' }));

      expect(screen.getByRole('region').getAttribute('data-panel')).toBe('right');
    });

    it('draws only the visible range', () => {
      show(panelModel(listing(100_000)));

      expect(screen.getAllByRole('option').length).toBeLessThanOrEqual(37);

      scrollTo(50_000 * ROW_HEIGHT + ROW_HEIGHT / 2);

      expect(screen.getAllByRole('option').length).toBeLessThanOrEqual(37);
      expect(screen.getAllByRole('option').length).toBeGreaterThan(20);
    });

    it('asks the core for the visible range', async () => {
      const panel = panelModel(listing(100_000));
      show(panel);

      await waitFor(() => {
        expect(panel.showRows).toHaveBeenCalledWith(0, 28);
      });
    });

    it("asks again for the visible range when the core's window moved off it, once", async () => {
      const panel = panelModel(listing(1000));
      const redraw = show(panel);
      scrollTo(100 * ROW_HEIGHT);
      await waitFor(() => {
        expect(panel.showRows).toHaveBeenLastCalledWith(92, 36);
      });
      const asked = askedWindows(panel).length;
      const moved = { ...panel, rowAt: (index: number): EntryModel | null => (index < 64 ? panel.rowAt(index) : null) };

      // The same folder, total and cursor: only the rows sent are others.
      redraw(moved);
      redraw({ ...moved, status: '1000 files' });

      await waitFor(() => {
        expect(askedWindows(panel)).toHaveLength(asked + 1);
      });
      expect(panel.showRows).toHaveBeenLastCalledWith(92, 36);
    });

    it.each([
      ['End', 0, 999, 972, 28],
      ['PageDown', 19, 527, 500, 36],
    ])('%s asks for its own rows alone', async (_key, from, to, sentFrom, sentCount) => {
      const panel = panelModel(listing(1000, from));
      const redraw = show(panel);
      await waitFor(() => {
        expect(panel.showRows).toHaveBeenCalledExactlyOnceWith(0, 28);
      });
      const next = listing(1000, to);
      const isSent = (index: number): boolean => index >= sentFrom && index < sentFrom + sentCount;

      // The core's window goes with the cursor: the rows drawn now are gone in the same view.
      redraw({ ...panel, ...next, rowAt: (index) => (isSent(index) ? (next.rowAt?.(index) ?? null) : null) });

      await waitFor(() => {
        expect(askedWindows(panel).length).toBeGreaterThan(1);
      });
      expect(isInViewport(to)).toBe(true);
      const [, ...later] = askedWindows(panel);
      expect(later).toHaveLength(1);
      expect(later[0]?.[0]).toBeGreaterThan(400);
    });

    it('the mark of a stale panel is told politely when it comes', () => {
      const redraw = show(panelModel({}));
      const region = document.querySelector('.mk-status [aria-live="polite"]');
      expect(region).toBeEmptyDOMElement();

      redraw(panelModel({ stale: true }));

      expect(region).toHaveTextContent(en['ui.panel.not-current']);
    });

    it('scrolling asks for the new range', async () => {
      const panel = panelModel(listing(100_000));
      show(panel);

      scrollTo(100 * ROW_HEIGHT);

      await waitFor(() => {
        expect(panel.showRows).toHaveBeenLastCalledWith(92, 36);
      });
    });

    it('holding down keeps the cursor row in view', async () => {
      const panel = panelModel(listing(100_000, 0));
      const redraw = show(panel);

      for (let cursor = 0; cursor <= 5000; cursor += 100) {
        redraw({ ...panel, ...listing(100_000, cursor) });

        await waitFor(() => {
          expect(rowAtPosition(cursor)).toHaveAttribute('aria-selected', 'true');
        });
        expect(isInViewport(cursor)).toBe(true);
      }
      expect(askedWindows(panel).filter(([, count]) => count > 256)).toEqual([]);
    });

    it("the end and the start keep the cursor's row in view", async () => {
      const total = 100_000;
      const panel = panelModel(listing(total, 0));
      const redraw = show(panel);

      for (const cursor of [total - 1, 0]) {
        redraw({ ...panel, ...listing(total, cursor) });

        await waitFor(() => {
          expect(rowAtPosition(cursor)).toHaveAttribute('aria-selected', 'true');
        });
        expect(isInViewport(cursor)).toBe(true);
      }
      expect(askedWindows(panel).filter(([first, count]) => first < 0 || first + count > total)).toEqual([]);
    });

    it('a new folder scrolls to its cursor', async () => {
      const panel = panelModel(listing(100_000, 5000));
      const redraw = show(panel);
      await waitFor(() => {
        expect(rowAtPosition(5000)).toBeDefined();
      });

      redraw({ ...panel, ...listing(10, 0), path: [{ name: 'Macintosh HD', open: vi.fn() }] });

      await waitFor(() => {
        expect(scroller().scrollTop).toBe(0);
      });
      expect(rowAtPosition(0)).toHaveAttribute('aria-selected', 'true');
    });

    it('a hidden entry is dimmed', () => {
      show(panelModel(rowsOf([entry({ hidden: true })])));

      expect(screen.getByRole('option')).toHaveAttribute('data-hidden');
    });

    it('the cursor and the selection are marked apart', () => {
      const entries = [entry({ atCursor: true, id: 1, name: 'one' }), entry({ id: 2, name: 'two', selected: true })];
      show(panelModel(rowsOf(entries)));
      const [one, two] = screen.getAllByRole('option');

      expect(one).toHaveAttribute('aria-selected', 'true');
      expect(one).not.toHaveAttribute('data-selected');
      expect(two).toHaveAttribute('aria-selected', 'false');
      expect(two).toHaveAttribute('data-selected');
      expect(two).toHaveAttribute('aria-checked', 'true');
    });

    it('a click points and a double click opens', () => {
      const panel = panelModel(rowsOf([entry({ id: 5, name: 'five' })]));
      show(panel);
      const row = screen.getByRole('option');

      fireEvent.click(row);
      fireEvent.doubleClick(row);

      expect(panel.moveCursorTo).toHaveBeenCalledWith(5);
      expect(panel.open).toHaveBeenCalledWith(5);
    });

    it("a click on the list off the rows takes the keyboard's place from a focused zone tab too", () => {
      show(panelModel(rowsOf([entry({ id: 5, name: 'five' })])));
      const tabs = document.createElement('div');
      tabs.setAttribute('role', 'tablist');
      const tab = document.createElement('button');
      tabs.append(tab);
      document.body.append(tabs);
      tab.focus();

      fireEvent.click(screen.getByRole('listbox'));

      expect(tab).not.toHaveFocus();
      tabs.remove();
    });

    it("a click on a row takes the keyboard's place from a focused zone tab", () => {
      const panel = panelModel(rowsOf([entry({ id: 5, name: 'five' })]));
      show(panel);
      const tabs = document.createElement('div');
      tabs.setAttribute('role', 'tablist');
      const tab = document.createElement('button');
      tabs.append(tab);
      document.body.append(tabs);
      tab.focus();

      fireEvent.click(screen.getByRole('option'));

      expect(tab).not.toHaveFocus();
      tabs.remove();
    });

    it('an empty folder says so', () => {
      show(
        panelModel({ empty: true, ...rowsOf([entry({ extension: '', id: 9, kind: 'parent', name: '..', size: '' })]) }),
      );

      expect(screen.getByRole('option').textContent).toBe('..');
      expect(within(scroller()).getByText(en['ui.kit.empty'])).toBeTruthy();
    });

    it('a loading panel is busy and keeps its rows', () => {
      show(panelModel({ loading: true, ...rowsOf([entry({ name: 'old.txt' })]) }));

      expect(screen.getByRole('region', { name: 'Left panel' })).toHaveAttribute('aria-busy', 'true');
      expect(screen.getByRole('option', { name: /old/ })).toBeTruthy();
      expect(document.querySelector('.mk-loading-bar')).not.toBeNull();
    });

    it('draws the rows of the window in index order and placeholders for the rows outside it', () => {
      const window = [entry({ id: 3, name: 'three' }), entry({ id: 4, name: 'four' })];
      show(panelModel({ rowAt: (index) => window[index - 2] ?? null, total: 10 }));

      expect(screen.getAllByRole('option').map((row) => row.getAttribute('aria-posinset'))).toEqual(['3', '4']);
      expect(screen.getAllByRole('option').map((row) => row.getAttribute('aria-setsize'))).toEqual(['10', '10']);
      expect(placeholders()).toHaveLength(8);
    });

    it('each folder of the path but the current one is a button that opens it', () => {
      const panel = panelModel({});
      show(panel);
      const path = screen.getByRole('navigation', { name: 'Path' });

      fireEvent.click(within(path).getByRole('button', { name: 'Macintosh HD' }));

      expect(within(path).getAllByRole('button')).toHaveLength(1);
      expect(panel.path[0]?.open).toHaveBeenCalledTimes(1);
    });

    it('the active panel carries data-active and a click activates it', () => {
      const panel = panelModel({});
      show(panel);
      const section = screen.getByRole('region', { name: 'Left panel' });

      fireEvent.click(section);

      expect(section).toHaveAttribute('data-active');
      expect(panel.activate).toHaveBeenCalledOnce();
    });
  });
});
