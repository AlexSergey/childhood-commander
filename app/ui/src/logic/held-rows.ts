import type { FindView } from '../ipc/bindings.generated';
import type { AskNumbers } from './ask-numbers';
import type { SlidingText } from './sliding-text';
import type { PlaceAsked } from './viewer-step';

import { createGoings } from './goings';

/** The rows of one file, each known by its place in an order that may change: those held about those seen. */
export type HeldRows<Body, Row, Cursor extends RowCursor> = Pick<
  SlidingText,
  'beginFind' | 'endWait' | 'leave' | 'subscribe'
> & {
  /**
   * Asks for another order of the rows, under the number given to `ask`. It `goes` to the place that the core shows
   * then, unless the user did something else since.
   */
  readonly change: (ask: (asked: number) => Promise<boolean>, goes: boolean) => void;
  /** What is known of the row with the cursor: its number in the file, `null` until the row is held. */
  readonly cursorInFile: () => null | { readonly cursor: Cursor; readonly row: number };
  /** The row with the cursor, while it is held. */
  readonly cursorRow: () => null | Row;
  /** The user goes to a row; the last one past the end. */
  readonly point: (to: Cursor) => void;
  /** Where one of the keys that every list has takes the cursor; `null` for another one, or without rows. */
  readonly reachedBy: (key: string) => null | number;
  readonly receive: (body: Body, find: FindView | null) => void;
  /** `null` until the rows are there. */
  readonly shown: () => null | RowsShown<Body, Row, Cursor>;
  /** The rows that are seen, `count` from `first`. */
  readonly showRows: (first: number, count: number) => void;
};

/** A window of rows as the core tells it. */
export type RowsBody<Row> = {
  readonly answers: number;
  readonly first: number;
  readonly gone: number;
  readonly read: number;
  readonly rows: readonly Row[];
  readonly total: number;
};

export type RowsKind<Body, Row, Cursor> = {
  /** Where the cursor is at first. */
  readonly begins: Cursor;
  /**
   * The place in `body`, whose rows are in another order, of the row numbered `row` that the cursor was at; `null` when
   * these rows do not tell. Without it a row is not followed: rows left in one order begin at the first one in another.
   */
  readonly follow?: (body: Body, row: number) => null | number;
  /** The number of a row in the file, whatever the order. */
  readonly numberOf: (row: Row) => number;
  /** The order of the rows, by one read of the file. */
  readonly orderOf: (body: Body) => string;
};

type Range = { readonly count: number; readonly first: number };

type RowCursor = { readonly at: number };

/** What the rows are drawn from. */
type RowsShown<Body, Row, Cursor> = {
  readonly body: Body;
  /** `null` without a row. */
  readonly cursor: Cursor | null;
  /** How many times the cursor was moved, also to where it was: it is brought into sight each time. */
  readonly moves: number;
  readonly rows: ReadonlyMap<number, Row>;
  /** The row at the top as they are drawn anew. */
  readonly top: number;
};

type State<Body, Row, Cursor> = {
  /** The rows asked for that the core has not answered yet, about `row`. */
  asked: null | { readonly number: number; readonly row: number };
  body: Body | null;
  cursor: Cursor;
  /** The number in the file of the row with the cursor, also while the row is not held. */
  cursorRow: null | number;
  find: { readonly isMarked: boolean; readonly query: string };
  gone: number;
  /** The core moved the rows: the scroll that comes of it is not the user's. */
  isMoving: boolean;
  /** The core gave none of what was asked for: nothing is asked again until other rows are seen. */
  isRefused: boolean;
  moves: number;
  /** The order of the rows: of which read of the file, and which one; `null` before the first. */
  order: null | { readonly by: string; readonly read: number };
  /** How many rows are seen. */
  page: number;
  /** The rows seen; `null` until the kit says which once they are drawn, or went far. */
  range: null | Range;
  rows: ReadonlyMap<number, Row>;
  shown: null | RowsShown<Body, Row, Cursor>;
  top: number;
};

/** The rows wished for before the place asked about. */
const BEFORE = 96;

/** The rows beyond each edge of the view that are asked for before they are seen. */
const AHEAD = 48;

/**
 * The rows of one file. A window of the core is limited in rows and in bytes, so the rows about the view are put
 * together from as many as it takes, asked for one after the other; those farther away are let go, and so are those of
 * another order.
 */
