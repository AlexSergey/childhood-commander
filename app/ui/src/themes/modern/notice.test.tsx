/* eslint-disable testing-library/no-container, testing-library/no-node-access -- the icon is a hidden svg with no role */
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { Notice } from './notice';

describe('Notice', () => {
  describe('negative cases', () => {
    it('a notice without a text draws its title only', () => {
      const { container } = render(<Notice text={null} title="Careful" tone="warning" />);

      expect(screen.getByRole('status').textContent).toBe('Careful');
      expect(container.querySelector('.mk-notice-text')).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('a notice has its title, text and icon', () => {
      const { container } = render(<Notice text="Details" title="Careful" tone="warning" />);

      expect(screen.getByRole('status')).toBeTruthy();
      expect(screen.getByText('Careful')).toBeTruthy();
      expect(screen.getByText('Details')).toBeTruthy();
      expect(container.querySelectorAll('svg[aria-hidden="true"]')).toHaveLength(1);
    });
  });
});
