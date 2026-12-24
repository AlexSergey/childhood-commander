/** A parse that goes on by steps, `null` until the last one gives the tree. */
export type Steps<Tree> = { readonly advance: () => null | Tree };

/**
 * How much a parse may keep, in numbers of its stacks. Nearly every ordinary text keeps less than a third of it; a header
 * full of macros comes near it, and a rare one passes it and is plain. One made to be hard keeps gigabytes within a
 * second: neither its length nor the time says so.
 */
export const MOST_KEPT = 30_000_000;

/** What a stack keeps beside its numbers. */
const STACK = 60;

/** What a parser made for a place inside the text keeps before it runs. */
const INNER = 600;

/** The first stack of the parser at work, and how many parsers were made inside others so far. */
type AtWork = { readonly inner: number; readonly stack: null | object };

const isObject = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null;

const lengthOf = (value: unknown): number => (isObject(value) && typeof value.length === 'number' ? value.length : 0);

/** What is at work in `parse`: itself, or a parse inside it. */
const atWork = (parse: unknown): AtWork => {
  let [now, inner] = [parse, 0];

  while (isObject(now)) {
    const { baseParse, inner: made, innerDone, stacks } = now;

    if (Array.isArray(stacks)) {
      const stack: unknown = stacks[0];

      return { inner, stack: isObject(stack) ? stack : null };
    }
    inner += lengthOf(made);
    const next: unknown = Array.isArray(made) && typeof innerDone === 'number' ? made[innerDone] : null;

    now = isObject(baseParse) ? baseParse : isObject(next) ? next.parse : null;
  }

  return { inner, stack: null };
};

/**
 * The tree of `parse`; `null` once it keeps more than `MOST_KEPT`. At each error a parser splits its stack and keeps the
 * one before, and it makes one more parser for each place in another language, all before the first of them runs. Both
 * are read from fields that its types do not name: where they are not found the parse goes on unbounded.
 */
export const parseWithin = <Tree>(parse: Steps<Tree>): null | Tree => {
  let kept = 0;
  let last: AtWork = { inner: 0, stack: null };

  for (;;) {
    const tree = parse.advance();

    if (tree !== null) {
      return tree;
    }
    const now = atWork(parse);

    kept += Math.max(now.inner - last.inner, 0) * INNER;
    if (now.stack !== null && now.stack !== last.stack) {
      kept += lengthOf((now.stack as { readonly stack?: unknown }).stack) + STACK;
    }
    if (kept > MOST_KEPT) {
      return null;
    }
    last = now;
  }
};
