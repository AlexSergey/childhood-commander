import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { type ReactElement } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { FindQuery, FindState, KeyBinding, ViewerView } from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';
import type { SlidingText } from './sliding-text';

import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import {
  hexBody,
  htmlView,
  markdownView,
  snapshot,
  tableView,
  text,
  textBody,
  treeView,
  viewerView,
} from '../test/fixtures';
import { plainKit } from '../test/plain-kit';
import { useFind } from './use-find';
import { useViewerKeys } from './use-viewer-keys';

const keymap: KeyBinding[] = [
  {
    chord: { key: 'Backspace', modifiers: ['command'] },
    command: { action: 'file-operations.trash', kind: 'run-action' },
  },
  { chord: { key: 'F7', modifiers: [] }, command: { action: 'file-operations.create-folder', kind: 'run-action' } },
  { chord: { key: 'd', modifiers: ['command'] }, command: { kind: 'view' } },
  { chord: { key: 'x', modifiers: [] }, command: { kind: 'view' } },
];
const viewerKeymap: KeyBinding[] = [
  { chord: { key: 'Escape', modifiers: [] }, command: { act: 'close', kind: 'viewer' } },
  { chord: { key: 'f', modifiers: ['command'] }, command: { act: 'find', kind: 'viewer' } },
  { chord: { key: 'g', modifiers: ['command'] }, command: { act: 'find-next', kind: 'viewer' } },
  { chord: { key: 'g', modifiers: ['shift', 'command'] }, command: { act: 'find-previous', kind: 'viewer' } },
  { chord: { key: 'l', modifiers: ['command'] }, command: { act: 'go-to', kind: 'viewer' } },
  { chord: { key: 'w', modifiers: [] }, command: { act: 'wrap', kind: 'viewer' } },
];

const TEXT: ViewerView = { ...viewerView, body: textBody(), mode: 'text', modes: ['text', 'info'] };
const HEX: ViewerView = { ...viewerView, body: hexBody(), mode: 'hex', modes: ['text', 'hex', 'info'] };
const ofNeedle: FindQuery = { how: 'text', matchCase: false, text: 'needle', wholeWords: false };

const forgetGoTo = vi.fn();
const awaitGoTo = vi.fn(() => ({ asked: 9, forget: forgetGoTo }));

type BeginFind = SlidingText['beginFind'];

/** The text has nothing to tell the core before the search, whose number is 7. */
const begins: BeginFind = () => ({ asked: 7, begun: Promise.resolve(true) });

const Shown = ({
  beginFind,
  view,
}: {
  readonly beginFind: BeginFind;
  readonly view: ViewerView;
}): null | ReactElement => {
  const model = useFind(view, beginFind, awaitGoTo);

  useViewerKeys({ paused: false });

  return model === null ? null : <plainKit.FindBar model={model} />;
};

type Mounted = { readonly show: (view: ViewerView) => void; readonly store: CoreStore };

/** The core takes a number and refuses anything else to go to, in the words of the mode. */
const answer =
  (words: string) =>
  ({ request }: Readonly<Record<string, unknown>>): null => {
    const { kind, text: typed } = request as { kind: string; text?: string };

    return kind === 'go-to' && !/^\d+$/u.test(typed ?? '') ? refuse('go-to-refused', text(words)) : null;
  };

const mounted = (view: ViewerView = TEXT, beginFind: BeginFind = begins): Mounted => {
  mockCore({
    viewer: answer(view.mode === 'hex' ? 'core.viewer.go-to.refused-bytes' : 'core.viewer.go-to.refused'),
  });
  const store = storeWith({ ...snapshot, keymap, viewer: view, viewerKeymap });
  const { rerender } = render(<Shown beginFind={beginFind} view={view} />, { wrapper: coreWrapper(store) });

  return {
    show: (next): void => {
      rerender(<Shown beginFind={beginFind} view={next} />);
    },
    store,
  };
};

const field = (): HTMLInputElement => screen.getByRole('searchbox', { name: 'Find' });
const requests = (): readonly unknown[] => calls().map(({ args }) => (args as { request: unknown }).request);
const press = (key: string, init: KeyboardEventInit = {}, target: HTMLElement = document.body): boolean =>
  !fireEvent.keyDown(target, { key, ...init });
const switches = (): readonly (null | string)[] =>
  screen
    .getAllByRole('button', { name: /^(?:Bytes|Match case|Regular expression|Whole words)$/u })
    .map(({ textContent }) => textContent);
const flush = (): Promise<void> => act(() => Promise.resolve());

