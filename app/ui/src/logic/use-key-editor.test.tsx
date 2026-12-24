import { act, fireEvent, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { KeyChord, KeyEditorView } from '../ipc/bindings.generated';
import type { KeyEditorModel } from './models';

import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { events, snapshot, text } from '../test/fixtures';
import { useKeyEditor } from './use-key-editor';

const OPEN = { kind: 'open' } as const;
const F5: KeyChord = { key: 'F5', modifiers: [] };

const editor: KeyEditorView = {
  dropped: [text('core.keys.dropped.twice')],
  notice: text('core.keys.function-keys.text'),
  preset: 'classic',
  rows: [
    {
      changed: false,
      chords: [{ chord: { key: 'Enter', modifiers: [] }, warning: null }],
      command: OPEN,
      context: 'panels',
      description: text('core.command.open.description'),
      title: text('core.command.open.name'),
    },
    {
      changed: true,
      chords: [
        { chord: F5, warning: null },
        { chord: { key: 'Space', modifiers: ['command'] }, warning: text('core.keys.reserved') },
      ],
      command: { action: 'file-operations.copy', kind: 'run-action' },
      context: 'panels',
      description: text('file-operations.action.copy.description'),
      title: text('file-operations.action.copy.name'),
    },
  ],
};

const edits = (): readonly unknown[] =>
  calls()
    .filter((call) => call.command === 'edit_keymap')
    .map((call) => call.args);
const asked = (): number => calls().filter((call) => call.command === 'get_key_editor').length;

const started = async (
  overrides: Parameters<typeof mockCore>[0] = {},
): Promise<{ readonly model: () => KeyEditorModel; readonly store: ReturnType<typeof storeWith> }> => {
  mockCore({ editKeymap: () => null, getKeyEditor: () => editor, ...overrides });
  const store = storeWith(snapshot);
  const { result } = renderHook(() => useKeyEditor(), { wrapper: coreWrapper(store) });

  await waitFor(() => {
    expect(result.current).not.toBeNull();
  });

  return {
    model: (): KeyEditorModel => {
      if (result.current === null) {
        throw new Error('the model is not ready');
      }

      return result.current;
    },
    store,
  };
};

const press = (init: KeyboardEventInit): void => {
  fireEvent.keyDown(window, init);
};

const settled = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

describe('useKeyEditor', () => {
  describe('negative cases', () => {
    it('nothing before the page loads', () => {
      mockCore({ getKeyEditor: () => new Promise(() => undefined) });
      const { result } = renderHook(() => useKeyEditor(), { wrapper: coreWrapper(storeWith(snapshot)) });

      expect(result.current).toBeNull();
    });

    it('Escape stops recording and sends nothing', async () => {
      const { model } = await started();

      act(() => {
        model().rows[0]?.record();
      });
      expect(model().rows[0]?.recording).toBe(true);
      press({ key: 'Escape' });
      await settled();

      expect(model().rows[0]?.recording).toBe(false);
      expect(edits()).toEqual([]);
    });

    it('a modifier alone keeps recording', async () => {
      const { model } = await started();

      act(() => {
        model().rows[0]?.record();
      });
      press({ key: 'Shift', shiftKey: true });
      await settled();

      expect(model().rows[0]?.recording).toBe(true);
      expect(edits()).toEqual([]);
    });

    it('a press elsewhere stops recording: the keys typed after it bind nothing', async () => {
      const { model } = await started();

      act(() => {
        model().rows[1]?.record();
      });
      fireEvent.pointerDown(document.body);
      press({ key: 'c' });

      expect(model().rows[1]?.recording).toBe(false);
      expect(edits()).toEqual([]);
    });

    it("a refused bind shows the core's words under its row", async () => {
      const refusal = text('core.error.key-taken');
      const { model } = await started({ editKeymap: () => refuse('key-taken', refusal) });

      act(() => {
        model().rows[1]?.record();
      });
      press({ key: 'F6' });

      await waitFor(() => {
        expect(model().rows[1]?.problem).toBe('core.error.key-taken');
      });
      expect(model().rows[0]?.problem).toBeNull();
    });
  });

  describe('positive cases', () => {
    it("a chord is added in the row's own context", async () => {
      const close = { act: 'close', kind: 'viewer' } as const;
      const rows: KeyEditorView['rows'] = [
        {
          changed: false,
          chords: [{ chord: { key: 'Escape', modifiers: [] }, warning: null }],
          command: close,
          context: 'viewer',
          description: text('core.command.viewer-close.description'),
          title: text('core.command.viewer-close.name'),
        },
      ];
      const { model } = await started({ getKeyEditor: () => ({ ...editor, rows }) });

      expect(model().rows[0]?.context).toBe('viewer');
      act(() => {
        model().rows[0]?.record();
      });
      press({ key: 'F5' });

      await waitFor(() => {
        expect(edits()).toEqual([{ edit: { chord: F5, command: close, context: 'viewer', kind: 'bind' } }]);
      });
    });

    it('record then a chord sends bind', async () => {
      const { model } = await started();

      act(() => {
        model().rows[0]?.record();
      });
      press({ key: 'K', metaKey: true, shiftKey: true });

      await waitFor(() => {
        expect(edits()).toEqual([
          {
            edit: {
              chord: { key: 'k', modifiers: ['shift', 'command'] },
              command: OPEN,
              context: 'panels',
              kind: 'bind',
            },
          },
        ]);
      });
      expect(model().rows[0]?.recording).toBe(false);
    });

    it('only one row records at a time', async () => {
      const { model } = await started();

      act(() => {
        model().rows[0]?.record();
      });
      act(() => {
        model().rows[1]?.record();
      });

      expect(model().rows.map((row) => row.recording)).toEqual([false, true]);
    });

    it('remove sends unbind', async () => {
      const { model } = await started();
      const chord = model().rows[1]?.chords[0];

      act(() => {
        chord?.remove();
      });

      await waitFor(() => {
        expect(edits()).toEqual([{ edit: { chord: F5, context: 'panels', kind: 'unbind' } }]);
      });
      expect(chord?.label).toBe('F5');
      expect(chord?.removeLabel).toBe('Remove F5');
    });

    it('reset sends reset', async () => {
      const { model } = await started();

      act(() => {
        model().reset();
      });

      await waitFor(() => {
        expect(edits()).toEqual([{ edit: { kind: 'reset' } }]);
      });
    });

    it('carries the notice, the dropped bindings, the warnings and the changed mark', async () => {
      const { model } = await started();

      expect(model().notice).toBe('core.keys.function-keys.text');
      expect(model().dropped).toEqual(['core.keys.dropped.twice']);
      expect(model().rows.map((row) => row.changed)).toEqual([false, true]);
      expect(model().rows[1]?.chords.map((chord) => chord.warning)).toEqual([null, 'core.keys.reserved']);
    });

    it('the search keeps the rows whose title or chord holds the query', async () => {
      const { model } = await started();

      act(() => {
        model().search('copy');
      });
      expect(model().rows.map((row) => row.id)).toEqual([JSON.stringify(editor.rows[1]?.command)]);
      expect(model().rows[0]?.title.some((part) => part.mark)).toBe(true);

      act(() => {
        model().search('enter');
      });
      expect(model().rows.map((row) => row.id)).toEqual([JSON.stringify(OPEN)]);

      act(() => {
        model().search('  ');
      });
      expect(model().rows).toHaveLength(2);
    });

    it('the page is asked again after keymap-changed', async () => {
      const { store } = await started();
      const before = asked();

      act(() => {
        store.dispatch(events.keymapChanged);
      });

      await waitFor(() => {
        expect(asked()).toBe(before + 1);
      });
    });
  });
});
