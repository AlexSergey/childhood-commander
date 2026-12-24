import type { BrowseStep, ViewerPlace, ViewerRequest } from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';

import { viewer as ask, CommandRefused } from '../ipc';
import { send } from '../state/connect';

/**
 * Asks for a step through the folder, or for other rows of a text. One of a file that was left meanwhile says nothing:
 * the word of the newer one may come after the answer to the key before.
 */
export const askStep = async (request: ViewerRequest): Promise<void> => {
  try {
    await ask(request);
  } catch (error) {
    if (!(error instanceof CommandRefused && error.refusal.code === 'unknown-viewer')) {
      throw error;
    }
  }
};

/** A step from the picture `viewer`, sent; it is done when the core has answered. */
export const stepTo = async (store: CoreStore, step: BrowseStep, viewer: number): Promise<void> => {
  await send(store, () => askStep({ kind: 'browse', step, viewer }));
};

/** The rows about a place, as the core is asked for them. */
export type PlaceAsked = Omit<Extract<ViewerRequest, { kind: 'show' }>, 'at' | 'kind' | 'viewer'> & {
  readonly at: ViewerPlace;
};

/** Asks the core for the rows of the file `viewer` about a place; `false` when it was refused, or there is no file. */
export const showRowsOf =
  (store: CoreStore, viewer: null | number) =>
  async (rows: PlaceAsked): Promise<boolean> =>
    // The user did nothing that a notice was about.
    viewer !== null && (await send(store, () => askStep({ ...rows, kind: 'show', viewer }), 'keeps')) === null;
