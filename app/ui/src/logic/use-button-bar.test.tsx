import { act, renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ButtonBarView, ButtonView, Snapshot } from '../ipc/bindings.generated';

import { calls, mockCore, refuse } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { snapshot, text } from '../test/fixtures';
import { useButtonBar } from './use-button-bar';

const NEW_FOLDER: ButtonView = {
  enabled: true,
  id: 1,
  label: '',
  runs: { action: 'file-operations.make-folder', kind: 'run-action' },
  symbol: 'folder',
  title: text('core.command.make-folder.name'),
};
const GREYED: ButtonView = { ...NEW_FOLDER, enabled: false, id: 2, label: 'Entry only', symbol: null };
const OPEN: ButtonView = { ...NEW_FOLDER, id: 3, label: 'Open', runs: { kind: 'user-menu' } };

const bar = (over: Partial<ButtonBarView> = {}): Snapshot => ({
  ...snapshot,
  buttons: { buttons: [NEW_FOLDER, GREYED, OPEN], setting: 'commands.button-bar', shown: true, ...over },
});

const moves = (): readonly unknown[] =>
  calls()
    .filter((call) => call.command === 'edit_user_commands')
    .map((call) => call.args);

type Started = {
  readonly result: { readonly current: ReturnType<typeof useButtonBar> };
  readonly run: ReturnType<typeof vi.fn>;
  readonly store: ReturnType<typeof storeWith>;
};

const started = (from: Snapshot, run = vi.fn()): Started => {
  const store = storeWith(from);
  const { result } = renderHook(() => useButtonBar(run), { wrapper: coreWrapper(store) });

  return { result, run, store };
};

const barOf = (result: { readonly current: ReturnType<typeof useButtonBar> }): NonNullable<typeof result.current> => {
  if (result.current === null) {
    throw new Error('the bar is hidden');
  }

  return result.current;
};

describe('useButtonBar', () => {
  describe('negative cases', () => {
    it('is null while the bar is hidden', () => {
      mockCore({});
      const { result } = started(bar({ shown: false }));

      expect(result.current).toBeNull();
    });

    it('a greyed button runs nothing', () => {
      mockCore({});
      const { result, run } = started(bar());

      act(() => {
        barOf(result).buttons[1]?.run();
      });

      expect(run).not.toHaveBeenCalled();
    });

    it('a click while arranging runs nothing', () => {
      mockCore({});
      const { result, run } = started(bar());
      act(() => {
        barOf(result).startArranging();
      });

      act(() => {
        barOf(result).buttons[0]?.run();
      });

      expect(run).not.toHaveBeenCalled();
    });

    it("a refused move leaves the order and shows the core's text", async () => {
      mockCore({ editUserCommands: () => refuse('unknown-command', text('core.error.unknown-command')) });
      const { result, store } = started(bar());

      act(() => {
        barOf(result).move(1, 2);
      });

      await waitFor(() => {
        expect(store.getState().notice).toEqual(text('core.error.unknown-command'));
      });
      expect(barOf(result).buttons.map((button) => button.id)).toEqual([1, 2, 3]);
    });
  });

  describe('positive cases', () => {
    it("a button without a label shows its command's title", () => {
      mockCore({});
      const { result } = started(bar());

      expect(barOf(result).buttons.map((button) => button.label)).toEqual([
        'core.command.make-folder.name',
        'Entry only',
        'Open',
      ]);
      expect(barOf(result).buttons[0]?.title).toBe('core.command.make-folder.name');
      expect(barOf(result).buttons[0]?.symbol).toBe('folder');
    });

    it("run hands the button's command to runCommand", () => {
      mockCore({});
      const { result, run } = started(bar());

      act(() => {
        barOf(result).buttons[2]?.run();
      });

      expect(run).toHaveBeenCalledExactlyOnceWith({ kind: 'user-menu' });
    });

    it('move sends move-button with the id and the place', async () => {
      mockCore({ editUserCommands: () => null });
      const { result } = started(bar());

      act(() => {
        barOf(result).move(1, 2);
      });

      await waitFor(() => {
        expect(moves()).toEqual([{ edit: { id: 1, kind: 'move-button', to: 2 } }]);
      });
    });

    it('hiding the bar ends the arranging', async () => {
      mockCore({});
      const { result, store } = started(bar());
      act(() => {
        barOf(result).startArranging();
      });
      expect(barOf(result).arranging).toBe(true);

      act(() => {
        store.dispatch({ buttons: bar({ shown: false }).buttons, type: 'buttons-changed' });
      });
      expect(result.current).toBeNull();
      act(() => {
        store.dispatch({ buttons: bar().buttons, type: 'buttons-changed' });
      });

      await waitFor(() => {
        expect(barOf(result).arranging).toBe(false);
      });
    });
  });
});
