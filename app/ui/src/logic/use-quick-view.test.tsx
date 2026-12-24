/* eslint-disable testing-library/no-node-access -- the focus guard and the picture work on bare elements */
import { act, fireEvent, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { ViewerView } from '../ipc/bindings.generated';
import type { ViewerModel } from './models';

import { calls, mockCore } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import {
  markdownView,
  pictureView,
  snapshot,
  tableRows,
  tableView,
  text,
  textBody,
  viewerView,
} from '../test/fixtures';
import { askOutline } from './outline-acts';
import { movesPicture } from './use-picture';
import { useQuickView } from './use-quick-view';

/** The quick view follows the left panel and covers the right one. */
const QUICK: ViewerView = {
  ...viewerView,
  body: { kind: 'info', preview: null, quickLook: false },
  modes: ['text', 'info'],
  panel: 'left',
  viewer: 7,
};

const mounted = (
  quickView: null | ViewerView,
  panel: 'left' | 'right' = 'right',
): { readonly result: { readonly current: null | ViewerModel }; readonly unmount: () => void } => {
  const store = storeWith({ ...snapshot, quickView });

  return renderHook(() => useQuickView(panel), { wrapper: coreWrapper(store) });
};

const modelOf = (result: { readonly current: null | ViewerModel }): ViewerModel => {
  if (result.current === null) {
    throw new Error('no quick view');
  }

  return result.current;
};

const sent = (): readonly unknown[] => calls().map(({ args }) => args);

/** An element of the page, in the quick view or outside it; removed after the test. */
const attached = <Tag extends keyof HTMLElementTagNameMap>(tag: Tag, inside: boolean): HTMLElementTagNameMap[Tag] => {
  const host = document.createElement('div');
  const element = document.createElement(tag);

  if (inside) {
    host.dataset.quickView = '';
  }
  element.tabIndex = 0;
  host.append(element);
  document.body.append(host);

  return element;
};

beforeEach(() => {
  mockCore({ viewer: () => null });
});

afterEach(() => {
  document.body.replaceChildren();
});

describe('useQuickView', () => {
  describe('negative cases', () => {
    it('there is no model without a quick view', () => {
      expect(mounted(null).result.current).toBeNull();
    });

    it('there is none for the side of the panel it follows', () => {
      expect(mounted(QUICK, 'left').result.current).toBeNull();
    });

    it('a key of the viewer moves no cursor of its table', async () => {
      const table = tableView({ rows: tableRows(0, 4) });
      const { result } = mounted({ ...table, panel: 'left' });
      const cursorOf = (): unknown => {
        const { body } = modelOf(result);

        return body.kind === 'table' ? body.table.cursor : null;
      };
      await waitFor(() => {
        expect(cursorOf()).not.toBeNull();
      });
      const before = cursorOf();

      const notTaken = fireEvent.keyDown(document.body, { key: 'ArrowDown' });

      expect(notTaken).toBe(true);
      expect(cursorOf()).toEqual(before);
    });

    it('an arrow moves no picture, however large it is drawn', () => {
      const { result } = mounted({ ...pictureView(1, 1), panel: 'left' });
      const area = attached('div', true);
      const image = document.createElement('img');
      Object.defineProperties(area, { clientHeight: { value: 100 }, clientWidth: { value: 100 } });
      Object.defineProperties(image, { naturalHeight: { value: 1000 }, naturalWidth: { value: 1000 } });
      area.append(image);
      const { body } = modelOf(result);
      if (body.kind !== 'image') {
        throw new Error('no picture');
      }
      act(() => {
        body.picture.onArea(area);
        body.picture.onImage(image);
        body.picture.onLoaded(image);
      });
      // Zoomed by the wheel, so that it is not seen whole.
      const zoom = new WheelEvent('wheel', { cancelable: true, deltaY: -500 });
      // The fake window's events leave the held keys out.
      Object.defineProperty(zoom, 'ctrlKey', { value: true });
      act(() => {
        area.dispatchEvent(zoom);
      });
      expect(area.dataset.movable).toBe('');

      expect(movesPicture()).toBe(false);
      expect(fireEvent.keyDown(area, { key: 'ArrowDown' })).toBe(true);
    });

    it('its document has no outline to show and no link to follow', () => {
      const view = markdownView([{ inlines: [], kind: 'paragraph' }]);
      const outline = [{ anchor: 'a', block: 0, level: 1, text: 'A' }];
      const body = view.body.kind === 'markdown' ? view.body : null;
      if (body === null) {
        throw new Error('no document');
      }
      const { result } = mounted({
        ...view,
        body: { ...body, document: { ...body.document, outline } },
        panel: 'left',
      });

      let taken = true;
      act(() => {
        taken = askOutline('turn');
      });

      const shown = modelOf(result).body;
      expect(taken).toBe(false);
      expect(shown.kind === 'markdown' && [shown.document.follow, shown.document.goTo]).toEqual([null, null]);
    });

    it('no encoding is chosen in it, there is no way back and nothing to search', () => {
      const rows = textBody();
      const { result } = mounted({ ...QUICK, body: rows, canGoBack: true, mode: 'text' });
      const { back, body, find, place, slideshow } = modelOf(result);

      expect([back, find, place, slideshow]).toEqual([null, null, null, null]);
      expect(body.kind === 'text' && body.rows.foot.encoding.choose).toBeNull();
    });

    it('the focus does not stay inside it', () => {
      mounted(QUICK);
      const button = attached('button', true);

      button.focus();

      expect(document.activeElement).toBe(document.body);
    });

    it('a frame inside it gives the focus back once the window has lost it', async () => {
      mounted(QUICK);
      const frame = attached('iframe', true);
      frame.focus();
      expect(document.activeElement).toBe(frame);

      fireEvent.blur(window);

      await waitFor(() => {
        expect(document.activeElement).toBe(document.body);
      });
    });
  });

  describe('positive cases', () => {
    it('words what the other panel shows, over either side', () => {
      const note = text('core.viewer.note.changed');

      for (const [followed, covered] of [
        ['left', 'right'],
        ['right', 'left'],
      ] as const) {
        const model = modelOf(mounted({ ...QUICK, notes: [note], panel: followed }, covered).result);

        expect(model).toMatchObject({ name: 'a.txt', quick: true, viewer: 7 });
        expect(model.notes).toHaveLength(1);
        expect(model.facts[0]).toEqual({ label: 'Name', value: 'a.txt' });
        expect(model.tabs.map((tab) => [tab.mode, tab.selected])).toEqual([
          ['text', false],
          ['info', true],
        ]);
      }
    });

    it('a tab asks for its mode under the number of the quick view', async () => {
      const { result } = mounted(QUICK);

      act(() => {
        modelOf(result).tabs[0]?.select();
      });

      await waitFor(() => {
        expect(sent()).toEqual([{ request: { kind: 'set-mode', mode: 'text', viewer: 7 } }]);
      });
    });

    it('leaves the focus elsewhere alone, and in it too once it is off', () => {
      const { unmount } = mounted(QUICK);
      const outside = attached('button', false);

      outside.focus();
      expect(document.activeElement).toBe(outside);

      unmount();
      const inside = attached('button', true);
      inside.focus();
      expect(document.activeElement).toBe(inside);
    });
  });
});
