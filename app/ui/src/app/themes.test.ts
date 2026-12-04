import { describe, expect, it } from 'vitest';

import { loadKit, THEME_LOADERS } from './themes';

describe('loadKit', () => {
  describe('negative cases', () => {
    it('loads the shipped modern when the loaders given hold none', async () => {
      expect((await loadKit('plain', {})).name).toBe('modern');
    });

    it('loads modern for a name no loader knows', async () => {
      expect((await loadKit('unheard-of')).name).toBe('modern');
    });
  });

  describe('positive cases', () => {
    it('loads the kit a shipped theme names', async () => {
      const kit = await THEME_LOADERS.modern();

      expect(kit.name).toBe('modern');
      expect(kit.Frame).toBeTypeOf('function');
    });
  });
});
