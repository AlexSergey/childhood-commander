/** `text` without its last character (a character, not a code unit). */
export const withoutLast = (text: string): string => Array.from(text).slice(0, -1).join('');
