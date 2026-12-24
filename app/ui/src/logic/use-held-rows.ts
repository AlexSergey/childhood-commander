import { useLayoutEffect, useState, useSyncExternalStore } from 'react';

import type { FindView } from '../ipc/bindings.generated';
import type { AskNumbers } from './ask-numbers';

import { useRowsKeys } from './use-rows-keys';

type Held<Body, Shown> = {
  readonly leave: () => void;
  readonly onKey: (key: string, withOption: boolean) => boolean;
  readonly receive: (body: Body, find: FindView | null) => void;
  readonly shown: () => null | Shown;
  readonly subscribe: (changed: () => void) => () => void;
};

/**
 * The rows that `create` holds for one file, and what is shown of them: `body` is told to them, `null` while another
 * mode is shown. They are kept while `numbers`, those of the file's requests, are the same. The keys are taken wherever
 * the focus is in the viewer, but not while it is `paused`.
 */
export const useHeldRows = <Body, Shown, Rows extends Held<Body, Shown>>(
  create: () => Held<Body, Shown> & Rows,
  numbers: AskNumbers,
  body: Body | null,
  find: FindView | null,
  paused: boolean,
): { readonly held: Rows; readonly shown: null | Shown } => {
  const [kept, setKept] = useState(() => ({ held: create(), numbers }));

  if (kept.numbers !== numbers) {
    setKept({ held: create(), numbers });
  }
  const { held } = kept;

  // Before the paint, as the rows of a text.
  useLayoutEffect(() => {
    if (body === null) {
      held.leave();
    } else {
      held.receive(body, find);
    }
  }, [body, find, held]);

  const shown = useSyncExternalStore(held.subscribe, held.shown);

  useRowsKeys(shown !== null && body !== null && !paused, held.onKey);

  return { held, shown };
};
