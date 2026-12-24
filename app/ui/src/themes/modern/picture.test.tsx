import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { PictureModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { Picture } from './picture';

const model = (over: Partial<PictureModel> = {}): PictureModel => ({
  address: 'data:image/png;base64,',
  failed: false,
  label: 'Picture: a.png',
  onArea: vi.fn(),
  onFailed: vi.fn(),
  onImage: vi.fn(),
  onLoaded: vi.fn(),
  reading: false,
  ...over,
});

const show = (over: Partial<PictureModel> = {}): ReturnType<typeof render> =>
  render(
    <I18nProvider core={dictionary} locale="en">
      <Picture model={model(over)} />
    </I18nProvider>,
  );

describe('Picture', () => {
  describe('negative cases', () => {
    it('a picture that could not be drawn says so in its place', () => {
      show({ failed: true });

      expect(screen.getByRole('alert')).toHaveTextContent('The picture could not be drawn.');
      expect(screen.queryByRole('img')).not.toBeInTheDocument();
    });

    it('nothing is said of a picture that is not waited for', () => {
      show();

      expect(screen.getByRole('status')).toBeEmptyDOMElement();
    });

    it("the web view's own menu does not open on a picture", () => {
      show();

      expect(fireEvent.contextMenu(screen.getByRole('img'))).toBe(false);
    });
  });

  describe('positive cases', () => {
    it('a picture that is waited for is said to be read, to VoiceOver too', () => {
      show({ reading: true });

      expect(screen.getByRole('status')).toHaveTextContent('Reading…');
    });

    it('the picture has its name', () => {
      show();

      const image = screen.getByRole('img', { name: 'Picture: a.png' });

      expect(image).toHaveAttribute('draggable', 'false');
      expect(image).toHaveAttribute('decoding', 'async');
      expect(image).not.toHaveAttribute('style');
    });

    it('tells how it loaded', () => {
      const onLoaded = vi.fn();
      const onFailed = vi.fn();
      show({ onFailed, onLoaded });

      fireEvent.load(screen.getByRole('img'));
      fireEvent.error(screen.getByRole('img'));

      expect(onLoaded).toHaveBeenCalledWith(screen.getByRole('img'));
      expect(onFailed).toHaveBeenCalled();
    });
  });
});
