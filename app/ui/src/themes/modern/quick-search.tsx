import type { ReactElement } from 'react';

import type { QuickSearchProps } from '../../kit';

/** The quick search's text over a panel's foot: a polite live region named by its label; a text not found is said. */
export function QuickSearch({ model }: QuickSearchProps): ReactElement {
  return (
    <div
      aria-label={model.label}
      aria-live="polite"
      className="mk-quick-search"
      data-found={model.found ? 'true' : 'false'}
      role="status"
    >
      <span className="mk-quick-search-text">{model.text}</span>
      {model.notFound === null ? null : <span className="mk-quick-search-missing">{model.notFound}</span>}
    </div>
  );
}
