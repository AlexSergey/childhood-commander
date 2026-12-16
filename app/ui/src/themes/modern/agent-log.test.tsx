import type { ReactElement } from 'react';

import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { AgentLogProps } from '../../kit';
import type { AgentLineModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { AgentLog } from './agent-log';

const done = (number: number): AgentLineModel => ({
  details: 'left · docs',
  kind: 'done',
  number,
  outcome: 'Done',
  tool: 'Opened a folder',
});

const refused: AgentLineModel = {
  details: '',
  kind: 'refused',
  number: 2,
  outcome: 'Refused: Only you can answer this.',
  tool: 'Answered the question',
};

const props = (over: Partial<AgentLogProps> = {}): AgentLogProps => ({
  dropped: null,
  folded: false,
  lines: [done(1), refused],
  onToggle: () => undefined,
  ...over,
});

const tree = (given: AgentLogProps): ReactElement => (
  <I18nProvider core={dictionary} locale="en">
    <AgentLog {...given} />
  </I18nProvider>
);

const show = (over: Partial<AgentLogProps> = {}): ReturnType<typeof render> => render(tree(props(over)));

describe('AgentLog', () => {
  describe('negative cases', () => {
    it('a folded list shows only its header, and keeps its lines and note hidden', () => {
      show({ dropped: '3 earlier lines are not shown', folded: true });

      expect(screen.getByRole('button', { name: 'What the agent did' })).toHaveAttribute('aria-expanded', 'false');
      expect(screen.queryByRole('log')).not.toBeInTheDocument();
      expect(screen.queryByText('Opened a folder')).not.toBeVisible();
      expect(screen.getByText('3 earlier lines are not shown')).not.toBeVisible();
      expect(screen.getByRole('log', { hidden: true })).toHaveTextContent('Opened a folder');
    });
  });

  describe('positive cases', () => {
    it('the header says whether it is folded and calls onToggle', () => {
      const onToggle = vi.fn();
      show({ onToggle });
      const header = screen.getByRole('button', { name: 'What the agent did' });

      expect(header).toHaveAttribute('aria-expanded', 'true');
      fireEvent.click(header);

      expect(onToggle).toHaveBeenCalledOnce();
    });

    it('the lines are a log in their order, with their outcome kind', () => {
      show({ dropped: '1 earlier line is not shown' });
      const items = within(screen.getByRole('log')).getAllByRole('listitem');

      expect(screen.getByText('1 earlier line is not shown')).toBeInTheDocument();
      expect(items).toHaveLength(2);
      expect(items[0]).toHaveTextContent('1Opened a folderleft · docsDone');
      expect(items[0]).toHaveAttribute('data-outcome', 'done');
      expect(items[1]).toHaveTextContent('2Answered the questionRefused: Only you can answer this.');
      expect(items[1]).toHaveAttribute('data-outcome', 'refused');
    });

    it('a new line is scrolled into view', () => {
      const height = vi.spyOn(Element.prototype, 'scrollHeight', 'get').mockReturnValue(240);
      const view = show({ lines: [done(1)] });
      const list = screen.getByRole('log');
      list.scrollTop = 0;

      view.rerender(tree(props({ lines: [done(1), done(2)] })));

      expect(list.scrollTop).toBe(240);
      height.mockRestore();
    });

    it('at the cap, a new line after the oldest was dropped is scrolled into view', () => {
      const height = vi.spyOn(Element.prototype, 'scrollHeight', 'get').mockReturnValue(500);
      const capped = (first: number): AgentLineModel[] => Array.from({ length: 500 }, (_, at) => done(first + at));
      const view = show({ lines: capped(1) });
      const list = screen.getByRole('log');
      list.scrollTop = 0;

      view.rerender(tree(props({ lines: capped(2) })));

      expect(list.scrollTop).toBe(500);
      height.mockRestore();
    });
  });
});
