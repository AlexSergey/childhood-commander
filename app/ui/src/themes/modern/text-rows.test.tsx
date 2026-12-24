/* eslint-disable testing-library/no-node-access -- a row has no role: the tests read the DOM */
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { TextRowsModel } from '../../logic/models';
import type { RowsArea } from '../../logic/rows-sheet';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { withLayout } from '../../test/layout';
import { TextRows } from './text-rows';

const HEIGHT = 20;

const modelOf = (texts: readonly string[]): TextRowsModel => ({
  bar: { onDrop: vi.fn(), onGrab: vi.fn(), onMove: vi.fn(), subscribe: () => vi.fn(), thumb: () => null },
  digits: 4,
  foot: {
    encoding: {
      choose: vi.fn(),
      label: 'Encoding',
      onFocus: () => vi.fn(),
      options: [
        { label: 'Detect', value: '' },
        { label: 'UTF-8', value: 'UTF-8' },
        { label: 'KOI8-R', value: 'KOI8-R' },
      ],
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
  rows: texts.map((text, index) => ({
    code: [],
    line: index % 2 === 0 ? index / 2 + 1 : null,
    marks: [],
    offset: index * 8,
    selected: null,
    text,
  })),
  wrapped: true,
});

const show = (model: TextRowsModel): ReturnType<typeof render> =>
  render(<TextRows model={model} />, {
    wrapper: ({ children }) => (
      <I18nProvider core={dictionary} locale="en">
        {children}
      </I18nProvider>
    ),
  });

const areaOf = (model: TextRowsModel): RowsArea => {
  const area = vi.mocked(model.onArea).mock.calls[0]?.[0];

  if (area === null || area === undefined) {
    throw new Error('no area');
  }

  return area;
};

const rows = (): HTMLElement => screen.getByRole('document', { name: 'a.txt' });
const elements = (): readonly Element[] => [...rows().querySelectorAll('.mk-text-row')];
const list = (): HTMLElement => screen.getByRole('combobox', { name: 'Encoding' });
const sideBar = (): HTMLElement | null => screen.queryByRole('scrollbar', { name: 'Place in the lines' });

/** As the browser lays the rows out: `view` wide, the widest row `content` wide or what the kit keeps for the place. */
const layAcross = (view: number, content: { width: number }): void => {
  const kept = (): number => Number.parseFloat(rows().style.getPropertyValue('--least-width')) || 0;
  const all = (): number => Math.max(view, content.width, kept());
  let at = 0;

  Object.defineProperties(rows(), {
    clientWidth: { configurable: true, get: () => view },
    scrollLeft: {
      configurable: true,
      get: () => Math.min(at, all() - view),
      set: (to: number) => {
        at = Math.min(Math.max(to, 0), all() - view);
      },
    },
    scrollWidth: { configurable: true, get: all },
  });
};

const TEN = Array.from({ length: 10 }, (_, index) => `row ${String(index)}`);

/** The browser tells of the size of what is observed by the function that comes back. */
const tellingSizes = (): ((width: number, height: number) => void) => {
  const observers: ((entries: readonly { contentRect: { height: number; width: number } }[]) => void)[] = [];

  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(told: (typeof observers)[number]) {
        observers.push(told);
      }

      disconnect(): void {
        // Nothing is kept.
      }

      observe(): void {
        // The test tells.
      }
    },
  );

  return (width, height) => {
    observers.forEach((told) => {
      told([{ contentRect: { height, width } }]);
    });
  };
};

