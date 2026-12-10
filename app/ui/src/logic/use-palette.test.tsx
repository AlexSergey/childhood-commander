import type { ReactElement, ReactNode } from 'react';

import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { KeyCommand, PaletteEntry } from '../ipc/bindings.generated';
import type { PaletteModel } from './models';

import { I18nProvider } from '../i18n';
import { calls, mockCore, refuse } from '../ipc/mock';
import { CoreContext } from '../state/store';
import { storeWith } from '../test/core-wrapper';
import { dictionary, snapshot, text } from '../test/fixtures';
import { usePalette } from './use-palette';

const MAKE_FOLDER: KeyCommand = { action: 'file-operations.make-folder', kind: 'run-action' };
const SETTINGS: KeyCommand = { kind: 'open-settings' };
const RENAME: KeyCommand = { action: 'file-operations.rename', kind: 'run-action' };

const entry = (command: KeyCommand, title: string, over: Partial<PaletteEntry> = {}): PaletteEntry => ({
  chord: null,
  command,
  enabled: true,
  marks: [],
  place: [],
  title: { args: { name: { kind: 'text', value: title } }, key: 'test.title' },
  ...over,
});

const LINES: readonly PaletteEntry[] = [
  entry(MAKE_FOLDER, 'New folder', { chord: { key: 'F7', modifiers: [] }, place: [text('core.menu.file')] }),
  entry(RENAME, 'Rename', { enabled: false }),
  entry(SETTINGS, 'Settings…', { chord: { key: ',', modifiers: ['command'] } }),
];

const store = (): ReturnType<typeof storeWith> => storeWith(snapshot);

type Held = {
  readonly choose: ReturnType<typeof vi.fn<(command: KeyCommand) => void>>;
  readonly close: ReturnType<typeof vi.fn<() => void>>;
  readonly model: () => PaletteModel;
  readonly rerender: (open: boolean) => void;
  readonly result: { readonly current: null | PaletteModel };
  readonly store: ReturnType<typeof storeWith>;
};

const palette = (open = true): Held => {
  const core = store();
  const choose = vi.fn<(command: KeyCommand) => void>();
  const close = vi.fn<() => void>();
  const wrapper = ({ children }: { readonly children: ReactNode }): ReactElement => (
    <CoreContext value={core}>
      <I18nProvider core={{ ...dictionary, 'test.title': '{name}' }} locale="en">
        {children}
      </I18nProvider>
    </CoreContext>
  );
  const { rerender, result } = renderHook(({ shown }) => usePalette({ choose, close, open: shown }), {
    initialProps: { shown: open },
    wrapper,
  });

  return {
    choose,
    close,
    model: (): PaletteModel => {
      if (result.current === null) {
        throw new Error('the palette is closed');
      }

      return result.current;
    },
    rerender: (shown): void => {
      rerender({ shown });
    },
    result,
    store: core,
  };
};

const key = (name: string, over: Partial<KeyboardEventInit> = {}): KeyboardEvent =>
  new KeyboardEvent('keydown', { cancelable: true, key: name, ...over });

const queriesSent = (): readonly unknown[] =>
  calls()
    .filter((call) => call.command === 'find_commands')
    .map((call) => call.args.query);

const titles = (model: PaletteModel): readonly string[] =>
  model.lines.map((line) => line.title.map((part) => part.text).join(''));

