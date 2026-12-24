import { describe, expect, it, vi } from 'vitest';

import type { ViewerView } from '../ipc/bindings.generated';

import { calls, mockCore } from '../ipc/mock';
import {
  hexBody,
  htmlView,
  markdownView,
  pictureView,
  tableView,
  textBody,
  treeView,
  viewerView,
} from '../test/fixtures';
import { onFind } from './find-acts';
import { onOutline } from './outline-acts';
import { onSelection } from './selection-acts';
import { onEncodings } from './text-encodings';
import { viewerCommand, viewerDeed } from './viewer-command';

const many: ViewerView = { ...viewerView, mode: 'markdown', modes: ['markdown', 'text', 'hex', 'info'] };

const shownBytes: ViewerView = { ...viewerView, body: hexBody(), mode: 'hex', modes: ['text', 'hex', 'info'] };
const shownText: ViewerView = { ...viewerView, body: textBody(), mode: 'text', modes: ['text', 'info'] };

describe('viewerCommand', () => {
  describe('negative cases', () => {
    it("a picture's acts do nothing where no picture is drawn", () => {
      for (const deed of ['zoom-in', 'zoom-out', 'actual-size', 'fit', 'rotate-right', 'rotate-left'] as const) {
        expect(viewerDeed(deed, many, true)).toBeNull();
        expect(viewerCommand(deed, many)).toBeNull();
      }
    });

    it('rendered does nothing on a file with no rendered mode', () => {
      expect(viewerCommand('rendered', viewerView)).toBeNull();
    });

    it('rendered does nothing when it is shown already', () => {
      expect(viewerCommand('rendered', many)).toBeNull();
    });

    it('text does nothing without such a mode, or when shown', () => {
      expect(viewerCommand('text', viewerView)).toBeNull();
      expect(viewerCommand('text', { ...many, mode: 'text' })).toBeNull();
    });

    it('hex does nothing without such a mode, or when shown', () => {
      expect(viewerCommand('hex', viewerView)).toBeNull();
      expect(viewerCommand('hex', { ...many, mode: 'hex' })).toBeNull();
    });

    it('next, previous, mark and a slideshow do nothing without a place in a folder', () => {
      for (const deed of ['next', 'previous', 'mark', 'slideshow'] as const) {
        expect(viewerCommand(deed, viewerView)).toBeNull();
        expect(viewerDeed(deed, viewerView, true)).toBeNull();
      }
    });

    it('back does nothing where no link led', () => {
      expect(viewerCommand('back', many)).toBeNull();
      expect(viewerDeed('back', many, true)).toBeNull();
    });

    it('a slideshow asks the core for nothing', () => {
      expect(viewerCommand('slideshow', pictureView(1, 3))).toBeNull();
      expect(viewerDeed('slideshow', pictureView(1, 3), true)).not.toBeNull();
    });

    it('the wrap and the encodings are a text’s that is shown', () => {
      for (const deed of ['wrap', 'encoding'] as const) {
        expect(viewerDeed(deed, { ...many, mode: 'info' }, true)).toBeNull();
        expect(viewerDeed(deed, pictureView(1, 3), true)).toBeNull();
        expect(viewerCommand(deed, shownText)).toBeNull();
      }
    });

    it.each(['wrap', 'encoding'] as const)('%s does nothing over bytes', (act) => {
      expect(viewerDeed(act, shownBytes, true)).toBeNull();
    });

    it.each(['wrap', 'encoding', 'go-to'] as const)('%s does nothing over a table', (act) => {
      expect(viewerDeed(act, tableView(), true)).toBeNull();
    });

    it.each(['wrap', 'encoding', 'go-to'] as const)('%s does nothing over a tree', (act) => {
      expect(viewerDeed(act, treeView(), true)).toBeNull();
    });

    it.each(['wrap', 'encoding', 'go-to'] as const)('%s does nothing over a document', (act) => {
      expect(viewerDeed(act, markdownView([]), true)).toBeNull();
    });

    it('the outline is a document’s', () => {
      expect(viewerCommand('outline', markdownView([]))).toBeNull();
      for (const view of [viewerView, shownText, shownBytes, tableView(), treeView(), pictureView(1, 3)]) {
        expect(viewerDeed('outline', view, true)).toBeNull();
      }
    });

    it.each(['wrap', 'encoding', 'go-to', 'outline', 'copy', 'select-all'] as const)(
      '%s does nothing over a page',
      (act) => {
        expect(viewerDeed(act, htmlView, true)).toBeNull();
      },
    );

    it('info does nothing when it is shown', () => {
      expect(viewerCommand('info', viewerView)).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('quick look asks for the panel in every mode', () => {
      for (const view of [
        viewerView,
        shownText,
        shownBytes,
        markdownView([]),
        htmlView,
        pictureView(1, 3),
        tableView(),
      ]) {
        expect(viewerCommand('quick-look', view)).toEqual({ kind: 'quick-look', viewer: view.viewer });
      }
    });

    it.each([true, false])('wrap turns the setting from %s', async (wraps) => {
      mockCore({ updateSetting: () => null });

      await viewerDeed('wrap', shownText, wraps)?.();

      expect(calls()).toEqual([
        { args: { update: { key: 'core.viewer.wrap', value: !wraps } }, command: 'update_setting' },
      ]);
    });

    it('encoding goes to the list of the text shown and asks the core for nothing', async () => {
      mockCore({});
      const focus = vi.fn();
      const stop = onEncodings(focus);

      await viewerDeed('encoding', shownText, true)?.();
      expect(focus).toHaveBeenCalledOnce();
      stop();
      await viewerDeed('encoding', shownText, true)?.();

      expect(focus).toHaveBeenCalledOnce();
      expect(calls()).toEqual([]);
    });

    it.each([
      ['find', 'open'],
      ['find-next', 'next'],
      ['find-previous', 'previous'],
      ['go-to', 'go-to'],
    ] as const)('%s goes to the bar of the text shown', async (act, asked) => {
      const run = vi.fn(() => true);
      const stop = onFind(run);

      expect(viewerDeed(act, viewerView, true)).toBeNull();
      await viewerDeed(act, shownText, true)?.();
      stop();

      expect(run).toHaveBeenCalledExactlyOnceWith(asked);
    });

    it.each(['copy', 'select-all'] as const)('%s goes to the selection in the text shown', async (act) => {
      const run = vi.fn();
      const stop = onSelection(run);

      expect(viewerDeed(act, viewerView, true)).toBeNull();
      await viewerDeed(act, shownText, true)?.();
      stop();

      expect(run).toHaveBeenCalledExactlyOnceWith(act);
      expect(calls()).toEqual([]);
    });

    it('the bar and the selection are those of bytes too', async () => {
      const run = vi.fn(() => true);
      const select = vi.fn();
      const stops = [onFind(run), onSelection(select)];

      for (const act of ['find', 'go-to', 'copy', 'select-all'] as const) {
        await viewerDeed(act, shownBytes, true)?.();
      }
      stops.forEach((stop) => {
        stop();
      });

      expect(run.mock.calls).toEqual([['open'], ['go-to']]);
      expect(select.mock.calls).toEqual([['copy'], ['select-all']]);
    });

    it.each([
      ['table', tableView()],
      ['tree', treeView()],
      ['document', markdownView([])],
    ])('the search and the selection are those of a %s too', async (_, view) => {
      const run = vi.fn(() => true);
      const select = vi.fn();
      const stops = [onFind(run), onSelection(select)];

      for (const act of ['find', 'find-next', 'copy', 'select-all'] as const) {
        await viewerDeed(act, view, true)?.();
      }
      stops.forEach((stop) => {
        stop();
      });

      expect(run.mock.calls).toEqual([['open'], ['next']]);
      expect(select.mock.calls).toEqual([['copy'], ['select-all']]);
    });

    it('outline turns the outline of the document and asks the core for nothing', async () => {
      const run = vi.fn();
      const stop = onOutline(run);

      await viewerDeed('outline', markdownView([]), true)?.();
      stop();

      expect(run).toHaveBeenCalledOnce();
      expect(calls()).toEqual([]);
    });

    it.each(['find', 'find-next', 'find-previous'] as const)('%s is asked of a page too', async (act) => {
      const run = vi.fn(() => true);
      const stop = onFind(run);

      await viewerDeed(act, htmlView, true)?.();
      stop();

      expect(run).toHaveBeenCalledOnce();
    });

    it('close closes', () => {
      expect(viewerCommand('close', viewerView)).toEqual({ kind: 'close' });
    });

    it('back goes back to the file whose link led here', () => {
      expect(viewerCommand('back', { ...many, canGoBack: true })).toEqual({ kind: 'back', viewer: 1 });
    });

    it('reload reads the shown file again', () => {
      expect(viewerCommand('reload', viewerView)).toEqual({ kind: 'reload', viewer: 1 });
    });

    it.each(['next', 'previous'] as const)('%s asks for that step, at an end too', (step) => {
      expect(viewerCommand(step, pictureView(3, 3))).toEqual({ kind: 'browse', step, viewer: 3 });
    });

    it('mark marks the picture shown', () => {
      expect(viewerCommand('mark', pictureView(2, 3))).toEqual({ kind: 'mark', viewer: 2 });
    });

    it('rendered takes the first mode before text', () => {
      expect(viewerCommand('rendered', { ...many, mode: 'hex' })).toEqual({
        kind: 'set-mode',
        mode: 'markdown',
        viewer: 1,
      });
    });

    it.each(['text', 'hex', 'info'] as const)('%s sets that mode', (mode) => {
      expect(viewerCommand(mode, many)).toEqual({ kind: 'set-mode', mode, viewer: 1 });
    });
  });
});
