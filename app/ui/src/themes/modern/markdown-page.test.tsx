/* eslint-disable testing-library/no-container, testing-library/no-node-access -- most elements of a document have no
   role to be found by, and what is not there is told by its tag */
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Block, Document, Inline } from '../../ipc/bindings.generated';
import type { CodeBlock, CodeRunModel, DocumentModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { withLayout } from '../../test/layout';
import { plainKit } from '../../test/plain-kit';
import { MarkdownPage } from './markdown-page';

const KITS = [
  ['modern', MarkdownPage],
  ['plain', plainKit.MarkdownPage],
] as const;

const MARKUP = '<img src=x onerror=y>';

const said = (text: string): Inline[] => [{ kind: 'text', text }];
const paragraph = (text: string): Block => ({ inlines: said(text), kind: 'paragraph' });
const heading = (text: string, level = 1): Block => ({ anchor: text, inlines: said(text), kind: 'heading', level });
const code = (text: string, language: null | string = 'rust'): CodeBlock => ({ kind: 'code', language, text });
const item = (task: boolean | null, ...blocks: Block[]): { blocks: Block[]; task: boolean | null } => ({
  blocks,
  task,
});

const inlinesOf = (word: string): readonly Inline[] => [
  { kind: 'text', text: word },
  { kind: 'code', text: word },
  { kind: 'break' },
  ...(['strong', 'emphasis', 'strikethrough', 'sub', 'sup', 'key'] as const).map((style): Inline => ({
    inlines: said(word),
    kind: 'styled',
    style,
  })),
  { here: null, inlines: said(word), kind: 'link', link: 0 },
  { address: null, alt: word, kind: 'image' },
  { address: 'view://localhost/t/f/a.png', alt: word, kind: 'image' },
  { kind: 'footnote-ref', label: word },
];

const blocksOf = (word: string): readonly Block[] => [
  { anchor: word, inlines: [...inlinesOf(word)], kind: 'heading', level: 2 },
  { inlines: [...inlinesOf(word)], kind: 'paragraph' },
  { blocks: [paragraph(word)], kind: 'quote' },
  { items: [item(null, paragraph(word)), item(true, paragraph(word))], kind: 'list', start: null },
  { items: [item(false, paragraph(word))], kind: 'list', start: 7 },
  code(word),
  { align: ['centre', 'none'], head: [said(word), said(word)], kind: 'table', rows: [[said(word), said(word)]] },
  { blocks: [paragraph(word)], kind: 'footnote', label: word },
  { blocks: [paragraph(word)], kind: 'details', summary: said(word) },
  { kind: 'rule' },
];

const documentOf = (blocks: readonly Block[], over: Partial<Document> = {}): Document => ({
  blocks: [...blocks],
  cut: false,
  frontMatter: [],
  outline: [],
  ...over,
});

/** A line that is a link. */
const linking = (link: number, here: null | string = null): Block => ({
  inlines: [{ here, inlines: said('a link'), kind: 'link', link }],
  kind: 'paragraph',
});

const NOTHING = (): void => undefined;
const NO_RUNS: readonly CodeRunModel[] = [];

const modelOf = (blocks: readonly Block[], over: Partial<DocumentModel> = {}): DocumentModel => ({
  all: false,
  colours: { ask: () => NOTHING, runsOf: () => NO_RUNS, subscribe: () => NOTHING },
  document: documentOf(blocks),
  follow: null,
  goTo: vi.fn(),
  name: 'readme.md',
  outline: null,
  place: { keep: vi.fn(), now: () => ({ drawn: 0, top: 0 }) },
  press: vi.fn(),
  said: null,
  target: null,
  ...over,
});

const drawn = (
  model: DocumentModel,
  Page: (typeof KITS)[number][1] = MarkdownPage,
): {
  readonly container: HTMLElement;
  readonly draw: (next: DocumentModel) => void;
  readonly unmount: () => void;
} => {
  const { container, rerender, unmount } = render(<Page model={model} />, {
    wrapper: ({ children }) => (
      <I18nProvider core={dictionary} locale="en">
        {children}
      </I18nProvider>
    ),
  });

  return {
    container,
    draw: (next): void => {
      rerender(<Page model={next} />);
    },
    unmount,
  };
};

const page = (): HTMLElement => screen.getByRole('document', { name: 'readme.md' });

/** What the browser is asked to tell when it is seen; `see` says that all of it is, or that nothing is. */
type Watcher = { readonly see: (isSeen: boolean) => void };

/** A heading that is gone to, once. */
const targetOf = (block: number): NonNullable<DocumentModel['target']> => {
  let isLeft = true;

  return {
    block,
    take: (): boolean => {
      const was = isLeft;
      isLeft = false;

      return was;
    },
  };
};

const watchers = new Set<Watcher & { readonly targets: Set<Element> }>();

class MadeObserver {
  private readonly made: Watcher & { readonly targets: Set<Element> };

  constructor(told: (entries: readonly { readonly isIntersecting: boolean }[]) => void) {
    this.made = {
      see: (isSeen): void => {
        told([{ isIntersecting: isSeen }]);
      },
      targets: new Set(),
    };
    watchers.add(this.made);
  }

  disconnect(): void {
    watchers.delete(this.made);
  }

  observe(element: Element): void {
    this.made.targets.add(element);
  }
}

/** Says that what `matches` names is in view now, or that it is not. */
const see = (matches: string, isSeen = true): void => {
  act(() => {
    for (const { see: tell, targets } of Array.from(watchers)) {
      if ([...targets].some((element) => element.matches(matches))) {
        tell(isSeen);
      }
    }
  });
};

const frames: FrameRequestCallback[] = [];

/** Runs the frames asked for until there are none; how many there were. */
const runFrames = (): number => {
  let count = 0;

  while (frames.length > 0) {
    count += 1;
    act(() => {
      frames.shift()?.(0);
    });
  }

  return count;
};

const runFrame = (): void => {
  act(() => {
    frames.shift()?.(0);
  });
};

const scrollTo = (top: number): void => {
  page().scrollTop = top;
  fireEvent.scroll(page());
};

const longModel = (over: Partial<DocumentModel> = {}): DocumentModel =>
  modelOf(
    Array.from({ length: 5_000 }, (_, at) => paragraph(`block ${String(at)}`)),
    over,
  );

const resized = new Set<() => void>();

/** Has every box say that it is `width` wide in a place of 100, or not, and tells those that are drawn. */
const withWidth = (width: number): void => {
  vi.stubGlobal(
    'ResizeObserver',
    class {
      private readonly told: () => void;

      constructor(told: () => void) {
        this.told = told;
      }

      disconnect(): void {
        resized.delete(this.told);
      }

      observe(): void {
        resized.add(this.told);
        this.told();
      }
    },
  );
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(100);
  vi.spyOn(HTMLElement.prototype, 'scrollWidth', 'get').mockReturnValue(width);
  act(() => {
    for (const tell of resized) {
      tell();
    }
  });
};

const shown = vi.fn<(this: Element) => void>();

beforeEach(() => {
  vi.stubGlobal('IntersectionObserver', MadeObserver);
  vi.stubGlobal('requestAnimationFrame', (run: FrameRequestCallback) => frames.push(run));
  vi.stubGlobal('cancelAnimationFrame', () => {
    frames.length = 0;
  });
  vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
    shown.call(this);
  });
});

