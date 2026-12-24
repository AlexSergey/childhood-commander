import type { TreeBody, TreeRow } from '../ipc/bindings.generated';
import type { AskNumbers } from './ask-numbers';
import type { PlaceAsked } from './viewer-step';

import { createHeldRows, type HeldRows } from './held-rows';

/** The tree of one file: the rows held about those seen, and the cursor in them. */
export type HeldTree = Omit<
  HeldRows<TreeBody, TreeRow, TreeCursor>,
  'change' | 'cursorInFile' | 'cursorRow' | 'point' | 'reachedBy'
> & {
  /** The number of the node with the cursor; `null` until its row is held. */
  readonly cursorInFile: () => null | number;
  /** Whether the key, pressed with ⌥ or with no modifier, is one of the tree's. */
  readonly onKey: (key: string, withOption: boolean) => boolean;
  /** The user chose a row. */
  readonly point: (at: number) => void;
  /** The user opens or folds the branch `row` at the place `at`. */
  readonly toggle: (row: TreeRow, at: number) => void;
};

type Ask = {
  /** `false` when it was refused. */
  readonly fold: (node: number, open: boolean, asked: number) => Promise<boolean>;
  readonly show: (rows: PlaceAsked) => Promise<boolean>;
};

/** A fold the core has not answered yet. */
type Folding = { readonly asked: number; readonly open: boolean };

type TreeCursor = { readonly at: number };

/** The place of `node` among the rows of `body`, or of the branch that hides it; `null` when it is beyond them. */
const placeOf = ({ first, rows, total }: TreeBody, node: number): null | number => {
  const index = rows.findLastIndex((row) => row.node <= node);

  if (index < 0) {
    return null;
  }
  const isHere = rows[index]?.node === node || index < rows.length - 1 || first + rows.length >= total;

  return isHere ? first + index : null;
};

/** The tree of one file: a branch that opens or folds puts the rows below it at other places. */
export const createHeldTree = ({ fold, show }: Ask, numbers: AskNumbers): HeldTree => {
  const { change, cursorInFile, cursorRow, point, reachedBy, receive, ...held } = createHeldRows<
    TreeRow,
    TreeBody,
    TreeCursor
  >(
    { begins: { at: 0 }, follow: placeOf, numberOf: ({ node }) => node, orderOf: ({ folds }) => String(folds) },
    show,
    numbers,
  );
  const foldings = new Map<number, Folding>();

  /** Whether the branch is open once the core has answered. */
  const willBeOpen = ({ node, open }: TreeRow): boolean => foldings.get(node)?.open ?? open;

  const toggle = (row: TreeRow, at: number): void => {
    const { node } = row;
    const open = !willBeOpen(row);

    point({ at });
    change((asked) => {
      const folding = { asked, open };

      foldings.set(node, folding);

      return fold(node, open, asked).then((isAccepted) => {
        if (!isAccepted && foldings.get(node) === folding) {
          foldings.delete(node);
        }

        return isAccepted;
      });
    }, false);
  };

  /** What `→`, `←` and Enter do on `row`, at the place `at`; whether the key is one of them. */
  const turn = (key: string, row: null | TreeRow, at: number): boolean => {
    if (key !== 'ArrowLeft' && key !== 'ArrowRight' && key !== 'Enter') {
      return false;
    }
    if (row === null) {
      return true;
    }
    const isBranch = row.children > 0;
    const isOpen = isBranch && willBeOpen(row);

    if (key === 'Enter' ? isBranch : key === 'ArrowLeft' ? isOpen : isBranch && !isOpen) {
      toggle(row, at);
    } else if (key === 'ArrowLeft' && row.parent !== null) {
      point({ at: row.parent });
    } else if (key === 'ArrowRight' && isOpen && row.open) {
      // Its children are there: a branch that is being opened has none yet.
      point({ at: at + 1 });
    }

    return true;
  };

  return {
    ...held,
    cursorInFile: () => cursorInFile()?.row ?? null,
    onKey: (key, withOption): boolean => {
      const shown = held.shown();

      if (withOption || shown === null) {
        return false;
      }
      const to = reachedBy(key);

      if (to !== null) {
        point({ at: to });

        return true;
      }

      return turn(key, cursorRow(), shown.cursor?.at ?? 0);
    },
    point: (at): void => {
      point({ at });
    },
    receive: (body, find): void => {
      foldings.forEach(({ asked }, node) => {
        if (body.answers >= asked) {
          foldings.delete(node);
        }
      });
      receive(body, find);
    },
    toggle,
  };
};
