import { describe, expect, it } from 'vitest';

import { keyLabel } from './key-label';

describe('keyLabel', () => {
  describe('negative cases', () => {
    it('writes a named key as it is, with no modifier symbols', () => {
      expect(keyLabel({ key: 'F2', modifiers: [] })).toBe('F2');
    });
  });

  describe('positive cases', () => {
    it('writes a single letter in capitals', () => {
      expect(keyLabel({ key: 'c', modifiers: ['command'] })).toBe('⌘C');
    });

    it('writes the modifiers in the macOS order whatever the chord lists first', () => {
      expect(keyLabel({ key: 'F6', modifiers: ['shift', 'control', 'command', 'option'] })).toBe('⌃⌥⇧⌘F6');
    });
  });
});