afterEach(() => {
  window.getSelection()?.removeAllRanges();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  shown.mockReset();
  watchers.clear();
  frames.length = 0;
});

describe('MarkdownPage', () => {
  describe('negative cases', () => {
    describe.each(KITS)('in the %s kit', (_, Page) => {
      it('markup in every text is drawn as text', () => {
        const { container } = drawn(
          modelOf(blocksOf(MARKUP), {
            document: documentOf(blocksOf(MARKUP), { frontMatter: [[MARKUP, MARKUP]] }),
          }),
          Page,
        );

        // The two pictures that have an address, by the same two that name none.
        expect([...container.querySelectorAll('img')].map((image) => image.getAttribute('src'))).toEqual([
          'view://localhost/t/f/a.png',
          'view://localhost/t/f/a.png',
        ]);
        expect(container.querySelector('[onerror]')).toBeNull();
        expect(screen.getAllByText(MARKUP).length).toBeGreaterThan(20);
      });

      it('a picture without an address shows its words', () => {
        const { container } = drawn(
          modelOf([{ inlines: [{ address: null, alt: 'A boat', kind: 'image' }], kind: 'paragraph' }]),
          Page,
        );

        expect(container.querySelector('img')).toBeNull();
        expect(page()).toHaveTextContent('Picture not shown');
        expect(page()).toHaveTextContent('A boat');
      });

      it('a picture that does not load shows its words', () => {
        const { container } = drawn(
          modelOf([
            { inlines: [{ address: 'view://localhost/t/f/a.png', alt: 'A boat', kind: 'image' }], kind: 'paragraph' },
          ]),
          Page,
        );

        fireEvent.error(screen.getByRole('img', { name: 'A boat' }));

        expect(container.querySelector('img')).toBeNull();
        expect(page()).toHaveTextContent('Picture not shown');
        expect(page()).toHaveTextContent('A boat');
      });

      it("the web view's own menu does not open on a picture, and opens on its text", () => {
        drawn(
          modelOf([
            { inlines: [{ address: 'view://localhost/t/f/a.png', alt: 'A boat', kind: 'image' }], kind: 'paragraph' },
            paragraph('words'),
          ]),
          Page,
        );

        expect(fireEvent.contextMenu(screen.getByRole('img', { name: 'A boat' }))).toBe(false);
        expect(fireEvent.contextMenu(screen.getByText('words'))).toBe(true);
      });

      it('a link has no address, whatever it is', () => {
        drawn(modelOf([linking(0), linking(1, 'one')], { follow: vi.fn() }), Page);

        expect(screen.getAllByRole('link')).toHaveLength(2);
        expect(page().querySelector('a, area, [href], [data-link], [title], form')).toBeNull();
      });

      it('a link that nobody follows is text', () => {
        drawn(modelOf([linking(0)]), Page);

        expect(page()).toHaveTextContent('a link');
        expect(screen.queryByRole('link')).toBeNull();
      });

      it('a link into the document asks for nothing outside of it', () => {
        const [follow, goTo] = [vi.fn(), vi.fn()];
        drawn(modelOf([linking(3, 'one')], { follow, goTo }), Page);

        fireEvent.click(screen.getByRole('link'));

        expect([follow.mock.calls, goTo.mock.calls]).toEqual([[], [['one']]]);
      });

      it('a press that ends with a selection follows nothing', () => {
        const follow = vi.fn();
        drawn(modelOf([linking(7)], { follow }), Page);
        const link = screen.getByRole('link');

        fireEvent.mouseDown(link);
        window.getSelection()?.selectAllChildren(link);
        fireEvent.click(link);

        expect(follow).not.toHaveBeenCalled();
      });

      it('a link in a summary does not open the details', () => {
        const follow = vi.fn();
        const summary: Inline[] = [{ here: null, inlines: said('a link'), kind: 'link', link: 7 }];
        drawn(modelOf([{ blocks: [], kind: 'details', summary }], { follow }), Page);

        expect(fireEvent.click(screen.getByRole('link'))).toBe(false);

        expect(follow.mock.calls).toEqual([[7]]);
      });

      it('a mark of a footnote inside a link is no button', () => {
        const inlines: Inline[] = [...said('a link'), { kind: 'footnote-ref', label: '1' }];
        drawn(
          modelOf([{ inlines: [{ here: null, inlines, kind: 'link', link: 0 }], kind: 'paragraph' }], {
            follow: vi.fn(),
          }),
          Page,
        );

        expect(within(screen.getByRole('link')).queryByRole('button')).toBeNull();
        expect(screen.getByRole('link')).toHaveTextContent('a link1');
      });
    });

    it('nested blocks and rows are counted, so no list and no table is drawn whole at once', () => {
      drawn(
        modelOf([
          {
            items: Array.from({ length: 500 }, (_, at) => item(null, paragraph(`item ${String(at)}`))),
            kind: 'list',
            start: null,
          },
          paragraph('after'),
        ]),
      );

      expect(screen.getAllByRole('listitem').length).toBeLessThanOrEqual(60);
      expect(screen.queryByText('after')).toBeNull();
    });

    it('a very long text is drawn a part at a time', () => {
      const { container } = drawn(modelOf([code('a line\n'.repeat(1_000_000), null)]));

      expect(container.textContent.length).toBeLessThan(500_000);
    });

    describe('on the way to a place further down', () => {
      it.each([
        [
          'a scroll',
          { drawn: 0, top: 0 },
          (): void => {
            scrollTo(50);
          },
        ],
        [
          'a key',
          { drawn: 0, top: 0 },
          (): void => {
            fireEvent.keyDown(page(), { key: 'Home' });
          },
        ],
        [
          'a press',
          { drawn: 0, top: 0 },
          (): void => {
            fireEvent.mouseDown(page());
          },
        ],
      ])('%s ends the way to a heading', (_, place, later) => {
        const model = longModel({ place: { keep: vi.fn(), now: () => place } });
        const { draw } = drawn(model);
        draw({ ...model, target: targetOf(4_000) });
        runFrame();

        later();
        runFrames();

        expect(shown).not.toHaveBeenCalled();
        expect(screen.queryByText('block 4000')).toBeNull();
      });

      it('a key ends the way to the end', () => {
        drawn(longModel());
        fireEvent.keyDown(page(), { key: 'End' });
        runFrame();

        fireEvent.keyDown(page(), { key: 'Home' });
        runFrames();

        expect(screen.queryByText('block 4999')).toBeNull();
      });

      it('a scroll ends the way to the place kept, and is kept itself', () => {
        const keep = vi.fn();
        drawn(longModel({ place: { keep, now: () => ({ drawn: 80, top: 9_000 }) } }));
        runFrame();

        scrollTo(40);
        runFrames();

        expect(page().scrollTop).toBe(40);
        expect(keep).toHaveBeenLastCalledWith({ drawn: expect.any(Number) as number, top: 40 });
      });

      it('Home at the top ends the way to the place kept, which is the top then', () => {
        const keep = vi.fn();
        drawn(longModel({ place: { keep, now: () => ({ drawn: 80, top: 9_000 }) } }));
        runFrame();

        fireEvent.keyDown(page(), { key: 'Home' });
        runFrames();

        expect(page().scrollTop).toBe(0);
        expect(keep).toHaveBeenLastCalledWith({ drawn: expect.any(Number) as number, top: 0 });
      });

      it('a key that only goes with others, a held one and a scroll that moved nothing end no way', () => {
        const keep = vi.fn();
        drawn(longModel({ place: { keep, now: () => ({ drawn: 80, top: 9_000 }) } }));
        runFrame();

        fireEvent.keyDown(page(), { key: 'Meta' });
        fireEvent.keyDown(page(), { key: 'Enter', repeat: true });
        fireEvent.scroll(page());
        expect(keep).not.toHaveBeenCalled();
        runFrames();

        expect(page().scrollTop).toBe(9_000);
      });

      it('a scroll that went on before End was pressed does not end the way', () => {
        drawn(longModel());
        scrollTo(100);
        fireEvent.keyDown(page(), { key: 'End' });

        scrollTo(140);
        runFrames();

        expect(screen.getByText('block 4999')).toBeInTheDocument();
      });
    });

    it('a heading that was gone to is not gone to by a page drawn anew', () => {
      const model = longModel({ place: { keep: vi.fn(), now: () => ({ drawn: 1, top: 200 }) }, target: targetOf(1) });
      const { unmount } = drawn(model);
      expect(shown).toHaveBeenCalledOnce();
      unmount();

      drawn(model);
      runFrames();

      expect(shown).toHaveBeenCalledOnce();
      expect(page().scrollTop).toBe(200);
    });

    it('a narrow table and narrow code are no stops of Tab', () => {
      withWidth(100);
      const { container } = drawn(modelOf(blocksOf('word')));

      expect(container.querySelectorAll('.mk-md-code[tabindex], .mk-md-table[tabindex]')).toHaveLength(0);
      expect(screen.queryByRole('group', { name: 'Code' })).toBeNull();
    });

    it('code out of view is asked for no more', () => {
      const leave = vi.fn();
      const ask = vi.fn<DocumentModel['colours']['ask']>(() => leave);
      drawn(modelOf([code('one')], { colours: { ...modelOf([]).colours, ask } }));

      see('pre', false);
      expect(ask).not.toHaveBeenCalled();
      see('pre');
      see('pre', false);

      expect([ask.mock.calls.length, leave.mock.calls.length]).toEqual([1, 1]);
    });

    it('code that is not in view has no colours asked for', () => {
      const ask = vi.fn<DocumentModel['colours']['ask']>(() => NOTHING);
      const colours = { ...modelOf([]).colours, ask };

      drawn(modelOf([code('one'), code('two')], { colours }));
      expect(ask).not.toHaveBeenCalled();
    });

    it('a code block that is gone is asked for no more', () => {
      const leave = vi.fn();
      const colours = { ...modelOf([]).colours, ask: vi.fn(() => leave) };
      const { draw } = drawn(modelOf([code('one')], { colours }));

      see('pre');
      expect(leave).not.toHaveBeenCalled();
      draw(modelOf([paragraph('two')], { colours }));

      expect(leave).toHaveBeenCalledOnce();
    });
  });

  describe('positive cases', () => {
    describe.each(KITS)('in the %s kit', (_, Page) => {
      it('draws each block', () => {
        const { container } = drawn(modelOf(blocksOf('word')), Page);
        const has = (selector: string): number => container.querySelectorAll(selector).length;

        expect(screen.getByRole('heading', { level: 3 })).toHaveTextContent('word');
        expect([has('blockquote'), has('ul > li'), has('ol[start="7"] > li'), has('pre code'), has('hr')]).toEqual([
          1, 2, 1, 1, 1,
        ]);
        expect(screen.getAllByRole('columnheader')).toHaveLength(2);
        expect(screen.getAllByRole('cell')).toHaveLength(2);
        expect(has('details > summary')).toBe(1);
        expect(screen.getByRole('checkbox', { name: 'Done' })).toBeChecked();
        expect(screen.getByRole('checkbox', { name: 'Done' })).toBeDisabled();
        expect(screen.getByRole('checkbox', { name: 'Not done' })).not.toBeChecked();
      });

      it('draws each part of a line', () => {
        const { container } = drawn(modelOf([{ inlines: [...inlinesOf('word')], kind: 'paragraph' }]), Page);

        for (const tag of ['code', 'br', 'strong', 'em', 'del', 'sub', 'sup', 'kbd', 'img']) {
          expect(container.querySelector(`p ${tag}`)).not.toBeNull();
        }
        expect(screen.getByRole('img', { name: 'word' })).toHaveAttribute('loading', 'lazy');
      });

      it('a heading is a level lower and never below the sixth', () => {
        drawn(modelOf([1, 2, 3, 4, 5, 6].map((level) => heading(`h${String(level)}`, level))), Page);

        expect(screen.getAllByRole('heading').map(({ tagName }) => tagName)).toEqual([
          'H2',
          'H3',
          'H4',
          'H5',
          'H6',
          'H6',
        ]);
      });

      it('the names and values at the start are a table above', () => {
        drawn(modelOf([], { document: documentOf([], { frontMatter: [['title', 'A walk']] }) }), Page);

        expect(screen.getByRole('rowheader', { name: 'title' })).toBeVisible();
        expect(screen.getByRole('cell', { name: 'A walk' })).toBeVisible();
      });

      it('the outline goes to its headings and takes the focus', () => {
        const restore = withLayout({ height: 240 });
        const go = vi.fn();
        const blocks = [heading('One'), heading('Two', 2)];
        const { draw } = drawn(modelOf(blocks), Page);

        draw(
          modelOf(blocks, {
            outline: [
              { go: vi.fn(), level: 1, text: 'One' },
              { go, level: 2, text: 'Two' },
            ],
          }),
        );
        const outline = screen.getByRole('listbox', { name: 'Outline' });
        fireEvent.click(within(outline).getByRole('option', { name: 'Two' }));

        expect(outline).toHaveFocus();
        expect(go).toHaveBeenCalledOnce();
        restore();
      });

      it('a press follows a link by its number', () => {
        const [follow, goTo] = [vi.fn(), vi.fn()];
        drawn(modelOf([linking(0), linking(7)], { follow, goTo }), Page);

        fireEvent.click(screen.getAllByRole('link')[1] ?? page());

        expect([follow.mock.calls, goTo.mock.calls]).toEqual([[[7]], []]);
      });

      it('a press on a link inside of what was selected before follows it', () => {
        const follow = vi.fn();
        drawn(modelOf([linking(7)], { follow }), Page);
        const link = screen.getByRole('link');

        window.getSelection()?.selectAllChildren(page());
        fireEvent.mouseDown(link);
        fireEvent.click(link);

        expect(follow.mock.calls).toEqual([[7]]);
      });

      it('Enter follows a link, once however long it is held, and no other key does', () => {
        const follow = vi.fn();
        drawn(modelOf([linking(7)], { follow }), Page);
        const link = screen.getByRole('link');
        expect(link).toHaveAttribute('tabindex', '0');

        fireEvent.keyDown(link, { key: ' ' });
        fireEvent.keyDown(link, { key: 'o' });
        fireEvent.keyDown(link, { key: 'Enter' });
        fireEvent.keyDown(link, { key: 'Enter', repeat: true });

        expect(follow.mock.calls).toEqual([[7]]);
      });

      it('says what came of a copy', () => {
        drawn(modelOf([paragraph('a')], { said: 'Copied' }), Page);

        expect(screen.getByText('Copied')).toHaveAttribute('aria-live', 'polite');
      });
    });

    it('draws 60 blocks at first and 60 more each time its end is seen', () => {
      drawn(modelOf(Array.from({ length: 150 }, (_, at) => paragraph(`block ${String(at)}`))));
      const count = (): number => page().querySelectorAll('p').length;

      expect(count()).toBe(60);
      see('[data-end]');
      expect(count()).toBe(120);
      see('[data-end]');
      expect(count()).toBe(150);
      expect(page().querySelector('[data-end]')).toBeNull();
    });

    it('a target further down draws up to it, a part each frame, and then shows it', () => {
      const blocks = Array.from({ length: 5_000 }, (_, at) => paragraph(`block ${String(at)}`));
      const { draw } = drawn(modelOf(blocks));
      const document = documentOf(blocks);

      draw(modelOf(blocks, { document, target: targetOf(4_000) }));
      expect(shown).not.toHaveBeenCalled();
      const count = runFrames();

      expect(count).toBeGreaterThan(1);
      expect(shown.mock.contexts).toEqual([screen.getByText('block 4000')]);
    });

    it('a target that is drawn is shown at once, and again when it is asked for again', () => {
      const model = modelOf([heading('One'), heading('Two')]);
      const { draw } = drawn(model);

      draw({ ...model, target: targetOf(1) });
      draw({ ...model, target: targetOf(1) });

      expect(shown.mock.contexts).toEqual([screen.getByText('Two'), screen.getByText('Two')]);
    });

    it('a wide table and wide code take the focus and have a name', () => {
      withWidth(400);
      drawn(modelOf([code('a long line'), ...blocksOf('word').filter(({ kind }) => kind === 'table')]));

      expect(screen.getByRole('group', { name: 'Code' })).toHaveAttribute('tabindex', '0');
      const table = screen.getByRole('group', { name: 'Table' });
      expect(table).toHaveAttribute('tabindex', '0');

      expect(fireEvent.keyDown(table, { key: 'ArrowRight' })).toBe(false);
      expect(table.scrollLeft).toBe(40);
      expect(fireEvent.keyDown(table, { key: 'ArrowRight', metaKey: true })).toBe(true);
      expect(fireEvent.keyDown(table, { key: 'ArrowDown' })).toBe(true);
      expect(table.scrollLeft).toBe(40);
    });

    it('wide code that has the focus stays a stop while it fits, until the focus leaves', () => {
      withWidth(400);
      drawn(modelOf([code('a long line')]));
      const box = screen.getByRole('group', { name: 'Code' });
      act(() => {
        box.focus();
      });

      withWidth(100);
      expect(box).toHaveFocus();
      expect(box).toHaveAttribute('tabindex', '0');
      act(() => {
        box.blur();
      });

      expect(box).not.toHaveAttribute('tabindex');
    });

    it('Home and End in wide code are those of the page', () => {
      withWidth(400);
      drawn(modelOf([code('a long line'), paragraph('a')]));
      const box = screen.getByRole('group', { name: 'Code' });
      vi.spyOn(page(), 'scrollHeight', 'get').mockReturnValue(3_000);
      box.scrollLeft = 80;

      expect(fireEvent.keyDown(box, { key: 'End' })).toBe(false);
      expect(page().scrollTop).toBe(3_000);
      expect(fireEvent.keyDown(box, { key: 'Home' })).toBe(false);

      expect([page().scrollTop, box.scrollLeft]).toEqual([0, 80]);
      expect(fireEvent.keyDown(box, { key: 'End', shiftKey: true })).toBe(true);
    });

    it('End goes to the end of the document and not of what is drawn', () => {
      drawn(modelOf(Array.from({ length: 2_000 }, (_, at) => paragraph(`block ${String(at)}`))));

      expect(fireEvent.keyDown(page(), { key: 'End' })).toBe(false);
      runFrames();
      expect(screen.getByText('block 1999')).toBeInTheDocument();

      // The browser's own is enough from now on.
      expect(fireEvent.keyDown(page(), { key: 'End' })).toBe(true);
    });

    it('begins where it was and keeps where it is', () => {
      const keep = vi.fn();
      const blocks = Array.from({ length: 500 }, (_, at) => paragraph(`block ${String(at)}`));
      drawn(modelOf(blocks, { place: { keep, now: () => ({ drawn: 3, top: 700 }) } }));

      runFrames();
      expect(page().scrollTop).toBe(700);
      page().scrollTop = 900;
      fireEvent.scroll(page());

      expect(keep).toHaveBeenLastCalledWith({ drawn: expect.any(Number) as number, top: 900 });
    });

    it('↓, End and Enter go through the outline', () => {
      const go = vi.fn();
      const restore = withLayout({ height: 240 });
      const outline = Array.from({ length: 1_000 }, (_, at) => ({
        go: (): void => {
          go(at);
        },
        level: 1,
        text: `Heading ${String(at)}`,
      }));
      drawn(modelOf([heading('One')], { outline }));
      const list = screen.getByRole('listbox', { name: 'Outline' });

      expect(within(list).getAllByRole('option').length).toBeLessThan(40);
      fireEvent.keyDown(list, { key: 'ArrowDown' });
      fireEvent.keyDown(list, { key: 'Enter' });
      fireEvent.keyDown(list, { key: 'End' });
      fireEvent.keyDown(list, { key: 'Enter' });

      expect(go.mock.calls).toEqual([[1], [999]]);
      expect(within(list).getByRole('option', { selected: true })).toHaveTextContent('Heading 999');
      restore();
    });

    it('the focus goes back to the document once the outline is closed', () => {
      const model = modelOf([heading('One')]);
      const { draw } = drawn({ ...model, outline: [{ go: vi.fn(), level: 1, text: 'One' }] });

      draw(model);

      expect(page()).toHaveFocus();
    });

    it('a mark of a footnote goes to its text and back, without an address', () => {
      const { container } = drawn(
        modelOf([
          { inlines: [{ kind: 'footnote-ref', label: 'n' }], kind: 'paragraph' },
          { blocks: [paragraph('The note')], kind: 'footnote', label: 'n' },
        ]),
      );
      const [mark, back] = screen.getAllByRole('button', { name: 'n' });

      fireEvent.click(mark as HTMLElement);
      expect(shown.mock.contexts.at(-1)).toHaveTextContent('The note');
      fireEvent.click(back as HTMLElement);

      expect(shown.mock.contexts.at(-1)).toBe(mark);
      expect(container.querySelector('[href]')).toBeNull();
    });

    it('Enter on a link in the words of the details is the link’s', () => {
      const summary: Inline[] = [{ here: null, inlines: said('a link'), kind: 'link', link: 0 }];
      const { container } = drawn(modelOf([{ blocks: [], kind: 'details', summary }], { follow: vi.fn() }));

      fireEvent.keyDown(screen.getByRole('link'), { key: 'Enter' });

      expect(container.querySelector('details')).not.toHaveAttribute('open');
    });

    it('Enter and Space open the details', () => {
      const { container } = drawn(modelOf([{ blocks: [paragraph('inside')], kind: 'details', summary: said('More') }]));
      const details = container.querySelector('details') as HTMLDetailsElement;

      fireEvent.keyDown(screen.getByText('More'), { key: 'Enter' });
      expect(details.open).toBe(true);
      fireEvent.keyDown(screen.getByText('More'), { key: ' ' });
      expect(details.open).toBe(false);
    });

    it('code in view is asked for and drawn in its colours', () => {
      const block = code('let a\nlet b');
      const listeners = new Set<() => void>();
      let runs = NO_RUNS;
      const ask = vi.fn<DocumentModel['colours']['ask']>(() => NOTHING);
      const { container } = drawn(
        modelOf([block], {
          colours: {
            ask,
            runsOf: () => runs,
            subscribe: (changed): (() => void) => {
              listeners.add(changed);

              return NOTHING;
            },
          },
        }),
      );

      see('pre');
      expect(ask).toHaveBeenCalledExactlyOnceWith(block);
      runs = [
        { classes: 'tok-keyword', from: 0, to: 3 },
        { classes: 'tok-keyword', from: 6, to: 9 },
      ];
      act(() => {
        for (const changed of listeners) {
          changed();
        }
      });

      expect([...container.querySelectorAll('.tok-keyword')].map(({ textContent }) => textContent)).toEqual([
        'let',
        'let',
      ]);
      expect(container.querySelector('pre')?.textContent).toBe('let a\nlet b');
    });
  });
});
