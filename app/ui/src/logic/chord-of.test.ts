import { describe, expect, it } from 'vitest';

import { chordOf } from './chord-of';

describe('chordOf', () => {
  describe('negative cases', () => {
    it.each(['Shift', 'Meta', 'Control', 'Alt', 'CapsLock', 'Fn'])('a modifier alone is no chord (%s)', (key) => {
      expect(chordOf(new KeyboardEvent('keydown', { key, shiftKey: true }))).toBeNull();
    });
  });

  describe('positive cases', () => {
    it('a letter with Shift and Command is lower-cased with both', () => {
      const event = new KeyboardEvent('keydown', { key: 'N', metaKey: true, shiftKey: true });

      expect(chordOf(event)).toEqual({ key: 'n', modifiers: ['shift', 'command'] });
    });

    it('the space bar is Space', () => {
      expect(chordOf(new KeyboardEvent('keydown', { key: ' ' }))).toEqual({ key: 'Space', modifiers: [] });
    });

    it('F6 with Shift is ⇧F6', () => {
      expect(chordOf(new KeyboardEvent('keydown', { key: 'F6', shiftKey: true }))).toEqual({
        key: 'F6',
        modifiers: ['shift'],
      });
    });

    it('all four modifiers come in the core order', () => {
      const event = new KeyboardEvent('keydown', {
        altKey: true,
        ctrlKey: true,
        key: 'ArrowUp',
        metaKey: true,
        shiftKey: true,
      });

      expect(chordOf(event)?.modifiers).toEqual(['control', 'option', 'shift', 'command']);
    });
  });
});
