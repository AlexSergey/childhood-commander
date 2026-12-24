import { Fragment, memo, type ReactElement, type ReactNode } from 'react';

import type { CodeRunModel, SelectedModel, TextMarkModel } from '../../logic/models';

type RowTextProps = {
  readonly code: readonly CodeRunModel[];
  readonly marks: readonly TextMarkModel[];
  readonly selected: null | SelectedModel;
  readonly text: string;
};

/** `text` from `start` to `end`, each run of the language in it in its class. */
const codeOf = (text: string, start: number, end: number, code: readonly CodeRunModel[]): ReactNode => {
  const parts: ReactNode[] = [];
  let drawn = start;

  for (const { classes, from, to } of code) {
    const first = Math.max(from, drawn);
    const last = Math.min(to, end);

    if (first >= last) {
      continue;
    }
    parts.push(
      text.slice(drawn, first),
      <span className={classes} key={first}>
        {text.slice(first, last)}
      </span>,
    );
    drawn = last;
  }

  // In one element, which comes into the page with its runs: WebKit looks for the direction of the line anew at each
  // child that comes into it, for some thousands of runs a part of a second a row.
  return parts.length === 0 ? (
    text.slice(start, end)
  ) : (
    <span>
      {parts}
      {text.slice(drawn, end)}
    </span>
  );
};

/** `text` from `start` to `end`, what is selected of it apart. */
const partOf = (
  text: string,
  start: number,
  end: number,
  selected: null | SelectedModel,
  code: readonly CodeRunModel[],
): ReactNode => {
  const from = Math.max(start, selected?.from ?? end);
  const to = Math.min(end, selected?.to ?? end);

  if (from >= to) {
    return codeOf(text, start, end, code);
  }

  return (
    <>
      {codeOf(text, start, from, code)}
      <span className="mk-text-selected">{codeOf(text, from, to, code)}</span>
      {codeOf(text, to, end, code)}
    </>
  );
};

const isSameCode = (one: readonly CodeRunModel[], other: readonly CodeRunModel[]): boolean =>
  one.length === other.length &&
  one.every(({ classes, from, to }, index) => {
    const against = other[index];

    return from === against?.from && to === against.to && classes === against.classes;
  });

const isSame = (one: RowTextProps, other: RowTextProps): boolean =>
  one.text === other.text &&
  isSameCode(one.code, other.code) &&
  one.marks === other.marks &&
  one.selected?.from === other.selected?.from &&
  one.selected?.to === other.selected?.to;

/**
 * The text of a row cut into its marked runs and those between them, and each by what is selected and by the runs of its
 * language. A character is drawn once, whatever marks it.
 */
export const RowText = memo(({ code, marks, selected, text }: RowTextProps): ReactElement => {
  const runs: ReactNode[] = [];
  let drawn = 0;

  const drawPlain = (end: number): void => {
    if (drawn < end) {
      runs.push(<Fragment key={`-${String(drawn)}`}>{partOf(text, drawn, end, selected, code)}</Fragment>);
    }
  };

  for (const { current, from, to } of marks) {
    const start = Math.max(from, drawn);
    const end = Math.min(to, text.length);

    if (start >= end) {
      continue;
    }
    drawPlain(start);
    runs.push(
      <mark className="mk-text-mark" data-current={current ? '' : undefined} key={start}>
        {partOf(text, start, end, selected, code)}
      </mark>,
    );
    drawn = end;
  }
  drawPlain(text.length);

  return <>{runs}</>;
}, isSame);
RowText.displayName = 'RowText';
