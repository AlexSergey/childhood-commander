import type { Page } from '@playwright/test';

import type { Event, Refusal } from '../src/ipc/bindings.generated';

import { type CommandKey, COMMANDS } from '../src/ipc';

type Answers = Partial<Readonly<Record<Exclude<CommandKey, 'subscribe'>, unknown>>>;

// An answer with a script: the events the core pushes after it, or the refusal it rejects with.
type Scripted = {
  readonly answer: unknown;
  readonly pushes: readonly Event[];
  readonly refusal: null | Refusal;
  readonly scripted: true;
};

/** A command the core answers and then pushes events after, as the real core does (`answering(answer, events)`). */
export const answering = (answer: unknown, pushes: readonly Event[]): Scripted => ({
  answer,
  pushes,
  refusal: null,
  scripted: true,
});

/** A command the core refuses with its code and text. */
export const refusing = (refusal: Refusal): Scripted => ({ answer: null, pushes: [], refusal, scripted: true });

/** The commands the page sent since it loaded, in order, with their arguments (the channel left out). */
export const coreCalls = (page: Page): Promise<readonly { args: unknown; command: string }[]> =>
  page.evaluate(() => (globalThis as unknown as { __coreCalls: { args: unknown; command: string }[] }).__coreCalls);

const SUBSCRIBE = COMMANDS.subscribe;

// The Rust core replaced in the browser, by the command keys of src/ipc/index.ts, injected before the page loads.
// `@tauri-apps/api` calls `window.__TAURI_INTERNALS__.invoke`, so that is all the page needs. `subscribe` is always
// answered and its channel kept, so `pushEvent` can deliver the core's events to it; a scripted answer pushes its events
// after it, and every command is recorded in `window.__coreCalls`.
export const mockCore = async (page: Page, answers: Answers): Promise<void> => {
  const table = Object.fromEntries(
    (Object.keys(answers) as (keyof Answers)[]).map((key) => [COMMANDS[key], answers[key]]),
  );

  await page.addInitScript(
    ({ byCommand, subscribe }: { byCommand: Readonly<Record<string, unknown>>; subscribe: string }) => {
      const callbacks = new Map<number, (message: unknown) => void>();
      let nextCallback = 1;
      let channelId: number | undefined;
      let index = 0;
      const recorded: { args: unknown; command: string }[] = [];

      const deliver = (event: unknown): void => {
        const callback = channelId === undefined ? undefined : callbacks.get(channelId);

        callback?.({ index: index++, message: event });
      };

      Object.defineProperty(globalThis, '__coreCalls', { value: recorded });

      Object.defineProperty(globalThis, '__TAURI_INTERNALS__', {
        value: {
          invoke: (command: string, args?: { channel?: { id: number } }): Promise<unknown> => {
            recorded.push({
              args: Object.fromEntries(Object.entries(args ?? {}).filter(([name]) => name !== 'channel')),
              command,
            });

            if (command === subscribe) {
              channelId = args?.channel?.id;

              return Promise.resolve();
            }

            if (!(command in byCommand)) {
              return Promise.reject(new Error(`The core has no answer for "${command}"`));
            }

            const answer = byCommand[command] as
              null | undefined | { answer: unknown; pushes: unknown[]; refusal: unknown; scripted: true };

            if (typeof answer !== 'object' || answer === null || !('scripted' in answer)) {
              return Promise.resolve(answer);
            }

            if (answer.refusal !== null) {
              // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors -- the core rejects with its refusal record, not an Error
              return Promise.reject(answer.refusal);
            }

            setTimeout(() => {
              answer.pushes.forEach(deliver);
            }, 0);

            return Promise.resolve(answer.answer);
          },
          transformCallback: (callback: (message: unknown) => void): number => {
            const id = nextCallback++;

            callbacks.set(id, callback);

            return id;
          },
        },
      });

      Object.defineProperty(globalThis, '__deliverCoreEvent', { value: deliver });
    },
    { byCommand: table, subscribe: SUBSCRIBE },
  );
};

// Delivers an event of the core to the page, as the subscribed channel would.
export const pushEvent = async (page: Page, event: Event): Promise<void> => {
  await page.evaluate((message) => {
    (globalThis as unknown as { __deliverCoreEvent: (event: unknown) => void }).__deliverCoreEvent(message);
  }, event);
};
