import type { ReactElement } from 'react';

import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { Block } from '../../ipc/bindings.generated';
import type { FindBarModel, ViewerModel, ViewerTabModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { plainKit } from '../../test/plain-kit';
import { Viewer } from './viewer';

const tab = (mode: ViewerTabModel['mode'], label: string, selected = false): ViewerTabModel => ({
  label,
  mode,
  select: vi.fn(),
  selected,
});

const model = (over: Partial<ViewerModel> = {}): ViewerModel => ({
  back: null,
  body: { kind: 'info', preview: null, quickLook: null },
  close: () => undefined,
  facts: [{ label: 'Name', value: 'a.txt' }],
  find: null,
  name: 'a.txt',
  notes: [],
  place: null,
  quick: false,
  said: null,
  slideshow: null,
  tabs: [tab('info', 'Info', true)],
  viewer: 1,
  ...over,
});

const viewerOf = (over: Partial<ViewerModel>): ReactElement => (
  <I18nProvider core={dictionary} locale="en">
    <Viewer model={model(over)} />
  </I18nProvider>
);

const show = (over: Partial<ViewerModel> = {}): ReturnType<typeof render> => render(viewerOf(over));

/** The words that are said aloud and hold `words`. */
const said = (words: string): HTMLElement | undefined =>
  screen.getAllByRole('status').find((status) => status.textContent.includes(words));

const TABLE: ViewerModel['body'] = {
  kind: 'table',
  table: {
    all: false,
    columns: [{ name: 'Name', numeric: false, sort: null, sortBy: vi.fn(), width: 10 }],
    cursor: { at: 0, column: 0 },
    label: 'Table of a.csv',
    moves: 1,
    point: vi.fn(),
    rowAt: () => null,
    said: null,
    showRows: vi.fn(),
    top: 0,
    total: 1,
  },
};

const TEXT: ViewerModel['body'] = {
  kind: 'text',
  rows: {
    bar: { onDrop: vi.fn(), onGrab: vi.fn(), onMove: vi.fn(), subscribe: () => vi.fn(), thumb: () => null },
    digits: 4,
    foot: {
      encoding: {
        choose: vi.fn(),
        label: 'Encoding',
        onFocus: () => vi.fn(),
        options: [{ label: 'UTF-8', value: 'UTF-8' }],
        value: 'UTF-8',
      },
      endings: 'LF',
      said: null,
    },
    label: 'a.txt',
    onArea: vi.fn(),
    onDrawn: vi.fn(),
    onResized: vi.fn(),
    onScrolled: vi.fn(),
    pointer: { onDrag: vi.fn(), onPress: vi.fn() },
    rows: [{ code: [], line: 1, marks: [], offset: 0, selected: null, text: 'hello' }],
    wrapped: true,
  },
};

const paragraph = (words: string): Block => ({ inlines: [{ kind: 'text', text: words }], kind: 'paragraph' });

/** A document with a task, and closed details with a mark in them. */
const MARKDOWN: ViewerModel['body'] = {
  document: {
    all: false,
    colours: { ask: () => vi.fn(), runsOf: () => [], subscribe: () => vi.fn() },
    document: {
      blocks: [
        { items: [{ blocks: [paragraph('Boots')], task: true }], kind: 'list', start: null },
        {
          blocks: [{ inlines: [{ kind: 'footnote-ref', label: '1' }], kind: 'paragraph' }],
          kind: 'details',
          summary: [{ kind: 'text', text: 'More' }],
        },
      ],
      cut: false,
      frontMatter: [],
      outline: [],
    },
    follow: null,
    goTo: vi.fn(),
    name: 'a.md',
    outline: null,
    place: { keep: vi.fn(), now: () => ({ drawn: 1, top: 0 }) },
    press: vi.fn(),
    said: null,
    target: null,
  },
  kind: 'markdown',
};

const FIND: FindBarModel = {
  close: vi.fn(),
  label: 'Find',
  onFocus: () => vi.fn(),
  onKeyDown: vi.fn(),
  search: {
    next: vi.fn(),
    previous: vi.fn(),
    switches: [{ id: 'match-case', label: 'Match case', on: false, toggle: vi.fn() }],
  },
  setText: vi.fn(),
  state: null,
  text: '',
};

const KITS = [
  ['modern', Viewer],
  ['plain', plainKit.Viewer],
] as const;

describe('Viewer', () => {
  describe('negative cases', () => {
    it('one mode has no tab, and its body is the panel of none', () => {
      show();

      expect(screen.queryByRole('tab')).not.toBeInTheDocument();
      expect(screen.queryByRole('tabpanel')).not.toBeInTheDocument();
    });

    it.each(KITS)('%s: without a way back it has no button for it', (_, Kit) => {
      render(
        <I18nProvider core={dictionary} locale="en">
          <Kit model={model()} />
        </I18nProvider>,
      );

      expect(screen.queryByRole('button', { name: 'Back' })).toBeNull();
    });

    it('another file under the same mode has the focus that went with the one before', () => {
      const { rerender } = show({ body: MARKDOWN, viewer: 1 });
      const back = document.createElement('button');
      document.body.append(back);
      back.focus();
      back.remove();
      expect(document.body).toHaveFocus();

      rerender(viewerOf({ body: MARKDOWN, viewer: 2 }));

      expect(screen.getByRole('document')).toHaveFocus();
    });

    it('a text that comes takes no focus from a dialog or a tab', () => {
      const { rerender } = show({ body: { kind: 'opening' }, tabs: [tab('text', 'Text', true), tab('info', 'Info')] });
      screen.getByRole('tab', { name: 'Text' }).focus();

      rerender(viewerOf({ body: TEXT, tabs: [tab('text', 'Text', true), tab('info', 'Info')] }));

      expect(screen.getByRole('tab', { name: 'Text' })).toHaveFocus();
    });

    it('a click in the list of the encodings leaves the focus there, and Tab goes on from it', () => {
      show({ body: TEXT });
      const list = screen.getByRole('combobox', { name: 'Encoding' });
      list.focus();

      fireEvent.click(list, { detail: 1 });
      expect(list).toHaveFocus();
      fireEvent.keyDown(list, { key: 'Tab', shiftKey: true });

      expect(screen.getByRole('document')).toHaveFocus();
    });

    it('a click in the bar that searches leaves the focus in its field', () => {
      show({ body: TEXT, find: FIND });
      const field = screen.getByRole('searchbox', { name: 'Find' });
      field.focus();

      fireEvent.click(screen.getByRole('button', { name: 'Match case' }), { detail: 1 });

      expect(field).toHaveFocus();
    });

    it('draws no tabs for one mode', () => {
      show();

      expect(screen.queryByRole('tablist')).not.toBeInTheDocument();
    });

    it('a failed file shows why and its facts', () => {
      show({ body: { kind: 'failed', reason: 'The file is no longer there.' } });

      expect(screen.getByRole('alert')).toHaveTextContent('The file is no longer there.');
      expect(screen.getByRole('definition')).toHaveTextContent('a.txt');
    });

    it('an opening file has no body', () => {
      show({ body: { kind: 'opening' } });

      expect(screen.queryByRole('term')).not.toBeInTheDocument();
      expect(screen.queryByRole('alert')).not.toBeInTheDocument();
      expect(screen.getByRole('document')).toHaveTextContent('Reading…');
    });

    it('an empty place of the notes is no stop of Tab', () => {
      show();

      expect(screen.getByRole('status')).not.toHaveAttribute('tabindex');
    });

    it('without a place in a folder nothing is said of it', () => {
      show();

      expect(screen.queryByText(/ of /)).not.toBeInTheDocument();
      expect(screen.queryByRole('button', { name: 'Stop the slideshow' })).not.toBeInTheDocument();
    });

    it('the place is not said aloud at each step of a slideshow', () => {
      show({ place: { at: '2 of 7', marked: null }, slideshow: { stop: vi.fn() } });

      expect(said('2 of 7')).toHaveAttribute('aria-live', 'off');
    });

    it('a key in a dialog moves no focus of the viewer', () => {
      show();
      const dialog = document.createElement('dialog');
      const inside = document.createElement('button');

      dialog.append(inside);
      document.body.append(dialog);
      inside.focus();

      expect(fireEvent.keyDown(inside, { key: 'Tab' })).toBe(true);
      expect(inside).toHaveFocus();
      dialog.remove();
    });
  });

  describe('the quick view', () => {
    const linking: ViewerModel['body'] = {
      document: {
        ...MARKDOWN.document,
        document: {
          blocks: [
            {
              inlines: [{ here: 'a', inlines: [{ kind: 'text', text: 'here' }], kind: 'link', link: 0 }],
              kind: 'paragraph',
            },
            {
              inlines: [{ here: null, inlines: [{ kind: 'text', text: 'there' }], kind: 'link', link: 1 }],
              kind: 'paragraph',
            },
          ],
          cut: false,
          frontMatter: [],
          outline: [],
        },
        follow: null,
        goTo: null,
      },
      kind: 'markdown',
    };
    const reading: ViewerModel['body'] = {
      kind: 'text',
      rows: { ...TEXT.rows, foot: { ...TEXT.rows.foot, encoding: { ...TEXT.rows.foot.encoding, choose: null } } },
    };
    const page: ViewerModel['body'] = {
      kind: 'html',
      page: { address: 'view://localhost/t/f/a.html', quick: true, title: 'a.html' },
    };

    describe('negative cases', () => {
      it('the quick view has no field and no link to press', () => {
        show({ back: vi.fn(), body: linking, find: FIND, quick: true });

        expect(screen.getByText('here')).toBeInTheDocument();
        expect(screen.getByText('there')).toBeInTheDocument();
        expect(screen.queryByRole('link')).not.toBeInTheDocument();
        expect(screen.queryByRole('search')).not.toBeInTheDocument();
        expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
        expect(screen.queryByRole('button', { name: 'Back' })).not.toBeInTheDocument();
        expect(screen.queryByRole('button', { name: 'Close the viewer' })).not.toBeInTheDocument();
      });

      it('a footnote of its document is read and is nothing to press', () => {
        const noted: ViewerModel['body'] = {
          document: {
            ...MARKDOWN.document,
            document: {
              blocks: [
                { inlines: [{ kind: 'footnote-ref', label: '1' }], kind: 'paragraph' },
                { blocks: [paragraph('A map')], kind: 'footnote', label: '1' },
              ],
              cut: false,
              frontMatter: [],
              outline: [],
            },
            follow: null,
            goTo: null,
          },
          kind: 'markdown',
        };
        show({ body: noted, quick: true });

        expect(screen.getByText('A map')).toBeInTheDocument();
        expect(screen.getAllByText('1')).toHaveLength(2);
        expect(screen.queryByRole('button')).not.toBeInTheDocument();
      });

      it('its text says how it is read and offers no list', () => {
        show({ body: reading, quick: true });

        expect(screen.getByText('Encoding', { exact: false })).toHaveTextContent('UTF-8');
        expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
      });

      it('takes no focus, and a press in it is stopped', () => {
        show({ quick: true });

        expect(document.body).toHaveFocus();
        expect(fireEvent.mouseDown(screen.getByRole('document'))).toBe(false);
        expect(fireEvent.contextMenu(screen.getByRole('document'))).toBe(false);
      });

      it.each([
        ['no tab', []],
        ['one tab', [tab('info', 'Info', true)]],
      ])('keeps the place of the tabs with %s', (_, tabs) => {
        show({ body: { kind: 'opening' }, quick: true, tabs });

        // eslint-disable-next-line testing-library/no-node-access -- the header has no role, and it is its place that is asked
        expect(screen.getByRole('region').firstElementChild).toHaveClass('mk-viewer-header');
      });

      it('a page takes no place in the order of Tab', () => {
        show({ body: page, quick: true });

        expect(screen.getByTitle('a.html')).toHaveAttribute('tabindex', '-1');
        expect(screen.getByRole('document')).not.toHaveAttribute('tabindex');
      });
    });

    describe('positive cases', () => {
      it('is a region named by its file, with the tabs, the notes and the body', () => {
        const info = tab('info', 'Info', true);
        const hex = tab('hex', 'Hex');
        show({ notes: ['A note.'], quick: true, tabs: [hex, info] });
        const region = screen.getByRole('region', { name: 'Quick view of a.txt' });

        fireEvent.click(screen.getByRole('tab', { name: 'Hex' }));

        expect(region).toHaveAttribute('data-quick-view');
        expect(hex.select).toHaveBeenCalledOnce();
        expect(screen.getByRole('status')).toHaveTextContent('A note.');
        expect(screen.getByRole('definition')).toHaveTextContent('a.txt');
      });

      it('is named without a file when nothing can be shown', () => {
        show({ name: '', quick: true, tabs: [] });

        expect(screen.getByRole('region', { name: 'Quick view' })).toBeInTheDocument();
      });
    });
  });

  describe('positive cases', () => {
    it.each(KITS)('%s: a button goes back', (_, Kit) => {
      const back = vi.fn();
      render(
        <I18nProvider core={dictionary} locale="en">
          <Kit model={model({ back })} />
        </I18nProvider>,
      );

      fireEvent.click(screen.getByRole('button', { name: 'Back' }));

      expect(back).toHaveBeenCalledOnce();
    });

    it('a bar that searches takes part in Tab, and the text has the focus back as it closes', () => {
      const { rerender } = show({ body: TEXT, find: FIND });
      const field = screen.getByRole('searchbox', { name: 'Find' });

      fireEvent.keyDown(screen.getByRole('document'), { key: 'Tab', shiftKey: true });
      expect(screen.getByRole('button', { name: 'Close' })).toHaveFocus();
      field.focus();
      rerender(viewerOf({ body: TEXT, find: null }));

      expect(screen.getByRole('document')).toHaveFocus();
    });

    it('a text is the one document and has the focus the body had', () => {
      const { rerender } = show({ body: { kind: 'opening' } });
      expect(screen.getByRole('document')).toHaveFocus();

      rerender(viewerOf({ body: TEXT }));

      expect(screen.getByRole('document', { name: 'a.txt' })).toHaveTextContent('hello');
      expect(screen.getByRole('document')).toHaveFocus();
      rerender(viewerOf({ body: { kind: 'info', preview: null, quickLook: null } }));
      expect(screen.getByRole('document')).toHaveFocus();
    });

    it('is named, with the whole name in its title', () => {
      const name = `${'very-long-name-'.repeat(10)}.txt`;

      show({ name });

      expect(screen.getByRole('region', { name: 'Viewer' })).toBeInTheDocument();
      expect(screen.getByRole('heading', { level: 2, name })).toHaveAttribute('title', name);
    });

    it('the body has the focus when it opens', () => {
      show();

      expect(screen.getByRole('document')).toHaveFocus();
    });

    it.each([
      ['a text', TEXT, false],
      ['the info', { kind: 'info', preview: null, quickLook: null }, false],
      ['a text of the quick view', TEXT, true],
    ] as const)('a tab names the panel it shows, which is named by it: %s', (_, body, quick) => {
      show({ body, quick, tabs: [tab('text', 'Text', true), tab('info', 'Info')] });

      const panel = screen.getByRole('tabpanel', { name: 'Text' });

      for (const each of screen.getAllByRole('tab')) {
        expect(each).toHaveAttribute('aria-controls', panel.id);
      }
      expect(within(panel).getByRole('document')).toBeInTheDocument();
    });

    it('the arrows go through the tabs', () => {
      const tabs = [tab('markdown', 'Document', true), tab('text', 'Text'), tab('info', 'Info')];

      show({ tabs });

      expect(screen.getByRole('tablist', { name: 'Show as' })).toBeInTheDocument();
      expect(screen.getAllByRole('tab').map((one) => one.tabIndex)).toEqual([0, -1, -1]);

      fireEvent.keyDown(screen.getByRole('tab', { name: 'Document' }), { key: 'ArrowRight' });

      expect(screen.getByRole('tab', { name: 'Text' })).toHaveFocus();
      expect(tabs[1]?.select).toHaveBeenCalledTimes(1);

      fireEvent.keyDown(screen.getByRole('tab', { name: 'Document' }), { key: 'ArrowLeft' });

      expect(screen.getByRole('tab', { name: 'Info' })).toHaveFocus();
      expect(tabs[2]?.select).toHaveBeenCalledTimes(1);
    });

    it('Tab and Shift+Tab stay in the viewer', () => {
      show({ tabs: [tab('text', 'Text', true), tab('info', 'Info')] });
      const body = screen.getByRole('document');
      const close = screen.getByRole('button', { name: 'Close the viewer' });
      const selected = screen.getByRole('tab', { name: 'Text' });

      fireEvent.keyDown(body, { key: 'Tab' });
      expect(selected).toHaveFocus();
      fireEvent.keyDown(selected, { key: 'Tab' });
      expect(close).toHaveFocus();
      fireEvent.keyDown(close, { key: 'Tab' });
      expect(body).toHaveFocus();
      fireEvent.keyDown(body, { key: 'Tab', shiftKey: true });
      expect(close).toHaveFocus();
      close.blur();
      fireEvent.keyDown(document.body, { key: 'Tab', shiftKey: true });
      expect(selected).toHaveFocus();
    });

    it('the close button closes', () => {
      const close = vi.fn();

      show({ close });
      fireEvent.click(screen.getByRole('button', { name: 'Close the viewer' }));

      expect(close).toHaveBeenCalledTimes(1);
    });

    it('a note and a value with line breaks stay on one line', () => {
      show({ facts: [{ label: 'Points to', value: 'a\u2028b' }], notes: ['to “a\u2029b\nc”'] });

      expect(screen.getByRole('definition').textContent).toBe('a b');
      expect(screen.getByRole('status').textContent).toBe('to “a b c”');
    });

    it('says the place and the mark', () => {
      show({ place: { at: '2 of 7', marked: 'Selected' } });

      const place = said('2 of 7');

      expect(place).toHaveTextContent('2 of 7 Selected');
      expect(place).not.toHaveAttribute('aria-live');
    });

    it('a slideshow is stopped by its button, and the body has the focus again', () => {
      const stop = vi.fn();
      show({ place: { at: '2 of 7', marked: null }, slideshow: { stop } });
      const button = screen.getByRole('button', { name: 'Stop the slideshow' });
      expect(screen.getByText('Slideshow')).toBeInTheDocument();

      button.focus();
      fireEvent.click(button);

      expect(stop).toHaveBeenCalledTimes(1);
      expect(screen.getByRole('document')).toHaveFocus();
    });

    it('a table has the focus as it is drawn', () => {
      show({ body: TABLE });

      expect(screen.getByRole('grid', { name: 'Table of a.csv' })).toHaveFocus();
      expect(screen.queryByRole('document')).not.toBeInTheDocument();
    });

    it('a document has the focus as it is drawn, and Tab passes by the box of a task', () => {
      show({ body: MARKDOWN });
      const page = screen.getByRole('document', { name: 'a.md' });
      expect(page).toHaveFocus();
      expect(screen.getByRole('checkbox')).toBeDisabled();

      fireEvent.keyDown(page, { key: 'Tab' });

      expect(screen.getByText('More')).toHaveFocus();
    });

    it('a page has the focus as it is drawn, and Tab goes into it', () => {
      show({ body: { kind: 'html', page: { address: 'view://localhost/t/f/a.html', quick: false, title: 'a.html' } } });
      const sheet = screen.getByRole('document', { name: 'a.html' });
      expect(sheet).toHaveFocus();

      fireEvent.keyDown(sheet, { key: 'Tab' });

      expect(screen.getByTitle('a.html')).toHaveFocus();
    });

    it('Tab passes by what is in closed details', () => {
      show({ body: MARKDOWN });
      const inside = screen.getByRole('button', { hidden: true, name: '1' });
      // As the browser: what is not drawn takes no focus.
      vi.spyOn(inside, 'focus').mockImplementation(() => undefined);
      const summary = screen.getByText('More');
      summary.focus();

      fireEvent.keyDown(summary, { key: 'Tab' });

      expect(screen.getByRole('button', { name: 'Close the viewer' })).toHaveFocus();
    });

    it('a tree has the focus as it is drawn', () => {
      const [point, showRows] = [vi.fn(), vi.fn()];
      const tree = { all: false, cursor: 0, label: 'Tree of a.json', moves: 1, said: null, top: 0, total: 1 };
      show({ body: { kind: 'tree', tree: { ...tree, point, rowAt: () => null, showRows } } });

      expect(screen.getByRole('tree', { name: 'Tree of a.json' })).toHaveFocus();
      expect(screen.queryByRole('document')).not.toBeInTheDocument();
    });

    it.each(KITS)('%s: says what came of a press on what has no line of its own for it', (_, Kit) => {
      const viewed = (words: null | string): ReactElement => (
        <I18nProvider core={dictionary} locale="en">
          <Kit model={model({ body: { kind: 'opening' }, said: words })} />
        </I18nProvider>
      );
      const { rerender } = render(viewed(null));

      rerender(viewed('Quick Look could not be opened.'));

      expect(screen.getByText('Quick Look could not be opened.')).toHaveAttribute('aria-live', 'polite');
    });

    it('the notes are said', () => {
      show({ notes: ['The file changed and was read again.'] });

      expect(screen.getByRole('status')).toHaveTextContent('The file changed and was read again.');
    });
  });
});
