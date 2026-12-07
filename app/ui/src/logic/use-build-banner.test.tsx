import { renderHook } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import type { BuildMode } from '../ipc/bindings.generated';

import { createCoreStore } from '../state/store';
import { coreWrapper } from '../test/core-wrapper';
import { appInfo } from '../test/fixtures';
import { useBuildBanner } from './use-build-banner';

const bannerOf = (build: BuildMode): null | string => {
  const store = createCoreStore();

  store.dispatch({ info: { ...appInfo, build }, type: 'app-info-loaded' });

  return renderHook(() => useBuildBanner(), { wrapper: coreWrapper(store) }).result.current;
};

describe('useBuildBanner', () => {
  describe('negative cases', () => {
    it("no banner before the app's info", () => {
      const { result } = renderHook(() => useBuildBanner(), { wrapper: coreWrapper(createCoreStore()) });

      expect(result.current).toBeNull();
    });

    it('no banner in a release build', () => {
      expect(bannerOf({ kind: 'release' })).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('a dry run says nothing is written outside a sandbox', () => {
      expect(bannerOf({ kind: 'dry-run' })).toBe('Development build · nothing is written outside a sandbox');
    });

    it('a sandbox names its path', () => {
      expect(bannerOf({ kind: 'sandbox', path: '/Users/me/repo/sandbox/demo' })).toBe(
        'Sandbox · /Users/me/repo/sandbox/demo',
      );
    });
  });
});
