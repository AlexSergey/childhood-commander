import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { BreakdownLine, BreakdownView } from '../ipc/bindings.generated';
import type { BreakdownModel } from './models';

import { calls, mockCore } from '../ipc/mock';
import { type CoreStore, createCoreStore } from '../state/store';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { breakdownView, events, snapshot, text, viewerView } from '../test/fixtures';
import { useBreakdown } from './use-breakdown';

// A key pressed with the focus nowhere in particular (on the body): it reaches the window's listeners.
const press = (name: string, over: Partial<KeyboardEventInit> = {}): void => {
  act(() => {
    document.body.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: name, ...over }));
  });
};

const D_TXT: BreakdownLine = { kind: 'file', line: 0, name: 'd.txt', share: 0, size: { bytes: 0, kind: 'bytes' } };

const INNER: BreakdownView = {
  ...breakdownView,
  lines: [{ kind: 'file', line: 0, name: 'c.txt', share: 1000, size: { bytes: 600, kind: 'bytes' } }],
  segments: ['docs', 'inner'],
  title: text('core.breakdown.title', { name: { kind: 'text', value: 'inner' } }),
};

type Mounted = {
  readonly model: () => BreakdownModel;
  readonly result: { readonly current: BreakdownModel | null };
  readonly store: CoreStore;
};

const mounted = (view: BreakdownView | null, panel: 'left' | 'right' = 'left', paused = false): Mounted => {
  const store = storeWith({ ...snapshot, breakdown: view });
  const { result } = renderHook(() => useBreakdown(panel, paused), { wrapper: coreWrapper(store) });

  return {
    model: (): BreakdownModel => {
      if (result.current === null) {
        throw new Error('no breakdown');
      }

      return result.current;
    },
    result,
    store,
  };
};

const names = (model: BreakdownModel): readonly (string | undefined)[] =>
  model.lines.filter((line) => line.highlighted).map((line) => line.name);

