import { renderHook, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { ThemeKit } from '../kit';
import type { ThemeLoaders } from './themes';

import { plainKit } from '../test/plain-kit';
import { useThemeKit } from './use-theme-kit';

const reject = (): Promise<ThemeKit> => Promise.reject(new Error('chunk missing'));

describe('useThemeKit', () => {
  describe('negative cases', () => {
    it('has no kit and no problem until the first theme has loaded', () => {
      const { result } = renderHook(() => useThemeKit('modern', { modern: () => new Promise(() => undefined) }));

      expect(result.current).toEqual({ kit: null, problem: null });
    });

    it('reports no kit when modern itself does not load', async () => {
      const { result } = renderHook(() => useThemeKit('modern', { modern: reject }));

      await waitFor(() => {
        expect(result.current).toEqual({ kit: null, problem: 'none' });
      });
    });

    it('keeps the previous kit when the next theme and modern both fail', async () => {
      const working = (): Promise<ThemeKit> => Promise.resolve(plainKit);
      let loaders: ThemeLoaders = { modern: working, other: working };
      const { rerender, result } = renderHook(({ theme }) => useThemeKit(theme, loaders), {
        initialProps: { theme: 'other' },
      });

      await waitFor(() => {
        expect(result.current.kit).toBe(plainKit);
      });
      loaders = { modern: reject, other: reject };
      rerender({ theme: 'other' });
      await waitFor(() => {
        expect(result.current.problem).toBe('none');
      });

      expect(result.current.kit).toBe(plainKit);
    });
  });

  describe('positive cases', () => {
    it('falls back to modern for a theme that fails', async () => {
      const { result } = renderHook(() =>
        useThemeKit('other', { modern: () => Promise.resolve(plainKit), other: reject }),
      );

      await waitFor(() => {
        expect(result.current).toEqual({ kit: plainKit, problem: 'fallback' });
      });
    });
  });
});
