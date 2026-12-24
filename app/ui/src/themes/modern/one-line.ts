// What would start a new line: a name may hold any of these, and WebKit breaks at the separators even where a line feed
// is collapsed.
const LINE_BREAKS = /[\n\v\f\r\u0085\u2028\u2029]/gu;

/** A text that carries a name or a path, its line breaks drawn as spaces. */
export const oneLine = (text: string): string => text.replace(LINE_BREAKS, ' ');