describe('usePalette', () => {
  describe('negative cases', () => {
    it('is null while closed', () => {
      mockCore({ findCommands: () => LINES });
      const held = palette(false);

      expect(held.result.current).toBeNull();
      expect(queriesSent()).toEqual([]);
    });

    it('an older answer arriving last is dropped', async () => {
      const waiting = new Map<string, (lines: readonly PaletteEntry[]) => void>();

      mockCore({
        findCommands: (args) =>
          new Promise<readonly PaletteEntry[]>((resolve) => {
            waiting.set(String(args.query), resolve);
          }),
      });
      const held = palette();

      await waitFor(() => {
        expect(waiting.has('')).toBe(true);
      });
      act(() => {
        held.model().setQuery('n');
      });
      act(() => {
        held.model().setQuery('nf');
      });
      await waitFor(() => {
        expect(waiting.has('nf')).toBe(true);
      });
      await act(async () => {
        waiting.get('nf')?.([LINES[0] as PaletteEntry]);
        await Promise.resolve();
      });
      await act(async () => {
        waiting.get('n')?.(LINES);
        waiting.get('')?.(LINES);
        await Promise.resolve();
      });

      expect(held.model().query).toBe('nf');
      expect(titles(held.model())).toEqual(['New folder']);
    });

    it('Enter on a greyed line runs nothing and keeps it open', async () => {
      mockCore({ findCommands: () => LINES });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      act(() => {
        held.model().onKeyDown(key('ArrowDown'));
      });
      expect(held.model().lines[1]?.highlighted).toBe(true);
      act(() => {
        held.model().onKeyDown(key('Enter'));
      });
      act(() => {
        held.model().lines[1]?.choose();
      });

      expect(held.close).not.toHaveBeenCalled();
      expect(held.choose).not.toHaveBeenCalled();
    });

    it('a key during an input method composition moves and runs nothing', async () => {
      mockCore({ findCommands: () => LINES });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      act(() => {
        held.model().onKeyDown(key('Enter', { isComposing: true }));
        held.model().onKeyDown(key('Escape', { keyCode: 229 }));
        held.model().onKeyDown(key('ArrowDown', { isComposing: true }));
      });

      expect(held.close).not.toHaveBeenCalled();
      expect(held.choose).not.toHaveBeenCalled();
      expect(held.model().lines[0]?.highlighted).toBe(true);
    });

    it('a refused find_commands empties the lines and shows the core text', async () => {
      let refusing = false;

      mockCore({
        findCommands: () => {
          if (refusing) {
            return refuse('internal', text('core.error.internal'));
          }

          return LINES;
        },
      });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      refusing = true;
      act(() => {
        held.model().setQuery('x');
      });

      await waitFor(() => {
        expect(held.store.getState().notice).toEqual(text('core.error.internal'));
      });
      expect(held.model().lines).toEqual([]);
      expect(held.model().empty).toBeNull();
    });

    it('a query that matches nothing says so', async () => {
      mockCore({ findCommands: (args) => (args.query === 'zzz' ? [] : LINES) });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      expect(held.model().empty).toBeNull();
      act(() => {
        held.model().setQuery('zzz');
      });

      await waitFor(() => {
        expect(held.model().empty).toBe('No command matches');
      });
      expect(held.model().lines).toEqual([]);
    });
  });

  describe('positive cases', () => {
    it('opening sends find_commands with an empty query', async () => {
      mockCore({ findCommands: () => LINES });
      const held = palette();

      await waitFor(() => {
        expect(titles(held.model())).toEqual(['New folder', 'Rename', 'Settings…']);
      });
      expect(queriesSent()).toEqual(['']);
      expect(held.model().placeholder).toBe('Find a command');
    });

    it('typing sends the query and the highlight goes to the first enabled line', async () => {
      mockCore({
        findCommands: (args) => (args.query === 'r' ? [LINES[1] as PaletteEntry, LINES[2] as PaletteEntry] : LINES),
      });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      act(() => {
        held.model().setQuery('r');
      });

      await waitFor(() => {
        expect(titles(held.model())).toEqual(['Rename', 'Settings…']);
      });
      expect(queriesSent()).toEqual(['', 'r']);
      expect(held.model().lines.map((line) => line.highlighted)).toEqual([false, true]);
    });

    it('ArrowDown and ArrowUp move the highlight and wrap', async () => {
      mockCore({ findCommands: () => LINES });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      const highlighted = (): readonly boolean[] => held.model().lines.map((line) => line.highlighted);

      act(() => {
        held.model().onKeyDown(key('ArrowUp'));
      });
      expect(highlighted()).toEqual([false, false, true]);
      act(() => {
        held.model().onKeyDown(key('ArrowDown'));
      });
      expect(highlighted()).toEqual([true, false, false]);
      act(() => {
        held.model().onKeyDown(key('End'));
      });
      expect(highlighted()).toEqual([false, false, true]);
      act(() => {
        held.model().onKeyDown(key('Home'));
      });
      expect(highlighted()).toEqual([true, false, false]);
    });

    it("Enter closes, then the line's command is chosen", async () => {
      mockCore({ findCommands: () => LINES });
      const held = palette();
      const order: string[] = [];

      held.close.mockImplementation(() => order.push('close'));
      held.choose.mockImplementation(() => order.push('choose'));
      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      const enter = key('Enter');

      act(() => {
        held.model().onKeyDown(enter);
      });

      expect(order).toEqual(['close', 'choose']);
      expect(held.choose).toHaveBeenCalledWith(MAKE_FOLDER);
      expect(enter.defaultPrevented).toBe(true);
    });

    it('Escape closes and chooses nothing', async () => {
      mockCore({ findCommands: () => LINES });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      const escape = key('Escape');

      act(() => {
        held.model().onKeyDown(escape);
      });

      expect(held.close).toHaveBeenCalledTimes(1);
      expect(held.choose).not.toHaveBeenCalled();
      expect(escape.defaultPrevented).toBe(true);
    });

    it('the marks cut the title into parts by characters', async () => {
      // "😀" is two UTF-16 units but one character: [2, 4) is "Ne", not a cut through the middle of it.
      mockCore({ findCommands: () => [entry(MAKE_FOLDER, '😀 New folder', { marks: [[2, 5]] })] });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(1);
      });

      expect(held.model().lines[0]?.title).toEqual([
        { mark: false, text: '😀 ' },
        { mark: true, text: 'New' },
        { mark: false, text: ' folder' },
      ]);
    });

    it('shows the place and the chord of a line and a stable key', async () => {
      mockCore({ findCommands: () => LINES });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });

      expect(held.model().lines[0]).toMatchObject({
        chord: 'F7',
        enabled: true,
        key: JSON.stringify(MAKE_FOLDER),
        place: ['core.menu.file'],
      });
      expect(held.model().lines[2]?.chord).toBe('⌘,');
    });

    it('opening again starts from an empty query', async () => {
      mockCore({ findCommands: () => LINES });
      const held = palette();

      await waitFor(() => {
        expect(held.model().lines).toHaveLength(3);
      });
      act(() => {
        held.model().setQuery('x');
      });
      held.rerender(false);
      held.rerender(true);

      expect(held.model().query).toBe('');
      await waitFor(() => {
        expect(queriesSent().at(-1)).toBe('');
      });
    });
  });
});