export const createHeldRows = <Row, Body extends RowsBody<Row>, Cursor extends RowCursor>(
  { begins, follow, numberOf, orderOf }: RowsKind<Body, Row, Cursor>,
  show: (rows: PlaceAsked) => Promise<boolean>,
  numbers: AskNumbers,
): HeldRows<Body, Row, Cursor> => {
  const listeners = new Set<() => void>();
  const goings = createGoings();
  const state: State<Body, Row, Cursor> = {
    asked: null,
    body: null,
    cursor: begins,
    cursorRow: null,
    find: { isMarked: false, query: 'null' },
    gone: 0,
    isMoving: false,
    isRefused: false,
    moves: 0,
    order: null,
    page: 0,
    range: null,
    rows: new Map(),
    shown: null,
    top: -1,
  };

  const draw = (): void => {
    const { body, cursor, moves, rows, top } = state;

    state.shown = body === null ? null : { body, cursor: body.total === 0 ? null : cursor, moves, rows, top };
    listeners.forEach((changed) => {
      changed();
    });
  };

  const ask = (row: number): Promise<boolean> => {
    const asked = { number: numbers.next(), row };

    goings.told();
    state.asked = asked;

    return show({
      asked: asked.number,
      at: { kind: 'row', row },
      before: BEFORE,
      fills: goings.isWaiting(),
    }).then((isAccepted) => {
      if (!isAccepted && state.asked === asked) {
        state.asked = null;
        state.isRefused = true;
      }

      return isAccepted;
    });
  };

  /** The rows to hold: those seen and some about them. */
  const wanted = (total: number): { readonly end: number; readonly from: number } => {
    const { count, first } = state.range ?? { count: 0, first: state.top };

    return { end: Math.min(first + count + AHEAD, total), from: Math.max(first - AHEAD, 0) };
  };

  const firstMissing = (from: number, end: number): null | number => {
    for (let at = from; at < end; at += 1) {
      if (!state.rows.has(at)) {
        return at;
      }
    }

    return null;
  };

  /** Asks for the first row that is not held: of those seen, else of those about them. */
  const fill = (): void => {
    const { asked, body, isRefused, range } = state;

    if (body === null || range === null || asked !== null || isRefused) {
      return;
    }
    const { end, from } = wanted(body.total);
    const missing =
      firstMissing(range.first, Math.min(range.first + range.count, body.total)) ?? firstMissing(from, end);

    if (missing !== null) {
      void ask(missing);
    }
  };

  /** The core is told where the rows are once a place is waited for no more. No answer is waited for. */
  const tellLeft = (): void => {
    if (state.body !== null && state.range !== null && state.asked === null && goings.endsUntold()) {
      void show({
        asked: numbers.next(),
        at: { kind: 'row', row: state.range.first },
        before: BEFORE,
        fills: false,
      });
    }
  };

  const endWait = (isTold: boolean): void => {
    goings.leave();
    if (isTold) {
      goings.told();
    }
    tellLeft();
  };

  /** The number of the row held at a place. */
  const numberAt = (at: number): null | number => {
    const row = state.rows.get(at);

    return row === undefined ? null : numberOf(row);
  };

  const moveTo = (cursor: Cursor): void => {
    if (cursor.at !== state.cursor.at) {
      state.cursorRow = null;
    }
    state.cursor = cursor;
    state.cursorRow = numberAt(cursor.at) ?? state.cursorRow;
    state.moves += 1;
  };

  /**
   * The rows of `body` with those held about the view, unless they are of another order or marked by another search.
   * Whether they are of the same order.
   */
  const hold = (body: Body, find: FindView | null): boolean => {
    const query = JSON.stringify(find?.query ?? null);
    const isSameQuery = query === state.find.query;
    // The rows are marked once the search is over, and stay so while the next match is looked for.
    const isMarked = (isSameQuery && state.find.isMarked) || (find !== null && find.state.kind !== 'searching');
    const order = { by: orderOf(body), read: body.read };
    const isSameOrder = order.read === state.order?.read && order.by === state.order.by;
    const { end, from } = wanted(body.total);
    const kept =
      isSameOrder && isSameQuery && isMarked === state.find.isMarked
        ? [...state.rows].filter(([at]) => at >= from && at < end)
        : [];

    state.rows = new Map([...kept, ...body.rows.map((row, index) => [body.first + index, row] as const)]);
    state.find = { isMarked, query };
    state.order = order;

    return isSameOrder;
  };

  const goTo = (at: number): void => {
    const { range } = state;

    moveTo({ ...state.cursor, at });
    state.isMoving = true;
    if (range === null || at < range.first || at >= range.first + range.count) {
      // The rows about it are asked for once they are seen.
      state.range = null;
      state.top = at;
    }
  };

  const receive = (body: Body, find: FindView | null): void => {
    const { cursorRow, order } = state;
    const isFirst = state.top < 0;
    const isDropped = order !== null && orderOf(body) !== order.by && (state.body === null || body.read !== order.read);
    const going = body.gone === state.gone ? null : goings.take(body.gone);
    const isGone = going?.isLeft === false;

    numbers.know(body.answers);
    if (state.asked !== null && body.answers >= state.asked.number) {
      const { row } = state.asked;

      state.asked = null;
      state.isRefused = row < body.total && (row < body.first || row >= body.first + body.rows.length) && !isGone;
    }
    state.gone = body.gone;
    state.body = body;
    const isSameOrder = hold(body, find);

    if (!isSameOrder) {
      state.cursorRow = null;
    }
    if (isFirst) {
      goTo(body.first);
    } else if (isGone) {
      goTo(find?.state.kind === 'found' ? find.state.offset : 0);
    } else if (follow !== undefined) {
      const at = isSameOrder || cursorRow === null ? null : follow(body, cursorRow);

      if (at !== null && at !== state.cursor.at) {
        goTo(at);
      }
    } else if (isDropped) {
      // Another order than the one it was left in: a place of that one is none here.
      goTo(0);
    }
    const last = Math.max(body.total - 1, 0);

    state.top = Math.min(state.top, last);
    if (state.cursor.at > last) {
      moveTo({ ...state.cursor, at: last });
    }
    state.cursorRow = numberAt(state.cursor.at) ?? state.cursorRow;
    fill();
    draw();
  };

  return {
    beginFind: (goesOn): ReturnType<SlidingText['beginFind']> => {
      // The search tells the core itself, and it is the later act of the user.
      endWait(true);
      // It begins at the row with the cursor, which the core learns so.
      const begun = goesOn || state.body === null ? Promise.resolve(true) : ask(state.cursor.at);
      const asked = numbers.next();

      state.isMoving = false;
      goings.add(asked);

      return { asked, begun };
    },
    change: (askFor, goes): void => {
      endWait(true);
      const asked = numbers.next();

      state.isMoving = false;
      if (goes) {
        goings.add(asked);
      }
      void askFor(asked).then((isAccepted) => {
        if (!isAccepted) {
          goings.forget(asked);
        }
      });
    },
    cursorInFile: () =>
      state.body === null || state.body.total === 0 || state.cursorRow === null
        ? null
        : { cursor: state.cursor, row: state.cursorRow },
    cursorRow: () => state.rows.get(state.cursor.at) ?? null,
    endWait,
    leave: (): void => {
      if (state.body === null) {
        return;
      }
      goings.clear();
      state.asked = null;
      state.body = null;
      state.isMoving = false;
      state.isRefused = false;
      state.range = null;
      state.rows = new Map();
      draw();
    },
    point: (to): void => {
      if (state.body === null || state.body.total === 0) {
        return;
      }
      moveTo({ ...to, at: Math.min(Math.max(to.at, 0), state.body.total - 1) });
      endWait(false);
      draw();
    },
    reachedBy: (key): null | number => {
      const { at } = state.cursor;
      const page = Math.max(state.page - 1, 1);

      if (state.body === null) {
        return null;
      }
      switch (key) {
        case 'ArrowDown': {
          return at + 1;
        }
        case 'ArrowUp': {
          return at - 1;
        }
        case 'End': {
          return Infinity;
        }
        case 'Home': {
          return 0;
        }
        case 'PageDown': {
          return at + page;
        }
        case 'PageUp': {
          return at - page;
        }
        default: {
          return null;
        }
      }
    },
    receive,
    shown: () => state.shown,
    showRows: (first, count): void => {
      const { range } = state;

      if (state.body === null || (range?.first === first && range.count === count)) {
        return;
      }
      state.range = { count, first };
      state.isRefused = false;
      state.page = count;
      state.top = first;
      if (range?.first !== first) {
        if (range !== null && !state.isMoving) {
          goings.leave();
        }
        state.isMoving = false;
      }
      fill();
      tellLeft();
    },
    subscribe: (changed): (() => void) => {
      listeners.add(changed);

      return (): void => {
        listeners.delete(changed);
      };
    },
  };
};
