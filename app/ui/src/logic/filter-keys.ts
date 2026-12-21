import type { CursorMove, KeyBinding, KeyChord, PanelId } from '../ipc/bindings.generated';

import { isFileCommand, matches } from './use-keymap';

/** What a bare key of the filter's field does in place of typing: on the panel's rows, or on the list over them. */
export type FilterKey =
  { readonly kind: 'close' } | { readonly kind: 'move'; readonly to: CursorMove } | { readonly kind: 'open' };

// The keys of the field that move the panel's cursor, as the panel's own keys would.
const KEYS: Readonly<Record<string, FilterKey>> = {
  ArrowDown: { kind: 'move', to: { kind: 'next' } },
  ArrowUp: { kind: 'move', to: { kind: 'previous' } },
  End: { kind: 'move', to: { kind: 'last' } },
  Enter: { kind: 'open' },
  Escape: { kind: 'close' },
  Home: { kind: 'move', to: { kind: 'first' } },
  PageDown: { kind: 'move', to: { kind: 'page-down' } },
  PageUp: { kind: 'move', to: { kind: 'page-up' } },
};

/** The act of a bare key; null for a key that is the text's, or one held with ⌘, ⌃ or ⌥. */
export const filterKeyOf = (event: KeyboardEvent): FilterKey | null =>
  event.metaKey || event.ctrlKey || event.altKey ? null : (KEYS[event.key] ?? null);

/** Whether `event` is such a key, pressed in the filter's field of `panel`. */
export const isFilterKeyIn = (panel: PanelId, event: KeyboardEvent): boolean =>
  filterKeyOf(event) !== null &&
  event.target instanceof Element &&
  event.target.closest(`[data-panel="${panel}"] [data-filter-field]`) !== null;

/** ⌘⌫, which deletes back to the start of the text whatever the layout binds it to. */
export const isDeleteToStart = (event: KeyboardEvent): boolean =>
  matches(event, { key: 'Backspace', modifiers: ['command'] });

const FUNCTION_KEY = /^F\d+$/u;

// Select all, copy, paste, cut, undo, redo: the text's, whatever they are bound to.
const TEXT_CHORDS: readonly KeyChord[] = [
  ...['a', 'c', 'v', 'x', 'z'].map((key): KeyChord => ({ key, modifiers: ['command'] })),
  { key: 'z', modifiers: ['shift', 'command'] },
];

/**
 * Whether the native menu would run a file command for `event` pressed in a text field: its key has ⌘ or is a function
 * key, as only those are the menu's (`accelerator`, in the shell). A plain Delete or character bound to one is the
 * text's.
 */
export const isFileCommandOfTheMenu = (event: KeyboardEvent, keymap: readonly KeyBinding[]): boolean =>
  (event.metaKey || FUNCTION_KEY.test(event.key)) &&
  !TEXT_CHORDS.some((chord) => matches(event, chord)) &&
  isFileCommand(event, keymap);
