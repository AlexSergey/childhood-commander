import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { OutcomeModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { OutcomeDialog } from './outcome-dialog';

const REASON = 'The items are already in that folder; use Copy as to copy under a new name.';

const outcome = (over: Partial<OutcomeModel> = {}): OutcomeModel => ({
  close: () => undefined,
  display: 'dialog',
  dryRun: null,
  lines: [{ kind: 'refused', label: 'Refused', text: REASON }],
  linesOpen: true,
  summary: 'Nothing was copied.',
  tone: 'refused',
  ...over,
});

const show = (model: OutcomeModel): ReturnType<typeof render> =>
  render(
    <I18nProvider core={dictionary} locale="en">
      <OutcomeDialog outcome={model} />
    </I18nProvider>,
  );

beforeEach(() => {
  // happy-dom has no modal dialog: showModal opens it.
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement): void {
    this.setAttribute('open', '');
  };
});

describe('OutcomeDialog', () => {
  describe('negative cases', () => {
    it('a key other than Enter or Escape does not close it', () => {
      const close = vi.fn();
      show(outcome({ close }));

      fireEvent.keyDown(screen.getByRole('button', { name: 'OK' }), { key: 'ArrowDown' });
      fireEvent.keyDown(screen.getByRole('button', { name: 'OK' }), { key: 'a' });

      expect(close).not.toHaveBeenCalled();
    });

    it('a held Enter or Escape, with a modifier too, does not close it', () => {
      const close = vi.fn();
      show(outcome({ close }));
      const ok = screen.getByRole('button', { name: 'OK' });

      for (const held of [{ key: 'Enter' }, { key: 'Escape' }, { key: 'Escape', metaKey: true }]) {
        // Prevented: Enter would click OK, and Escape cancel the dialog.
        expect(fireEvent.keyDown(ok, { ...held, repeat: true })).toBe(false);
      }

      expect(close).not.toHaveBeenCalled();
    });

    it('draws its lines alone, with no dry-run note, without one', () => {
      show(outcome());

      expect(screen.getAllByRole('listitem')).toHaveLength(1);
      expect(screen.queryByRole('paragraph')).not.toBeInTheDocument();
    });
  });

  describe('positive cases', () => {
    it('is titled by the summary and lists each line, the reason first, by its kind', () => {
      show(
        outcome({
          lines: [
            { kind: 'failed', label: 'Failed', text: 'The place of the operation is gone.' },
            { kind: 'refused', label: 'Refused', text: REASON },
          ],
        }),
      );
      const dialog = screen.getByRole('alertdialog', { name: 'Nothing was copied.' });
      const lines = within(dialog).getAllByRole('listitem');

      expect(lines.map((line) => line.textContent)).toEqual([
        'FailedThe place of the operation is gone.',
        `Refused${REASON}`,
      ]);
      expect(dialog).toHaveAccessibleDescription(`Failed The place of the operation is gone. Refused ${REASON}`);
    });

    it('puts the focus on OK, its one answer', () => {
      show(outcome());

      expect(screen.getByRole('button', { name: 'OK' })).toHaveFocus();
      expect(screen.getByRole('button', { name: 'OK' })).toHaveAttribute('data-variant', 'primary');
    });

    it('OK, Enter and Escape each close it', () => {
      const close = vi.fn();
      show(outcome({ close }));
      const ok = screen.getByRole('button', { name: 'OK' });

      fireEvent.click(ok);
      fireEvent.keyDown(ok, { key: 'Enter' });
      fireEvent.keyDown(ok, { key: 'Escape' });

      expect(close).toHaveBeenCalledTimes(3);
    });

    it("shows a dry run's note", () => {
      show(outcome({ dryRun: 'Checked only; nothing was written.' }));

      expect(screen.getByText('Checked only; nothing was written.')).toBeInTheDocument();
    });

    it('gives the focus back to what had it when it goes', () => {
      const before = document.createElement('button');
      document.body.append(before);
      before.focus();
      const { unmount } = show(outcome());

      unmount();

      expect(before).toHaveFocus();
      before.remove();
    });
  });
});
