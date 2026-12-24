/* eslint-disable testing-library/no-node-access -- a row has no role: the tests read the DOM */
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { HexRowModel, HexRowsModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { withLayout } from '../../test/layout';
import { HexRows } from './hex-rows';

const rowOf = (over: Partial<HexRowModel> = {}): HexRowModel => ({
  bytes: Array.from({ length: 16 }, (_, index) => 65 + index),
  marks: [],
  offset: 0,
  selected: null,
  text: 'ABCDEFGHIJKLMNOP',
  ...over,
});

const modelOf = (rows: readonly HexRowModel[], over: Partial<HexRowsModel> = {}): HexRowsModel => ({
  bar: { onDrop: vi.fn(), onGrab: vi.fn(), onMove: vi.fn(), subscribe: () => vi.fn(), thumb: () => null },
  digits: 8,
  label: 'a.bin',
  onArea: vi.fn(),
  onDrawn: vi.fn(),
  onResized: vi.fn(),
  onScrolled: vi.fn(),
  pane: 'bytes',
  pointer: { onDrag: vi.fn(), onPress: vi.fn() },
  rows,
  said: null,
  ...over,
});

const show = (model: HexRowsModel): void => {
  render(<HexRows model={model} />, {
    wrapper: ({ children }) => (
      <I18nProvider core={dictionary} locale="en">
        {children}
      </I18nProvider>
    ),
  });
};

const document_ = (): HTMLElement => screen.getByRole('document', { name: 'a.bin' });
const columns = (row = 0): readonly (null | string)[] =>
  [...(document_().querySelectorAll('[data-offset]')[row]?.children ?? [])].map(({ textContent }) => textContent);
const drawn = (selector: string): readonly (null | string)[] =>
  [...document_().querySelectorAll(selector)].map(({ textContent }) => textContent);

describe('HexRows', () => {
  let restore = (): void => undefined;

  beforeEach(() => {
    restore = withLayout({ height: 50 });
    HTMLElement.prototype.setPointerCapture = vi.fn();
  });

  afterEach(() => {
    restore();
  });

  describe('negative cases', () => {
    it('an empty file is a document without a row', () => {
      show(modelOf([]));

      expect(document_().querySelector('[data-offset]')).toBeNull();
    });

    it('a short last row has its bytes alone, in the same three columns', () => {
      show(modelOf([rowOf(), rowOf({ bytes: [10, 65], offset: 16, text: '.A' })]));

      expect(columns(1)).toEqual(['00000010', '0A 41', '.A']);
      expect(document_().querySelectorAll('.mk-hex-bytes')).toHaveLength(2);
    });

    it('characters that look like markup are drawn as they are', () => {
      show(modelOf([rowOf({ text: '<b>&amp;</b>....' })]));

      expect(document_().querySelector('b')).toBeNull();
      expect(columns()[2]).toBe('<b>&amp;</b>....');
    });

    it('the offset is not read out', () => {
      show(modelOf([rowOf()]));

      expect(screen.getByText('00000000')).toHaveAttribute('aria-hidden', 'true');
    });
  });

  describe('positive cases', () => {
    it('a row is its offset, two groups of eight bytes and the characters', () => {
      show(modelOf([rowOf({ offset: 0x1f00 })]));

      expect(columns()).toEqual(['00001F00', '41 42 43 44 45 46 47 48  49 4A 4B 4C 4D 4E 4F 50', 'ABCDEFGHIJKLMNOP']);
    });

    it('above 4 GiB the offsets are longer, each as long as the room for them', () => {
      show(modelOf([rowOf({ offset: 0x1_0000_0000 })], { digits: 9 }));

      expect(columns()[0]).toBe('100000000');
      expect(document_().style.getPropertyValue('--digits')).toBe('9');
    });

    it('a mark over two rows is drawn in both panes of both, the current place apart', () => {
      show(
        modelOf([
          rowOf({ marks: [{ current: true, from: 14, to: 16 }] }),
          rowOf({
            marks: [
              { current: true, from: 0, to: 1 },
              { current: false, from: 7, to: 9 },
            ],
            offset: 16,
          }),
        ]),
      );

      expect(drawn('mark[data-current]')).toEqual(['4F 50', 'OP', '41', 'A']);
      expect(drawn('mark:not([data-current])')).toEqual(['48  49', 'HI']);
    });

    it('what is selected is drawn in both panes, the one it was not made in weaker', () => {
      show(modelOf([rowOf({ selected: { from: 1, to: 3 } })], { pane: 'text' }));

      expect(drawn('.mk-text-selected')).toEqual(['42 43', 'BC']);
      expect(document_()).toHaveAttribute('data-pane', 'text');
    });

    it('says what came of a copy without a move of the focus', () => {
      show(modelOf([rowOf()], { said: 'Copied' }));

      expect(screen.getByText('Copied')).toHaveAttribute('aria-live', 'polite');
    });

    it('a press tells the byte under the pointer, the nearest ends and the pane', () => {
      const model = modelOf([rowOf({ offset: 32 })]);
      show(model);
      const row = document_().querySelector('[data-offset]');
      const at = (left: number, width: number) => (): DOMRect => new DOMRect(left, 0, width, 20);
      // A character is 10 wide: the bytes begin at 100 and the characters at 600.
      row?.querySelector('.mk-hex-bytes')?.setAttribute('data-test', '');
      Object.assign(row?.children[1] ?? {}, { getBoundingClientRect: at(100, 480) });
      Object.assign(row?.children[2] ?? {}, { getBoundingClientRect: at(600, 160) });

      fireEvent.mouseDown(document_(), { buttons: 1, clientX: 100 + 30 + 15, clientY: 5, detail: 1 });
      fireEvent.mouseUp(document_());
      fireEvent.mouseDown(document_(), { buttons: 1, clientX: 600 + 52, clientY: 5, detail: 2, shiftKey: true });

      expect(vi.mocked(model.pointer.onPress).mock.calls).toEqual([
        [{ byte: 33, ends: { bytes: 34, text: 32 }, pane: 'bytes' }, 1, false],
        [{ byte: 37, ends: { bytes: 48, text: 37 }, pane: 'text' }, 2, true],
      ]);
    });
  });
});