/** ⌘F, and `typed` in the field. */
const opened = async (typed = ''): Promise<void> => {
  press('f', { metaKey: true });
  await screen.findByRole('searchbox');
  if (typed !== '') {
    fireEvent.change(field(), { target: { value: typed } });
  }
};
const found = (state: FindState, query = ofNeedle): ViewerView => ({ ...TEXT, find: { query, state } });
const foundAt = (offset: number): FindState => ({ column: 0, kind: 'found', offset, to: { column: 6, offset } });
const findOf = (over: object = {}): object => ({
  asked: 7,
  back: false,
  kind: 'find',
  query: ofNeedle,
  viewer: 1,
  ...over,
});

const REFUSED = 'Type a line, a part such as 50%, or an offset such as 0x1F00.';
const place = (): HTMLInputElement => screen.getByRole('searchbox', { name: 'Line, part or offset' });

/** ⌘L, and `typed` in the field. */
const goingTo = async (typed: string): Promise<void> => {
  press('l', { metaKey: true });
  await screen.findByRole('searchbox', { name: 'Line, part or offset' });
  fireEvent.change(place(), { target: { value: typed } });
};
const goToOf = (typed: string): object => ({ asked: 9, kind: 'go-to', text: typed, viewer: 1 });

const execCommand = vi.fn(() => true);

beforeEach(() => {
  execCommand.mockClear();
  awaitGoTo.mockClear();
  forgetGoTo.mockClear();
  Object.defineProperty(document, 'execCommand', { configurable: true, value: execCommand });
});

afterEach(() => {
  Reflect.deleteProperty(document, 'execCommand');
});