describe('useBreakdown', () => {
  describe('negative cases', () => {
    it('is null without a breakdown', () => {
      expect(mounted(null).result.current).toBeNull();
    });

    it('is null before the snapshot', () => {
      const { result } = renderHook(() => useBreakdown('left', false), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });

    it('is null on the other panel', () => {
      expect(mounted(breakdownView, 'right').result.current).toBeNull();
    });

    it("Enter on a file's line sends nothing", () => {
      mockCore({ breakdown: () => null });
      const { model } = mounted(breakdownView);

      press('ArrowDown');
      press('Enter');

      expect(model().lines[1]?.open).toBeNull();
      expect(calls()).toEqual([]);
    });

    it('a key in a text field is left to the field', () => {
      mockCore({ breakdown: () => null });
      mounted(breakdownView);
      const field = document.createElement('input');
      document.body.append(field);

      act(() => {
        field.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'Escape' }));
      });
      field.remove();

      expect(calls()).toEqual([]);
    });

    it('no key is taken while a sheet of the UI pauses the keys', () => {
      mockCore({ breakdown: () => null });
      mounted(breakdownView, 'left', true);

      press('Escape');

      expect(calls()).toEqual([]);
    });

    it("a file command's key is swallowed: neither the menu nor the panel gets it", () => {
      mockCore({ breakdown: () => null });
      const store = storeWith({
        ...snapshot,
        breakdown: breakdownView,
        keymap: [
          { chord: { key: 'F8', modifiers: [] }, command: { action: 'file-operations.trash', kind: 'run-action' } },
        ],
      });
      renderHook(() => useBreakdown('left', false), { wrapper: coreWrapper(store) });
      const trash = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'F8' });
      const other = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'F9' });

      act(() => {
        document.body.dispatchEvent(trash);
        document.body.dispatchEvent(other);
      });

      expect([trash.defaultPrevented, other.defaultPrevented]).toEqual([true, false]);
      expect(calls()).toEqual([]);
    });

    it('takes no key while the viewer is open over it', () => {
      mockCore({ breakdown: () => null });
      const store = storeWith({ ...snapshot, breakdown: breakdownView, viewer: viewerView });
      renderHook(() => useBreakdown('left', false), { wrapper: coreWrapper(store) });

      press('Escape');

      expect(calls()).toEqual([]);
    });

    it('a key of an input method composing is left to it', () => {
      mockCore({ breakdown: () => null });
      mounted(breakdownView);

      press('Escape', { isComposing: true });
      press('Escape', { keyCode: 229 });

      expect(calls()).toEqual([]);
    });

    it('a line still counted shows no share', () => {
      const counting = breakdownView.lines.map((line) =>
        line.kind === 'folder' ? { ...line, share: 0, size: { kind: 'counting' as const } } : line,
      );
      const { model } = mounted({ ...breakdownView, lines: counting, total: { kind: 'counting' } });

      expect(model().lines.map((line) => line.share)).toEqual(['', '40%']);
    });

    it('a click on a folder line highlights it and goes nowhere', () => {
      mockCore({ breakdown: () => null });
      const { model } = mounted(breakdownView);

      act(() => {
        model().lines[1]?.press();
      });

      expect(names(model())).toEqual(['big.bin']);
      expect(calls()).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it("the lines carry the core's order, sizes and shares", () => {
      const { model } = mounted(breakdownView);

      expect(model().title).toBe('Where the space goes in “docs”');
      expect(model().lines.map((line) => [line.name, line.folder, line.size, line.share, line.shareValue])).toEqual([
        ['inner', true, '600 bytes', '60%', 600],
        ['big.bin', false, '400 bytes', '40%', 400],
      ]);
      expect(model().total).toBe('1 kB in all');
      expect(model().back).toBeNull();
    });

    it('the others line carries its text, size and share', () => {
      const others = {
        bytes: 5,
        count: 2,
        share: 5,
        text: text('core.breakdown.others', { count: { kind: 'count', value: 2 } }),
      };
      const { model } = mounted({ ...breakdownView, others });

      expect(model().others).toEqual({ name: '2 smaller items', share: '0.5%', shareValue: 5, size: '5 bytes' });
    });

    it('the total says counting until it is counted', () => {
      const { model } = mounted({ ...breakdownView, total: { kind: 'counting' } });

      expect(model().total).toBe('Counting…');
    });

    it('↓ and ↑ move the highlight and stop at the ends', () => {
      const { model } = mounted(breakdownView);

      expect(names(model())).toEqual(['inner']);
      press('ArrowUp');
      expect(names(model())).toEqual(['inner']);
      press('ArrowDown');
      expect(names(model())).toEqual(['big.bin']);
      press('ArrowDown');
      expect(names(model())).toEqual(['big.bin']);
      press('Home');
      expect(names(model())).toEqual(['inner']);
      press('End');
      expect(names(model())).toEqual(['big.bin']);
    });

    it("Enter on a folder's line sends into", async () => {
      mockCore({ breakdown: () => null });
      mounted(breakdownView);

      press('Enter');

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { request: { kind: 'into', line: 1 } }, command: 'breakdown' }]);
      });
    });

    it("a double click's open on a folder sends into", async () => {
      mockCore({ breakdown: () => null });
      const { model } = mounted(breakdownView);

      act(() => {
        model().lines[0]?.open?.();
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { request: { kind: 'into', line: 1 } }, command: 'breakdown' }]);
      });
    });

    it('Backspace sends back and Escape sends close', async () => {
      mockCore({ breakdown: () => null });
      mounted(breakdownView);

      press('Backspace');
      press('Escape');

      await waitFor(() => {
        expect(calls()).toEqual([
          { args: { request: { kind: 'back' } }, command: 'breakdown' },
          { args: { request: { kind: 'close' } }, command: 'breakdown' },
        ]);
      });
    });

    it('a keystroke with a modifier is left alone', () => {
      mockCore({ breakdown: () => null });
      mounted(breakdownView);

      press('Backspace', { metaKey: true });

      expect(calls()).toEqual([]);
    });

    it('a new folder highlights its first line again', () => {
      const { model, store } = mounted(breakdownView);

      press('ArrowDown');
      expect(names(model())).toEqual(['big.bin']);

      act(() => {
        store.dispatch({
          ...events.breakdownChanged,
          breakdown: { ...INNER, lines: [...INNER.lines, { ...D_TXT, line: 1 }] },
        });
      });

      expect(names(model())).toEqual(['c.txt']);
      expect(model().back).not.toBeNull();
    });

    it('back keeps the highlight on the folder it came from', () => {
      const docs: BreakdownView = {
        ...breakdownView,
        lines: [
          ...breakdownView.lines,
          { kind: 'folder', line: 2, name: 'more', share: 0, size: { bytes: 0, kind: 'counted', partial: false } },
        ],
      };
      const { model, store } = mounted(docs);

      press('End');
      expect(names(model())).toEqual(['more']);
      act(() => {
        store.dispatch({ ...events.breakdownChanged, breakdown: INNER });
      });
      press('ArrowDown');
      act(() => {
        store.dispatch({ ...events.breakdownChanged, breakdown: docs });
      });

      expect(names(model())).toEqual(['more']);
    });

    it("an empty or unreadable folder carries the core's note", () => {
      const note = text('core.breakdown.unreadable');
      const { model } = mounted({ ...breakdownView, lines: [], note });

      expect(model().note).toBe('This folder could not be read.');
    });

    it('Back sends back', async () => {
      mockCore({ breakdown: () => null });
      const { model } = mounted(INNER);

      act(() => {
        model().back?.();
      });

      await waitFor(() => {
        expect(calls()).toEqual([{ args: { request: { kind: 'back' } }, command: 'breakdown' }]);
      });
    });
  });
});
