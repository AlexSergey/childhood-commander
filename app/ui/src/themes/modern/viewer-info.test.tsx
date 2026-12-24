import { fireEvent, render as renderIn, type RenderResult, screen } from '@testing-library/react';
import { type ReactElement } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { ViewerInfo } from './viewer-info';

const render = (info: ReactElement): RenderResult =>
  renderIn(
    <I18nProvider core={dictionary} locale="en">
      {info}
    </I18nProvider>,
  );

describe('ViewerInfo', () => {
  describe('negative cases', () => {
    it('an empty list of facts draws nothing', () => {
      const { container } = render(<ViewerInfo facts={[]} preview={null} quickLook={null} />);

      expect(container).toBeEmptyDOMElement();
    });

    it('without the Quick Look panel there is no button for it', () => {
      render(<ViewerInfo facts={[{ label: 'Name', value: 'a.pdf' }]} preview={null} quickLook={null} />);

      expect(screen.queryByRole('button')).toBeNull();
    });

    it('no picture is drawn when there is no preview', () => {
      render(<ViewerInfo facts={[{ label: 'Name', value: 'a.pdf' }]} preview={null} quickLook={null} />);

      expect(screen.getByRole('term')).toBeInTheDocument();
      expect(screen.queryByRole('presentation')).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('the button opens the Quick Look panel, and a held Enter once', () => {
      const quickLook = vi.fn();
      render(<ViewerInfo facts={[{ label: 'Name', value: 'a.pdf' }]} preview={null} quickLook={quickLook} />);
      const button = screen.getByRole('button', { name: 'Quick Look' });

      fireEvent.click(button);

      expect(quickLook).toHaveBeenCalledOnce();
      expect(fireEvent.keyDown(button, { key: 'Enter' })).toBe(true);
      expect(fireEvent.keyDown(button, { key: 'Enter', repeat: true })).toBe(false);
    });

    it('each fact is a term and its value', () => {
      render(
        <ViewerInfo
          facts={[
            { label: 'Name', value: 'a.txt' },
            { label: 'Size', value: '12 bytes' },
          ]}
          preview={null}
          quickLook={null}
        />,
      );

      expect(screen.getAllByRole('term').map((term) => term.textContent)).toEqual(['Name', 'Size']);
      expect(screen.getAllByRole('definition').map((value) => value.textContent)).toEqual(['a.txt', '12 bytes']);
    });

    it('the preview is a picture that says nothing of its own', () => {
      const address = 'view://localhost/0/p/0';
      render(<ViewerInfo facts={[{ label: 'Name', value: 'a.pdf' }]} preview={address} quickLook={null} />);

      const picture = screen.getByRole('presentation');

      expect(picture).toHaveAttribute('src', address);
      expect(picture).toHaveAttribute('alt', '');
    });
  });
});
