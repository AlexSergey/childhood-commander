import type { SeenRows } from './sliding-rows';

/** The places gone to that the core has not shown yet; the one asked for last counts. */
export type Goings = {
  /** The request `asked` goes to a place. */
  readonly add: (asked: number) => void;
  readonly clear: () => void;
  /** Whether the user did something else and the core does not know it yet: it does from now on. */
  readonly endsUntold: () => boolean;
  /** The request `asked` was refused: the one before it counts again. */
  readonly forget: (asked: number) => void;
  /** Whether the core waits for a place that the user still wants. */
  readonly isWaiting: () => boolean;
  /** The user did something else: no place is gone to any more. */
  readonly leave: () => void;
  /** Leaves them when the user scrolled since `rests`; rows that moved as the view changed its height were not. */
  readonly notice: (seen: null | SeenRows, view: number) => void;
  /** The text is where it was put, not scrolled there. */
  readonly rests: (seen: null | SeenRows, view: number) => void;
  /** The core shows the place of the request `asked`, and waits for none before it; `null` for another request. */
  readonly take: (asked: number) => null | { readonly isLeft: boolean };
  /** What is asked of the core next ends its own wait, when they were left. */
  readonly told: () => void;
};

type Going = {
  /** The number of its request. */
  readonly asked: number;
  /** The user did something else since. */
  isLeft: boolean;
  /** The core knows that it is left. */
  isTold: boolean;
};

export const createGoings = (): Goings => {
  let all: readonly Going[] = [];
  /** Where the text was put last, to tell a scroll by. */
  let still = { past: 0, top: -1, view: 0 };

  const last = (): Going | undefined => all.at(-1);
  const leave = (): void => {
    for (const each of all) {
      each.isLeft = true;
    }
  };

  return {
    add: (asked): void => {
      all = [...all, { asked, isLeft: false, isTold: false }];
    },
    clear: (): void => {
      all = [];
    },
    endsUntold: (): boolean => {
      const going = last();
      const isUntold = going?.isLeft === true && !going.isTold;

      if (isUntold) {
        going.isTold = true;
      }

      return isUntold;
    },
    forget: (asked): void => {
      all = all.filter((each) => each.asked !== asked);
    },
    isWaiting: () => last()?.isLeft === false,
    leave,
    notice: (seen, view): void => {
      if (seen !== null && view === still.view && (seen.top !== still.top || Math.abs(seen.past - still.past) > 1)) {
        leave();
      }
    },
    rests: (seen, view): void => {
      still = { past: seen?.past ?? 0, top: seen?.top ?? -1, view };
    },
    take: (asked): null | { readonly isLeft: boolean } => {
      const index = all.findIndex((each) => each.asked === asked);
      const taken = all[index] ?? null;

      all = all.slice(index + 1);

      return taken;
    },
    told: (): void => {
      const going = last();

      if (going?.isLeft === true) {
        going.isTold = true;
      }
    },
  };
};
