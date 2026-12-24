/** The numbers of the requests for a place of one file, whatever mode asks: each is higher than those before. */
export type AskNumbers = {
  /** The core answered the request `answered`: a window drawn anew asks with numbers above those the core knows. */
  readonly know: (answered: number) => void;
  /** The number given last. */
  readonly last: () => number;
  readonly next: () => number;
};

export const createAskNumbers = (): AskNumbers => {
  let number = 0;

  return {
    know: (answered): void => {
      number = Math.max(number, answered);
    },
    last: () => number,
    next: () => (number += 1),
  };
};
