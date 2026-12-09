/* eslint-disable testing-library/no-node-access -- the details' summary has no role of its own */
import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { OutcomeModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { Outcome } from './outcome';

const outcome = (over: Partial<OutcomeModel> = {}): OutcomeModel => ({
  close: () => undefined,
  display: 'strip',
  dryRun: null,
  lines: [],
  linesOpen: false,
  summary: 'Copied 2 items.',
  tone: 'done',
  ...over,
});

const show = (model: OutcomeModel): ReturnType<typeof render> =>
  render(
    <I18nProvider core={dictionary} locale="en">
      <Outcome outcome={model} />
    </I18nProvider>,
  );

describe('Outcome', () => {
  describe('negative cases', () => {
    it('draws no details without lines', () => {
      show(outcome());

      expect(screen.queryByText('Details')).not.toBeInTheDocument();
      expect(screen.queryByRole('listitem')).not.toBeInTheDocument();
    });

    it('close is the only button', () => {
      show(outcome({ lines: [{ kind: 'skipped', label: 'Skipped', text: '“a.txt” was skipped.' }] }));

      expect(screen.getAllByRole('button').map((button) => button.textContent)).toEqual(['Close']);
    });

    it('Escape does nothing: it is no dialog', () => {
      const close = vi.fn();
      show(outcome({ close }));

      fireEvent.keyDown(screen.getByRole('status'), { key: 'Escape' });

      expect(close).not.toHaveBeenCalled();
    });
  });

  describe('positive cases', () => {
    it('draws the summary as a status', () => {
      show(outcome({ dryRun: 'A dry run.' }));

      const status = screen.getByRole('status');
      expect(status).toHaveAttribute('aria-live', 'polite');
      expect(within(status).getByText('Copied 2 items.')).toBeInTheDocument();
      expect(within(status).getByText('A dry run.')).toBeInTheDocument();
    });

    it('lists the lines behind Details', () => {
      show(
        outcome({
          lines: [
            { kind: 'skipped', label: 'Skipped', text: '“a.txt” was skipped.' },
            { kind: 'kept-partly', label: 'Kept in part', text: '“b.txt” was copied without its tags.' },
          ],
          tone: 'warning',
        }),
      );

      const details = screen.getByText('Details').closest('details');
      expect(details).not.toHaveAttribute('open');
      expect(
        within(details as HTMLElement)
          .getAllByRole('listitem', { hidden: true })
          .map((item) => item.textContent),
      ).toEqual(['Skipped“a.txt” was skipped.', 'Kept in part“b.txt” was copied without its tags.']);
    });

    it('opens the lines of a failure without a click', () => {
      show(outcome({ lines: [{ kind: 'failed', label: 'Failed', text: 'The disk is gone.' }], linesOpen: true }));

      expect(screen.getByText('Details').closest('details')).toHaveAttribute('open');
      expect(screen.getByText('Failed')).toHaveClass('mk-outcome-kind');
    });

    it('marks the tone', () => {
      for (const tone of ['cancelled', 'done', 'failed', 'refused', 'warning'] as const) {
        const { unmount } = show(outcome({ tone }));

        expect(screen.getByRole('status')).toHaveAttribute('data-tone', tone);
        unmount();
      }
    });

    it('close calls the model', () => {
      const close = vi.fn();
      show(outcome({ close }));

      fireEvent.click(screen.getByRole('button', { name: 'Close' }));

      expect(close).toHaveBeenCalledOnce();
    });
  });
});
