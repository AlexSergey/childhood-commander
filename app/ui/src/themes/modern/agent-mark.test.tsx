import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { AgentMark } from './agent-mark';

const show = (onDisconnect: () => void = () => undefined): ReturnType<typeof render> =>
  render(
    <I18nProvider core={dictionary} locale="en">
      <AgentMark onDisconnect={onDisconnect} />
    </I18nProvider>,
  );

describe('AgentMark', () => {
  describe('negative cases', () => {
    it('the mark says it in words, not by colour alone', () => {
      const { container } = show();
      const mark = screen.getByRole('status');

      expect(mark).toHaveTextContent('An agent controls this window');
      // eslint-disable-next-line testing-library/no-container, testing-library/no-node-access -- the icon is a hidden svg with no role
      expect(container.querySelector('svg')).toHaveAttribute('aria-hidden', 'true');
    });
  });

  describe('positive cases', () => {
    it('disconnect calls onDisconnect', () => {
      const onDisconnect = vi.fn();
      show(onDisconnect);

      fireEvent.click(screen.getByRole('button', { name: 'Disconnect' }));

      expect(onDisconnect).toHaveBeenCalledOnce();
    });

    it('the mark is a status', () => {
      show();

      expect(within(screen.getByRole('status')).getByRole('button', { name: 'Disconnect' })).toBeInTheDocument();
    });
  });
});
