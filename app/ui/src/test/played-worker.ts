import { vi } from 'vitest';

import type { CodeAnswer, CodeRequest } from '../logic/highlighter';

/** A worker as the window sees one: there is none in the unit tests' browser. */
export type PlayedWorker = {
  readonly answer: (answer: CodeAnswer) => void;
  readonly fail: () => void;
  /** Whether it was ended. */
  readonly isEnded: () => boolean;
  readonly requests: readonly CodeRequest[];
};

/**
 * Puts made workers in the place of the browser's, until `vi.unstubAllGlobals()`; the ones started, in their order. Each
 * takes what it is sent by the function that `work` makes of its way to answer, as the worker's own file does; without
 * one it answers only when it is told to.
 */
export const playWorkers = (
  work: (answer: (runs: CodeAnswer) => void) => (request: CodeRequest) => void = () => () => undefined,
): readonly PlayedWorker[] => {
  const started: PlayedWorker[] = [];

  class MadeWorker extends EventTarget {
    private isEnded = false;
    private readonly requests: CodeRequest[] = [];
    private readonly take: (request: CodeRequest) => void;

    constructor() {
      super();
      const answer = (data: CodeAnswer): void => {
        this.dispatchEvent(new MessageEvent('message', { data: structuredClone(data) }));
      };

      this.take = work((runs) => {
        if (!this.isEnded) {
          answer(runs);
        }
      });
      started.push({
        answer,
        fail: () => {
          this.dispatchEvent(new Event('error', { cancelable: true }));
        },
        isEnded: () => this.isEnded,
        requests: this.requests,
      });
    }

    postMessage(request: CodeRequest): void {
      this.requests.push(request);
      this.take(structuredClone(request));
    }

    terminate(): void {
      this.isEnded = true;
    }
  }

  vi.stubGlobal('Worker', MadeWorker);

  return started;
};
