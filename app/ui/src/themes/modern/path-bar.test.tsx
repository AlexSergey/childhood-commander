/* eslint-disable testing-library/no-node-access -- the copy is hidden from assistive technology: the test reads the DOM */
import { fireEvent, render, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { PathSegmentModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { PathBar } from './path-bar';

const segments = (names: readonly string[]): readonly PathSegmentModel[] =>
  names.map((name) => ({ name, open: vi.fn() }));

const show = (path: readonly PathSegmentModel[], stale = false): void => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <PathBar linked={false} path={path} stale={stale} />
    </I18nProvider>,
  );
};

// happy-dom lays nothing out: every item is 60 px wide and the bar `bar` px.
const withWidths = (bar: number): void => {
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(60);
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(bar);
};

afterEach(() => {
  vi.restoreAllMocks();
});

describe('PathBar', () => {
  describe('negative cases', () => {
    it('the current folder is not a button', () => {
      show(segments(['Macintosh HD', 'Users', 'me']));

      const nav = screen.getByRole('navigation', { name: 'Path' });

      expect(within(nav).queryByRole('button', { name: 'me' })).toBeNull();
      expect(within(nav).getAllByText('me')[0]).toHaveAttribute('aria-current', 'location');
    });

    it('the mark is not a button and names the full path', () => {
      withWidths(200);
      show(segments(['Macintosh HD', 'Users', 'me', 'Documents', 'Work']));

      const mark = screen.getByTitle('Macintosh HD/Users/me/Documents/Work');

      expect(mark).toHaveTextContent('…');
      expect(within(screen.getAllByRole('list')[0] as HTMLElement).getAllByRole('button')).toHaveLength(1);
      expect(screen.queryByRole('button', { name: 'Users' })).toBeNull();
      expect(screen.getAllByText('Work')[0]).toHaveAttribute('aria-current', 'location');
    });
  });

  describe('positive cases', () => {
    it('a click on a folder opens it', () => {
      const path = segments(['Macintosh HD', 'Users', 'me']);
      show(path);

      fireEvent.click(screen.getByRole('button', { name: 'Users' }));

      expect(path[1]?.open).toHaveBeenCalledTimes(1);
      expect(path[0]?.open).not.toHaveBeenCalled();
    });

    it('the current folder of a stale panel is a button that lists it again and says so', () => {
      const path = segments(['Macintosh HD', 'Users', 'me']);
      show(path, true);

      const current = screen.getByRole('button', { name: 'me' });
      fireEvent.click(current);

      expect(path[2]?.open).toHaveBeenCalledTimes(1);
      expect(current).toHaveAttribute('aria-current', 'location');
      expect(current).toHaveAccessibleDescription('List this folder again');
    });

    it('the copy measures the current folder in its own weight', () => {
      show(segments(['Macintosh HD', 'Users', 'me']));

      const copy = screen.getAllByRole('list', { hidden: true })[1] as HTMLElement;
      const names = copy.querySelectorAll('.mk-path-name');

      expect(names).toHaveLength(4);
      expect(names[2]).toHaveClass('mk-path-current');
      expect(names[0]).not.toHaveClass('mk-path-current');
    });

    it('the zone comes first', () => {
      show(segments(['Macintosh HD', 'Users', 'me']));

      const items = within(screen.getAllByRole('list')[0] as HTMLElement).getAllByRole('listitem');

      expect(items[0]).toHaveTextContent('Macintosh HD');
      expect(items).toHaveLength(3);
    });
  });
});
