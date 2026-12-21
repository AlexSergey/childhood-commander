/** The filter's field: its text, the core's quick text it was last told, and the texts sent since, oldest first. */
export type FilterText = { readonly seen: string; readonly sent: readonly Sent[]; readonly text: string };

export type FilterTextChange =
  | { readonly kind: 'answered'; readonly number: number }
  | { readonly kind: 'refused'; readonly number: number }
  | { readonly kind: 'shown'; readonly quick: string }
  | { readonly kind: 'typed'; readonly number: number; readonly text: string };

/**
 * A text sent whose event the core has not shown yet, and whether its command ended: the two come in either order, as a
 * long event is fetched by the page.
 */
type Sent = { readonly answered: boolean; readonly number: number; readonly text: string };

export const filterTextOf = (quick: string): FilterText => ({ seen: quick, sent: [], text: quick });

/**
 * The core's quick text changed. One sent from here: that one and the older ones are done, and the field may be ahead.
 * Any other (an agent's, or none as the panel left its folder) is shown, unless a text typed since is still on its way.
 */
const shown = (field: FilterText, quick: string): FilterText => {
  const at = field.sent.findIndex((one) => one.text === quick);

  if (at >= 0) {
    return { ...field, seen: quick, sent: field.sent.slice(at + 1) };
  }

  return field.sent.every((one) => one.answered) ? filterTextOf(quick) : { ...field, seen: quick };
};

/** One value, so that a text shown and the text it was shown for never come apart. */
export const filterText = (field: FilterText, change: FilterTextChange): FilterText => {
  switch (change.kind) {
    case 'answered': {
      return {
        ...field,
        sent: field.sent.map((one) => (one.number === change.number ? { ...one, answered: true } : one)),
      };
    }
    case 'refused': {
      return { ...field, sent: field.sent.filter((one) => one.number !== change.number) };
    }
    case 'shown': {
      return shown(field, change.quick);
    }
    case 'typed': {
      const { number, text } = change;
      // One that leaves the quick text as it will be is told by no change: nothing waits for it.
      const same = (field.sent.at(-1)?.text ?? field.seen) === text;

      return { ...field, sent: same ? field.sent : [...field.sent, { answered: false, number, text }], text };
    }
  }
};