describe('useFind', () => {
  describe('negative cases', () => {
    it('there is no bar over a document, and Escape and ⌘L do nothing of it', () => {
      mounted(markdownView([]));

      press('l', { metaKey: true });
      expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
      press('Escape');

      expect(requests()).toEqual([{ kind: 'close' }]);
    });

    it('a table has no place to go to: the bar that goes to one is none over it', async () => {
      const { show } = mounted();
      press('l', { metaKey: true });
      expect(await screen.findByRole('searchbox')).toBeInTheDocument();

      show(tableView());

      expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
    });

    it('nor has a tree', async () => {
      const { show } = mounted();
      press('l', { metaKey: true });
      expect(await screen.findByRole('searchbox')).toBeInTheDocument();

      show(treeView());

      expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
    });

    it.each([
      ['a table', tableView()],
      ['a tree', treeView()],
    ])('Escape closes %s at once when the bar of a place was left open over the text', async (_, view) => {
      const { show, store } = mounted();
      press('l', { metaKey: true });
      expect(await screen.findByRole('searchbox')).toBeInTheDocument();
      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: view });
      });
      show(view);

      press('Escape');

      expect(requests()).toEqual([{ kind: 'close' }]);
    });

    it('has no bar until it is asked for, nor over what is no text', async () => {
      const { show } = mounted({ ...TEXT, body: { kind: 'opening' } });

      press('f', { metaKey: true });
      await flush();
      show(TEXT);

      expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
    });

    it('sends nothing while the text is typed and a switch is turned', async () => {
      mounted();
      await opened('needle');

      fireEvent.click(screen.getByRole('button', { name: 'Match case' }));
      fireEvent.click(screen.getByRole('button', { name: 'Regular expression' }));
      await flush();

      expect(requests()).toEqual([]);
    });

    it('offers no expression and no whole words over bytes, and no bytes over a text', async () => {
      const { show } = mounted();
      await opened('4D 5A');
      expect(switches()).toEqual(['Regular expression', 'Match case', 'Whole words']);

      show(HEX);

      expect(switches()).toEqual(['Bytes', 'Match case']);
      expect(field()).toHaveValue('4D 5A');
    });

    it('a switch of the other mode is not asked for, and is as it was when that mode is back', async () => {
      const { show } = mounted();
      await opened('4D 5A');
      fireEvent.click(screen.getByRole('button', { name: 'Regular expression' }));
      fireEvent.click(screen.getByRole('button', { name: 'Whole words' }));
      show(HEX);
      press('Enter', {}, field());
      await waitFor(() => {
        expect(requests()).toEqual([findOf({ query: { ...ofNeedle, text: '4D 5A' } })]);
      });

      fireEvent.click(screen.getByRole('button', { name: 'Bytes' }));
      show(TEXT);

      expect(screen.getByRole('button', { name: 'Regular expression' })).toHaveAttribute('aria-pressed', 'true');
      press('Enter', {}, field());
      await waitFor(() => {
        expect(requests().at(-1)).toEqual(
          findOf({ query: { how: 'regex', matchCase: false, text: '4D 5A', wholeWords: true } }),
        );
      });
    });

    it('a search that waited to begin is not asked for once another mode is shown', async () => {
      let begin: (isBegun: boolean) => void = () => undefined;
      const begun = new Promise<boolean>((resolve) => {
        begin = resolve;
      });
      const { show } = mounted(TEXT, () => ({ asked: 7, begun }));
      await opened('needle');
      press('Enter', {}, field());

      show(HEX);
      begin(true);
      await flush();

      expect(requests()).toEqual([]);
    });

    it.each(['field', 'body'])('Escape in the %s closes the bar first and the viewer only then', async (where) => {
      mounted();
      await opened('needle');

      expect(press('Escape', {}, where === 'field' ? field() : document.body)).toBe(true);
      await waitFor(() => {
        expect(requests()).toEqual([{ kind: 'end-find', viewer: 1 }]);
      });
      expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
      // Held still it closes nothing more.
      press('Escape', { repeat: true });
      await flush();
      expect(requests()).toHaveLength(1);
      fireEvent.keyUp(document.body, { key: 'Escape' });

      press('Escape');

      await waitFor(() => {
        expect(requests()).toEqual([{ kind: 'end-find', viewer: 1 }, { kind: 'close' }]);
      });
    });

    it('a key of the text is the field’s, whatever it is bound to', async () => {
      mounted();
      await opened('needle');

      for (const [key, init] of [
        ['w', {}],
        ['x', {}],
        ['ArrowLeft', { metaKey: true }],
        ['a', { metaKey: true }],
        ['v', { metaKey: true }],
      ] as const) {
        expect(press(key, init, field())).toBe(false);
      }
      await flush();

      expect(calls()).toEqual([]);
    });

    it('no chord of the panels goes to them or to the menu bar from the field', async () => {
      mounted();
      await opened('needle');

      expect(press('d', { metaKey: true }, field())).toBe(true);
      expect(press('F7', {}, field())).toBe(true);
      await flush();

      expect(calls()).toEqual([]);
    });

    it('⌘⌫ deletes to the start of the field and nothing else', async () => {
      mounted();
      await opened('needle');
      field().setSelectionRange(4, 4);

      expect(press('Backspace', { metaKey: true }, field())).toBe(true);
      await flush();

      expect([field().selectionStart, field().selectionEnd]).toEqual([0, 4]);
      expect(execCommand).toHaveBeenCalledExactlyOnceWith('delete');
      expect(calls()).toEqual([]);
    });

    it('a key of an input method that composes is its own', async () => {
      mounted();
      await opened('needle');

      press('Enter', { isComposing: true }, field());
      press('Escape', { isComposing: true }, field());
      await flush();

      expect(requests()).toEqual([]);
      expect(field()).toBeInTheDocument();
    });

    it('an answer to another query is not said', async () => {
      const { show } = mounted();
      await opened('needles');

      show(found({ kind: 'not-found' }));

      expect(screen.queryByText('Not found')).not.toBeInTheDocument();
    });

    it('another file has no bar and none of the text', async () => {
      const { show, store } = mounted();
      await opened('needle');
      const next = { ...TEXT, viewer: 2 };

      act(() => {
        store.dispatch({ type: 'viewer-changed', viewer: next });
      });
      show(next);
      expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
      await opened();

      expect(field()).toHaveValue('');
    });

    it('nothing is searched for when the place it begins at was refused', async () => {
      const beginFind = vi.fn<BeginFind>(() => ({ asked: 7, begun: Promise.resolve(false) }));
      mounted(TEXT, beginFind);
      await opened('needle');

      press('Enter', {}, field());
      await waitFor(() => {
        expect(beginFind).toHaveBeenCalledOnce();
      });
      await flush();
      await flush();

      expect(requests()).toEqual([]);
    });

    it.each(['Escape', 'l'])('nothing is searched for once %s closed the bar while the place was told', async (key) => {
      let tell = (): void => undefined;
      const begun = new Promise<boolean>((resolve) => {
        tell = (): void => {
          resolve(true);
        };
      });
      const beginFind = vi.fn<BeginFind>(() => ({ asked: 7, begun }));
      mounted(TEXT, beginFind);
      await opened('needle');
      press('Enter', {}, field());
      await waitFor(() => {
        expect(beginFind).toHaveBeenCalledOnce();
      });

      press(key, { metaKey: key === 'l' }, field());
      await waitFor(() => {
        expect(requests()).toHaveLength(1);
      });
      tell();
      await flush();
      await flush();

      expect(requests()).toEqual([{ kind: 'end-find', viewer: 1 }]);
    });

    it('one bar at a time: the other one takes its place, and the search ends', async () => {
      mounted();
      await opened('needle');

      press('l', { metaKey: true }, field());

      await waitFor(() => {
        expect(place()).toHaveFocus();
      });
      expect(screen.getAllByRole('searchbox')).toHaveLength(1);
      expect(screen.queryByRole('button', { name: 'Match case' })).not.toBeInTheDocument();
      await waitFor(() => {
        expect(requests()).toEqual([{ kind: 'end-find', viewer: 1 }]);
      });

      press('f', { metaKey: true }, place());

      await waitFor(() => {
        expect(field()).toHaveFocus();
      });
      expect(screen.getAllByRole('searchbox')).toHaveLength(1);
      expect(requests()).toHaveLength(1);
    });

    it('a place that is refused is said, and the field stays until it is corrected', async () => {
      mounted();
      await goingTo('1e3');

      press('Enter', {}, place());

      await waitFor(() => {
        expect(screen.getByRole('status')).toHaveTextContent(REFUSED);
      });
      expect(place()).toHaveValue('1e3');
      expect(forgetGoTo).toHaveBeenCalledOnce();

      fireEvent.change(place(), { target: { value: '1e' } });

      expect(screen.getByRole('status')).toBeEmptyDOMElement();
    });

    it('bytes have no lines: the field and the refusal speak of a part or an offset', async () => {
      const { show } = mounted(HEX);
      press('l', { metaKey: true });
      const bytes = await screen.findByRole('searchbox', { name: 'Part or offset' });
      fireEvent.change(bytes, { target: { value: '1e3' } });

      press('Enter', {}, bytes);

      await waitFor(() => {
        expect(screen.getByRole('status')).toHaveTextContent('Type an offset such as 0x1F00, or a part such as 50%.');
      });

      // The words are of the bytes alone, and what is typed stays.
      show(TEXT);
      expect(place()).toHaveValue('1e3');
      expect(screen.getByRole('status')).toBeEmptyDOMElement();
      show(HEX);
      expect(screen.getByRole('status')).not.toBeEmptyDOMElement();
    });

    it('Escape closes the bar that goes to a place before the viewer, and tells the core of no search', async () => {
      mounted();
      await goingTo('12');

      expect(press('Escape', {}, place())).toBe(true);
      await flush();
      expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
      expect(requests()).toEqual([]);
      fireEvent.keyUp(document.body, { key: 'Escape' });
      press('Escape');

      await waitFor(() => {
        expect(requests()).toEqual([{ kind: 'close' }]);
      });
    });

    it('no key of its field goes to the panels or to the menu bar, and ⌘⌫ deletes to its start', async () => {
      mounted();
      await goingTo('1234');
      place().setSelectionRange(2, 2);

      expect(press('Backspace', { metaKey: true }, place())).toBe(true);
      expect(press('d', { metaKey: true }, place())).toBe(true);
      expect(press('F7', {}, place())).toBe(true);
      expect(press('w', {}, place())).toBe(false);
      press('Enter', { isComposing: true }, place());
      await flush();

      expect([place().selectionStart, place().selectionEnd]).toEqual([0, 2]);
      expect(calls()).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it.each([
      ['⌘F', 'f', 'document', markdownView([])],
      ['⌘G', 'g', 'document', markdownView([])],
      ['⌘F', 'f', 'page', htmlView],
      ['⌘G', 'g', 'page', htmlView],
    ])('%s (%s) over a %s shows the text and opens the bar there', async (_, key, _shown, view) => {
      const { show } = mounted(view);

      press(key, { metaKey: true });
      await waitFor(() => {
        expect(requests()).toEqual([{ kind: 'set-mode', mode: 'text', viewer: 1 }]);
      });
      expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
      show(TEXT);

      expect(field()).toHaveFocus();
    });

    it.each([
      ['table', tableView()],
      ['tree', treeView()],
    ])('a %s is searched in as a text is', async (_, view) => {
      mounted(view);

      await opened('needle');
      expect(switches()).toEqual(['Regular expression', 'Match case', 'Whole words']);
      press('Enter', {}, field());

      await waitFor(() => {
        expect(requests()).toContainEqual(findOf());
      });
    });

    it('⌘L opens a field alone, Enter goes to what is typed and the bar goes', async () => {
      mounted();
      await goingTo('120');
      expect(place()).toHaveFocus();

      press('Enter', {}, place());

      await waitFor(() => {
        expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
      });
      expect(requests()).toEqual([goToOf('120')]);
      expect(awaitGoTo).toHaveBeenCalledOnce();
      expect(forgetGoTo).not.toHaveBeenCalled();

      press('l', { metaKey: true });

      await waitFor(() => {
        expect(place()).toHaveFocus();
      });
      expect([place().value, place().selectionStart, place().selectionEnd]).toEqual(['120', 0, 3]);
    });

    it('⌘F opens the bar and focuses its text, each time', async () => {
      mounted();
      await opened('needle');
      expect(field()).toHaveFocus();
      field().blur();

      press('f', { metaKey: true });

      await waitFor(() => {
        expect(field()).toHaveFocus();
      });
      expect([field().selectionStart, field().selectionEnd]).toEqual([0, 6]);
    });

    it('Enter goes to the next and ⇧Enter to the one before', async () => {
      mounted();
      await opened('needle');

      press('Enter', {}, field());
      press('Enter', { shiftKey: true }, field());

      await waitFor(() => {
        expect(requests()).toEqual([findOf(), findOf({ back: true })]);
      });
    });

    it('⌘G and ⇧⌘G go on, also from the field; without a text they open the bar', async () => {
      mounted();
      press('g', { metaKey: true });
      await screen.findByRole('searchbox');
      expect(requests()).toEqual([]);
      fireEvent.change(field(), { target: { value: 'needle' } });

      press('g', { metaKey: true }, field());
      press('g', { metaKey: true, shiftKey: true });

      await waitFor(() => {
        expect(requests()).toEqual([findOf(), findOf({ back: true })]);
      });
    });

    it('the text is kept while the bar is closed', async () => {
      mounted();
      await opened('needle');
      fireEvent.click(screen.getByRole('button', { name: 'Close' }));

      press('g', { metaKey: true });

      await waitFor(() => {
        expect(requests()).toEqual([{ kind: 'end-find', viewer: 1 }, findOf()]);
      });
      expect(field()).toHaveValue('needle');
    });

    it('a query goes on from the place found, and a new one begins at the row at the top', async () => {
      const beginFind = vi.fn(begins);
      const { show } = mounted(TEXT, beginFind);
      await opened('needle');
      press('Enter', {}, field());
      await waitFor(() => {
        expect(requests()).toHaveLength(1);
      });
      show(found(foundAt(2_400)));
      press('Enter', {}, field());
      await waitFor(() => {
        expect(requests()).toHaveLength(2);
      });

      fireEvent.click(screen.getByRole('button', { name: 'Whole words' }));
      fireEvent.click(screen.getByRole('button', { name: 'Previous' }));

      await waitFor(() => {
        expect(requests()).toEqual([
          findOf(),
          findOf(),
          findOf({ back: true, query: { ...ofNeedle, wholeWords: true } }),
        ]);
      });
      expect(beginFind.mock.calls).toEqual([[false], [true], [false]]);
    });

    it('bytes are searched for as bytes, and a word on them is said', async () => {
      const { show } = mounted(HEX);
      await opened('4D 5');
      fireEvent.click(screen.getByRole('button', { name: 'Bytes' }));

      press('Enter', {}, field());

      const query: FindQuery = { ...ofNeedle, how: 'bytes', text: '4D 5' };
      await waitFor(() => {
        expect(requests()).toEqual([findOf({ query })]);
      });
      show({ ...HEX, find: { query, state: { kind: 'invalid', reason: text('core.viewer.find.bad-bytes') } } });
      expect(screen.getByRole('status')).toHaveTextContent('Bytes are written like 4D 5A.');
    });

    it('says how far it is, that nothing is found and what is wrong', async () => {
      const { show } = mounted();
      await opened('needle');

      show(found({ done: 1_234, kind: 'searching' }));
      expect(screen.getByText('Searching… 12.3%')).toBeInTheDocument();
      show(found({ kind: 'not-found' }));
      expect(screen.getByRole('status')).toHaveTextContent('Not found');
      show(found({ kind: 'invalid', reason: text('core.viewer.find.bad-pattern') }));
      expect(screen.getByRole('status')).toHaveTextContent('Not a valid regular expression.');
      show(found(foundAt(0)));
      expect(screen.getByRole('status')).toBeEmptyDOMElement();
    });
  });
});
