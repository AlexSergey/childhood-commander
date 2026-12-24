import type { KeyBinding, KeyChord } from '../ipc/bindings.generated';

import { matches } from './use-keymap';

const LETTER_CODE = /^Key([A-Z])$/u;
const LETTER_NOT_LATIN = /^(?!\p{Script=Latin})\p{L}$/u;

/**
 * Whether the key press is the chord by the Latin letter of the key's place. Only a key that types one letter of
 * another script, as in a Cyrillic layout, is read so: a Latin layout goes by its own letters, wherever they are.
 */
export const matchesByPlace = (event: KeyboardEvent, chord: KeyChord): boolean => {
  const letter = LETTER_NOT_LATIN.test(event.key) ? LETTER_CODE.exec(event.code)?.[1] : undefined;

  return letter !== undefined && matches(event, chord, letter);
};

/**
 * The binding of a key press in the viewer's keymap: by what the key types and, when that is none, by the letter of its
 * place. Every look into that keymap goes through here. The panels' has no such rule, as a letter there is typed into
 * the quick search.
 */
export const viewerBinding = (event: KeyboardEvent, keymap: readonly KeyBinding[]): KeyBinding | undefined =>
  keymap.find(({ chord }) => matches(event, chord)) ?? keymap.find(({ chord }) => matchesByPlace(event, chord));
