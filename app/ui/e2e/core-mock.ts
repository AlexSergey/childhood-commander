import type { Page } from '@playwright/test';

import type { EntryView, Event, PanelId, PanelView, Refusal } from '../src/ipc/bindings.generated';

import { type CommandKey, COMMANDS } from '../src/ipc';

// An answer with a script: the events the core pushes after it, or the refusal it rejects with.
export type Scripted = {
  readonly answer: unknown;
  readonly pushes: readonly Event[];
  readonly refusal: null | Refusal;
  readonly scripted: true;
};

type Answers = Partial<Readonly<Record<Exclude<CommandKey, 'subscribe'>, unknown>>>;

/** A command the core answers and then pushes events after, as the real core does (`answering(answer, events)`). */
export const answering = (answer: unknown, pushes: readonly Event[]): Scripted => ({
  answer,
  pushes,
  refusal: null,
  scripted: true,
});

type Holding = { readonly holding: true };

/** A command the core takes and never answers: the UI stays waiting (an answer in flight). */
export const holding = (): Holding => ({ holding: true });

export type Sequenced = { readonly sequence: readonly Scripted[]; readonly sequenced: true };

/** A command answered by each answer in turn; once they are used up, the last one again. */
export const inSequence = (...answers: readonly Scripted[]): Sequenced => ({ sequence: answers, sequenced: true });

/** A command the core refuses with its code and text. */
export const refusing = (refusal: Refusal): Scripted => ({ answer: null, pushes: [], refusal, scripted: true });

/** The commands the page sent since it loaded, in order, with their arguments (the channel left out). */
export const coreCalls = (page: Page): Promise<readonly { args: unknown; command: string }[]> =>
  page.evaluate(() => (globalThis as unknown as { __coreCalls: { args: unknown; command: string }[] }).__coreCalls);

/**
 * The commands the page sent that the mock had no answer for: the app takes the rejection as any refusal, so a spec that
 * did not look would pass on a core that never answered.
 */
export const unansweredCalls = (page: Page): Promise<readonly string[]> =>
  page.evaluate(() => (globalThis as unknown as { __coreUnanswered: string[] }).__coreUnanswered);

// A folder too big to list in the test: `show_rows` is answered by a `panel-changed` whose rows are made in the page.
type Windowed = {
  readonly panel: PanelId;
  readonly view: PanelView;
  readonly windowed: true;
};

/**
 * A command the core answers with the rows asked for by `panel`: `show_rows` pushes a `panel-changed` whose window is built from
 * `first` and `count`, clamped to the view's `total` and to 256, as the engine does; the view is the last one pushed for
 * the panel, `view` until there is one. A row is `file-NNNNNN.txt` with
 * the size `index × 1 024` and a fixed date: the rule of `hugeRow` in fixtures/huge-folder.ts, which cannot be imported
 * into the page.
 */
export const windowed = (panel: PanelId, view: PanelView): Windowed => ({ panel, view, windowed: true });

const SUBSCRIBE = COMMANDS.subscribe;

// The Rust core replaced in the browser, by the command keys of src/ipc/index.ts, injected before the page loads.
// `@tauri-apps/api` calls `window.__TAURI_INTERNALS__.invoke`, so that is all the page needs. `subscribe` is always
// answered and its channel kept, so `pushEvent` can deliver the core's events to it; a scripted answer pushes its events
// after it, and every command is recorded in `window.__coreCalls`.
export const mockCore = async (page: Page, answers: Answers): Promise<void> => {
  // `show_rows`, the two ways up, the native bar and its popups are answered unless a spec gives its own answer: a kit
  // never meets an unanswered command.
  const answered: Answers = {
    completeFolder: null,
    findCommands: [],
    openAncestor: null,
    openParent: null,
    popupMenu: null,
    setMenu: null,
    showRows: null,
    ...answers,
  };
  const table = Object.fromEntries(
    (Object.keys(answered) as (keyof Answers)[]).map((key) => [COMMANDS[key], answered[key]]),
  );

  await page.addInitScript(
    ({ byCommand, subscribe }: { byCommand: Readonly<Record<string, unknown>>; subscribe: string }) => {
      const callbacks = new Map<number, (message: unknown) => void>();
      let nextCallback = 1;
      let channelId: number | undefined;
      let index = 0;
      const turns = new Map<string, number>();
      const recorded: { args: unknown; command: string }[] = [];
      const unanswered: string[] = [];

      // The last view of each panel the core sent.
      const views = new Map<string, { total: number }>();

      const deliver = (event: unknown): void => {
        const sent = event as { panel: string; type: string; view: { total: number } };

        if (sent.type === 'panel-changed') {
          views.set(sent.panel, sent.view);
        }
        const callback = channelId === undefined ? undefined : callbacks.get(channelId);

        callback?.({ index: index++, message: event });
      };

      Object.defineProperty(globalThis, '__coreCalls', { value: recorded });
      Object.defineProperty(globalThis, '__coreUnanswered', { value: unanswered });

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
              unanswered.push(command);

              return Promise.reject(new Error(`The core has no answer for "${command}"`));
            }

            type Script = { answer: unknown; pushes: unknown[]; refusal: unknown; scripted: true };

            const given = byCommand[command] as
              | null
              | Script
              | undefined
              | { holding: true }
              | { panel: string; view: { total: number }; windowed: true }
              | { sequence: Script[]; sequenced: true };
            let answer = given;

            if (typeof given === 'object' && given !== null && 'sequenced' in given) {
              const turn = turns.get(command) ?? 0;

              turns.set(command, turn + 1);
              answer = given.sequence[Math.min(turn, given.sequence.length - 1)];
            }

            if (typeof answer === 'object' && answer !== null && 'windowed' in answer) {
              const { count, first, panel } = (args ?? {}) as unknown as {
                count: number;
                first: number;
                panel: string;
              };

              // The other panel's rows are not the folder's: its window is not answered.
              if (panel !== answer.panel) {
                return Promise.resolve(null);
              }

              const view = views.get(panel) ?? answer.view;
              const start = Math.min(first, view.total);
              const length = Math.min(count, 256, view.total - start);
              const entries = Array.from({ length }, (_, offset): EntryView => {
                const row = start + offset;

                return {
                  extension: 'txt',
                  hidden: false,
                  id: 1000 + row,
                  kind: 'file',
                  modified: 1_700_000_000,
                  name: `file-${String(row).padStart(6, '0')}.txt`,
                  selected: false,
                  size: { bytes: row * 1024, kind: 'bytes' },
                };
              });

              setTimeout(() => {
                deliver({
                  panel: answer.panel,
                  type: 'panel-changed',
                  view: { ...view, rows: { entries, first: start } },
                });
              }, 0);

              return Promise.resolve(null);
            }

            if (typeof answer === 'object' && answer !== null && 'holding' in answer) {
              return new Promise(() => undefined);
            }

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