describe('TextRows', () => {
  let restore = (): void => undefined;
  const own = new Map<string, PropertyDescriptor | undefined>();

  // Each row is `HEIGHT` high, one under the other.
  beforeEach(() => {
    restore = withLayout({ height: 50 });
    for (const [name, get] of Object.entries({
      offsetHeight: (): number => HEIGHT,
      offsetTop(this: HTMLElement): number {
        return [...(this.parentElement?.children ?? [])].indexOf(this) * HEIGHT;
      },
    })) {
      own.set(name, Object.getOwnPropertyDescriptor(HTMLElement.prototype, name));
      Object.defineProperty(HTMLElement.prototype, name, { configurable: true, get });
    }
  });

  afterEach(() => {
    restore();
    vi.unstubAllGlobals();
    for (const [name, descriptor] of own) {
      if (descriptor !== undefined) {
        Object.defineProperty(HTMLElement.prototype, name, descriptor);
      }
    }
  });

  describe('negative cases', () => {
    it('a part of a pixel that the web view adds and takes as the rows are drawn is no other size', () => {
      const tell = tellingSizes();
      const model = modelOf(TEN);
      show(model);

      tell(1_242, 5_431);
      expect(model.onResized).toHaveBeenCalledTimes(1);
      for (const height of [5_430.9375, 5_431, 5_431.0625, 5_430.9375]) {
        tell(1_242, height);
      }
      expect(model.onResized).toHaveBeenCalledTimes(1);
      tell(1_242, 5_430);
      tell(1_241, 5_430);

      expect(model.onResized).toHaveBeenCalledTimes(3);
    });

    it('draws what looks like markup as text', () => {
      show(modelOf(['<img src=x onerror=alert(1)>', '<b>&amp;</b>']));

      expect(rows().querySelector('img, b')).toBeNull();
      expect(rows().textContent).toBe('1<img src=x onerror=alert(1)><b>&amp;</b>');
    });

    it('measures nothing without a row', () => {
      const model = modelOf([]);
      show(model);

      expect(areaOf(model).laid().rows).toEqual([]);
    });

    it('draws the rows once while they are the same', () => {
      const model = modelOf(TEN);
      const { rerender } = show(model);

      rerender(<TextRows model={{ ...model }} />);

      expect(model.onDrawn).toHaveBeenCalledOnce();
    });

    it('the numbers are not read out', () => {
      show(modelOf(['a', 'b', 'c']));
      const numbers = elements().map((row) => row.firstElementChild);

      expect(numbers.map((number) => number?.textContent)).toEqual(['1', '', '2']);
      expect(numbers.every((number) => number?.getAttribute('aria-hidden') === 'true')).toBe(true);
    });

    it('Escape in the list of the encodings gives the focus back', () => {
      show(modelOf(TEN));
      list().focus();

      fireEvent.keyDown(list(), { key: 'ArrowDown' });
      expect(list()).toHaveFocus();
      fireEvent.keyDown(list(), { key: 'Escape' });

      expect(rows()).toHaveFocus();
    });

    it('has no bar below while the lines are wrapped or no wider than the view', () => {
      const model = modelOf(TEN);
      const { rerender } = show(model);
      layAcross(100, { width: 900 });
      fireEvent.scroll(rows());
      expect(sideBar()).toBeNull();

      layAcross(100, { width: 100 });
      rerender(<TextRows model={{ ...model, wrapped: false }} />);

      expect(sideBar()).toBeNull();
    });

    it('another file starts at the start of its lines', () => {
      const model = { ...modelOf(TEN), wrapped: false };
      const { rerender } = show(model);
      layAcross(100, { width: 900 });
      rows().scrollLeft = 300;
      fireEvent.scroll(rows());

      rerender(<TextRows model={{ ...modelOf(['a', 'b']), wrapped: false }} />);

      expect(rows().scrollLeft).toBe(0);
      expect(rows().style.getPropertyValue('--least-width')).toBe('');
    });

    it('lets go of the rows with them', () => {
      const model = modelOf(TEN);
      const { unmount } = show(model);

      unmount();

      expect(model.onArea).toHaveBeenLastCalledWith(null);
    });
  });

  describe('positive cases', () => {
    it('is a document with the rows at their offsets, which takes the focus', () => {
      show(modelOf(['a', '']));

      expect(rows().tabIndex).toBe(0);
      expect(elements().map((row) => (row as HTMLElement).dataset.offset)).toEqual(['0', '8']);
    });

    it('measures its rows, its view and a line', () => {
      const model = modelOf(TEN);
      show(model);
      const { laid, line, view } = areaOf(model);

      expect(laid().rows.slice(0, 2)).toEqual([
        { height: HEIGHT, offset: 0, top: 0 },
        { height: HEIGHT, offset: 8, top: HEIGHT },
      ]);
      expect(view()).toBe(50);
      expect(line()).toBe(18);
      rows().style.lineHeight = '20px';
      expect(line()).toBe(20);
    });

    it('scrolls where it is told', () => {
      const model = modelOf(TEN);
      show(model);

      areaOf(model).scrollTo(73);

      expect(rows().scrollTop).toBe(73);
      expect(areaOf(model).scrollTop()).toBe(73);
    });

    it('draws the rows where they lie on the sheet, and lets the first of a file go no lower than the view', () => {
      const model = modelOf(TEN);
      show(model);
      const sheet = rows().querySelector<HTMLElement>('.mk-text-sheet');
      const held = rows().querySelector<HTMLElement>('.mk-text-held');

      areaOf(model).draw({ above: 700, height: 9_000, stops: true });
      expect(sheet?.style.getPropertyValue('--above')).toBe('700px');
      expect(sheet?.style.height).toBe('9000px');
      expect(held?.style.bottom).toBe(`${String(50 - HEIGHT)}px`);
      areaOf(model).draw({ above: 700, height: 9_000, stops: false });

      expect(held?.style.bottom).toBe('auto');
    });

    it('tells where the found place is drawn, and scrolls to it only when it is out of sight', () => {
      const model = { ...modelOf(['a needle']), wrapped: false };
      const found = { current: true, from: 2, to: 8 };
      show({ ...model, rows: model.rows.map((row) => ({ ...row, marks: [found] })) });
      const mark = screen.getByText('needle');
      const lay = (left: number): void => {
        const rect = new DOMRect(left, 130, 40, 16);
        vi.spyOn(mark, 'getClientRects').mockReturnValue([rect] as unknown as DOMRectList);
      };
      vi.spyOn(rows(), 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 300, 200));
      const row = rows().querySelector('[data-offset]');
      vi.spyOn(row ?? mark, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 100, 900, 60));

      lay(200);
      expect(areaOf(model).mark()).toEqual({ height: 16, inRow: 30 });
      areaOf(model).scrollAcross('mark');
      expect(rows().scrollLeft).toBe(0);
      lay(800);
      areaOf(model).scrollAcross('mark');

      expect(rows().scrollLeft).toBe(700);
    });

    it('a bar below tells how far the lines go on, and moves them', () => {
      const model = { ...modelOf(TEN), wrapped: false };
      const { rerender } = show(model);
      layAcross(100, { width: 400 });
      rerender(<TextRows model={{ ...model, rows: [...model.rows] }} />);
      const bar = sideBar();
      expect(bar).toHaveAttribute('aria-orientation', 'horizontal');
      expect(bar).toHaveAttribute('aria-valuenow', '0');
      expect(bar?.firstElementChild).toHaveStyle({ '--thumb-length': '25%' });

      rows().scrollLeft = 150;
      fireEvent.scroll(rows());

      expect(bar).toHaveAttribute('aria-valuenow', '50');
    });

    it('the place in the lines stays when the rows that come are shorter, until it is left', () => {
      const model = { ...modelOf(TEN), wrapped: false };
      const content = { width: 900 };
      const { rerender } = show(model);
      layAcross(100, content);
      rows().scrollLeft = 300;
      fireEvent.scroll(rows());

      content.width = 200;
      rerender(<TextRows model={{ ...model, rows: model.rows.slice(1) }} />);
      expect(rows().scrollLeft).toBe(300);
      expect(sideBar()).toHaveAttribute('aria-valuenow', '100');
      content.width = 90;
      areaOf(model).scrollAcross('start');
      fireEvent.scroll(rows());

      expect(rows().scrollLeft).toBe(0);
      expect(sideBar()).toBeNull();
    });

    it('the row at the top stays when the lines are wrapped otherwise or the numbers are wider', () => {
      const model = modelOf(TEN);
      const { rerender } = show(model);
      expect(model.onResized).not.toHaveBeenCalled();

      rerender(<TextRows model={{ ...model, wrapped: false }} />);
      expect(model.onResized).toHaveBeenCalledOnce();
      expect(rows().dataset.wrapped).toBe('false');
      rerender(<TextRows model={{ ...model, digits: 6, wrapped: false }} />);

      expect(model.onResized).toHaveBeenCalledTimes(2);
      expect(rows().style.getPropertyValue('--digits')).toBe('6');
    });

    it('says how the text is read and reads it in the encoding chosen', () => {
      const model = modelOf(TEN);
      show(model);

      expect(screen.getByText('LF')).toBeInTheDocument();
      expect(list()).toHaveValue('UTF-8');
      fireEvent.change(list(), { target: { value: 'KOI8-R' } });
      expect(model.foot.encoding.choose).toHaveBeenCalledExactlyOnceWith('KOI8-R');
    });

    it('the list of the encodings is focused when asked', () => {
      const model = modelOf(TEN);
      let focus = (): void => undefined;
      show({
        ...model,
        foot: {
          ...model.foot,
          encoding: {
            ...model.foot.encoding,
            onFocus: (asked) => {
              focus = asked;

              return vi.fn();
            },
          },
        },
      });

      focus();

      expect(list()).toHaveFocus();
    });

    it('says that it is scrolled', () => {
      const model = modelOf(TEN);
      show(model);

      fireEvent.scroll(rows());

      expect(model.onScrolled).toHaveBeenCalledOnce();
    });
  });
});
