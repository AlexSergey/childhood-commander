import type { KeyChord, Modifier } from '../ipc/bindings.generated';

const MODIFIER_KEYS: readonly string[] = ['Alt', 'CapsLock', 'Control', 'Fn', 'Meta', 'Shift'];

// The core's order of the modifiers (`Modifier` in the core), the order a stored chord has.
const HELD: readonly (readonly [Modifier, (event: KeyboardEvent) => boolean])[] = [
  ['control', (event): boolean => event.ctrlKey],
  ['option', (event): boolean => event.altKey],
  ['shift', (event): boolean => event.shiftKey],
  ['command', (event): boolean => event.metaKey],
];

/**
 * The chord of a key press as `matches` reads it (a one-letter key lower-cased, `' '` as `Space`, the modifiers held
 * in the core's order); `null` for a modifier alone.
 */
export const chordOf = (event: KeyboardEvent): KeyChord | null => {
  if (MODIFIER_KEYS.includes(event.key)) {
    return null;
  }
  const key = event.key === ' ' ? 'Space' : event.key.length === 1 ? event.key.toLowerCase() : event.key;

  return { key, modifiers: HELD.filter(([, held]) => held(event)).map(([modifier]) => modifier) };
};
