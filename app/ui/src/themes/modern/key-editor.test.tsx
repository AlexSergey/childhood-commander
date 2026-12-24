import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { KeyEditorModel, KeyRowModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { KeyEditor } from './key-editor';

const plain = (text: string): KeyRowModel['title'] => [{ mark: false, text }];

const row = (over: Partial<KeyRowModel> = {}): KeyRowModel => ({
  changed: false,
  chords: [],
  context: 'panels',
  description: plain('Copies the selection.'),
  id: 'copy',
  problem: null,
  record: vi.fn(),
  recording: false,
  title: plain('Copy'),
  ...over,
});

const editor = (over: Partial<KeyEditorModel> = {}): KeyEditorModel => ({
  dropped: [],
  notice: null,
  query: '',
  reset: vi.fn(),
  rows: [row()],
  search: vi.fn(),
  stopRecording: vi.fn(),
  ...over,
});

const show = (model: KeyEditorModel): void => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <KeyEditor model={model} />
    </I18nProvider>,
  );
};

describe('KeyEditor', () => {
  describe('negative cases', () => {
    it('a row without a chord says No key', () => {
      show(editor());

      expect(within(screen.getByRole('listitem')).getByText('No key')).toBeInTheDocument();
    });

    it('no notice and no dropped list when the core gives none', () => {
      show(editor());

      expect(screen.queryByRole('status')).not.toBeInTheDocument();
      expect(screen.getAllByRole('list')).toHaveLength(1);
    });
  });

  describe('positive cases', () => {
    it('draws each context as a group under its heading', () => {
      show(editor({ rows: [row(), row({ context: 'viewer', id: 'close', title: plain('Close') })] }));

      expect(screen.getAllByRole('heading').map((heading) => heading.textContent)).toEqual(['Panels', 'Viewer']);
    });

    it('draws each chord with its remove button named by the chord', () => {
      const remove = vi.fn();
      show(
        editor({
          rows: [row({ chords: [{ label: 'F5', remove, removeLabel: 'Remove F5', warning: null }] })],
        }),
      );

      const item = screen.getByRole('listitem');

      expect(within(item).getByText('F5')).toBeInTheDocument();
      expect(within(item).queryByText('No key')).not.toBeInTheDocument();
      fireEvent.click(within(item).getByRole('button', { name: 'Remove F5' }));
      expect(remove).toHaveBeenCalledOnce();
    });

    it("removing a chord moves the focus to the row's Add a key button", () => {
      show(
        editor({
          rows: [row({ chords: [{ label: 'F5', remove: vi.fn(), removeLabel: 'Remove F5', warning: null }] })],
        }),
      );

      fireEvent.click(screen.getByRole('button', { name: 'Remove F5' }));

      expect(screen.getByRole('button', { name: 'Add a key' })).toHaveFocus();
    });

    it('a reserved chord shows its warning', () => {
      show(
        editor({
          rows: [
            row({
              chords: [
                {
                  label: '⌘Space',
                  remove: vi.fn(),
                  removeLabel: 'Remove ⌘Space',
                  warning: 'macOS uses ⌘Space itself.',
                },
              ],
            }),
          ],
        }),
      );

      expect(screen.getByText('macOS uses ⌘Space itself.')).toBeInTheDocument();
    });

    it('the record button takes the focus when pressed, so leaving it stops the recording', () => {
      const record = vi.fn();
      show(editor({ rows: [row({ record })] }));
      const button = screen.getByRole('button', { name: 'Add a key' });

      fireEvent.click(button);

      expect(record).toHaveBeenCalledOnce();
      expect(button).toHaveFocus();
    });

    it('a recording row says Press the keys…', () => {
      show(editor({ rows: [row({ recording: true })] }));

      expect(screen.getByRole('button', { name: 'Press the keys…' })).toBeInTheDocument();
      expect(screen.queryByRole('button', { name: 'Add a key' })).not.toBeInTheDocument();
    });

    it("a row's problem is an alert", () => {
      show(editor({ rows: [row({ problem: 'F5 already runs “Copy”.' })] }));

      expect(screen.getByRole('alert')).toHaveTextContent('F5 already runs “Copy”.');
    });

    it('shows the notice, the dropped bindings and the reset button', () => {
      show(editor({ dropped: ['F9 was bound twice.'], notice: 'The function keys control the Mac' }));

      expect(screen.getByRole('status')).toHaveTextContent('The function keys control the Mac');
      expect(screen.getByText('F9 was bound twice.')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Reset to the layout' })).toBeInTheDocument();
      expect(screen.getByRole('searchbox', { name: 'Search the commands' })).toBeInTheDocument();
    });

    it('marks a changed row', () => {
      show(editor({ rows: [row({ changed: true })] }));

      expect(screen.getByText('Changed')).toBeInTheDocument();
    });
  });
});
