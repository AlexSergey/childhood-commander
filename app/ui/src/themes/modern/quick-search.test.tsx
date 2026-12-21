import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { QuickSearchModel } from '../../logic/models';

import { QuickSearch } from './quick-search';

const model = (over: Partial<QuickSearchModel> = {}): QuickSearchModel => ({
  found: true,
  label: 'Quick search',
  notFound: null,
  text: 'rep',
  ...over,
});

describe('QuickSearch', () => {
  describe('negative cases', () => {
    it('says in words that no name holds the text, not by a colour alone', () => {
      render(<QuickSearch model={model({ found: false, notFound: 'No name holds “zz”', text: 'zz' })} />);

      expect(screen.getByText('No name holds “zz”')).toBeInTheDocument();
      expect(screen.getByRole('status')).toHaveAttribute('data-found', 'false');
    });

    it('says nothing of a missing name while the text is found', () => {
      render(<QuickSearch model={model()} />);

      expect(screen.queryByText(/No name holds/)).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('shows the text under its label in a polite live region', () => {
      render(<QuickSearch model={model()} />);

      const region = screen.getByRole('status');
      expect(region).toHaveAttribute('aria-live', 'polite');
      expect(region).toHaveAccessibleName('Quick search');
      expect(region).toHaveTextContent('rep');
      expect(region).toHaveAttribute('data-found', 'true');
    });
  });
});
