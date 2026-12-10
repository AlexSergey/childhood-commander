import type { KeyChord, Modifier } from '../ipc/bindings.generated';

const SYMBOLS: Readonly<Record<Modifier, string>> = {
  command: '⌘',
  control: '⌃',
  option: '⌥',
  shift: '⇧',
};

// The order macOS writes the modifiers in.
const ORDER: readonly Modifier[] = ['control', 'option', 'shift', 'command'];

/** A chord as macOS writes it: modifiers in its order, then the key (`F2`, `⇧F6`). */
export const keyLabel = (chord: KeyChord): string => {
  const modifiers = ORDER.filter((modifier) => chord.modifiers.includes(modifier))
    .map((modifier) => SYMBOLS[modifier])
    .join('');

  return `${modifiers}${chord.key.length === 1 ? chord.key.toUpperCase() : chord.key}`;
};
