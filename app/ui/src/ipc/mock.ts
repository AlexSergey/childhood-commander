import { Channel } from '@tauri-apps/api/core';
import { mockIPC } from '@tauri-apps/api/mocks';

import type { Event, FieldProblem, Refusal, Text } from './bindings.generated';

import { type CommandKey, COMMANDS } from './commands';

// What the Rust core answers in a test, by the command keys of src/ipc/index.ts.
export type CoreAnswers = Readonly<Record<Exclude<CommandKey, 'subscribe'>, (args: CallArgs) => unknown>>;

export type RecordedCall = { readonly args: CallArgs; readonly command: string };

type CallArgs = Readonly<Record<string, unknown>>;

// The native bar is sent by the screen whatever a test is about: answered unless the test answers it.
const unasked: Partial<CoreAnswers> = { findCommands: (): [] => [], setMenu: (): null => null };

let recorded: RecordedCall[] = [];
let channel: Channel<Event> | undefined;

const isChannel = (value: unknown): value is Channel<Event> => value instanceof Channel;

const keyOf = (command: string): CommandKey | undefined =>
  (Object.keys(COMMANDS) as CommandKey[]).find((key) => COMMANDS[key] === command);

// Replaces the Rust core with the given answers; a command without an answer fails, as an unknown command would.
// `subscribe` is always answered: the mock keeps its channel for `pushEvents`; `setMenu` with `null`.
export const mockCore = (answers: Partial<CoreAnswers>): void => {
  recorded = [];
  channel = undefined;

  mockIPC((command, payload) => {
    const args = (payload ?? {}) as CallArgs;
    const key = keyOf(command);

    recorded.push({ args, command });

    if (key === 'subscribe') {
      channel = isChannel(args.channel) ? args.channel : undefined;

      return;
    }

    const answer = key === undefined ? undefined : (answers[key] ?? unasked[key]);

    if (answer === undefined) {
      throw new Error(`The core has no answer for "${command}" in this test`);
    }

    return answer(args);
  });
};

// Every command since `mockCore`, in order, with its arguments.
export const calls = (): readonly RecordedCall[] => recorded;

// Delivers events to the subscribed channel, as the core would.
export const pushEvents = (...events: readonly Event[]): void => {
  if (channel === undefined) {
    throw new Error('Nothing is subscribed to the core in this test');
  }

  for (const event of events) {
    channel.onmessage(event);
  }
};

// For an answer that refuses: `updateSetting: () => refuse('unknown-setting')`; `fields` for `invalid-fields`.
export const refuse = (
  code: string,
  text: Text = { args: {}, key: 'core.error.internal' },
  fields: readonly FieldProblem[] = [],
): never => {
  const refusal: Refusal = { code, fields: [...fields], text };

  throw Object.assign(new Error(code), refusal);
};
