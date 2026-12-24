import { useState } from 'react';

import type { Text } from '../ipc/bindings.generated';
import type { SlidingText } from './sliding-text';

import { CommandRefused } from '../ipc';
import { useSend } from './use-send';
import { askStep } from './viewer-step';

/** What the field that goes to a place of a text holds and does. */
export type GoTo = {
  /** Why what is typed is no place, once it was sent. */
  readonly refusal: null | Text;
  readonly setText: (text: string) => void;
  readonly submit: () => void;
  readonly text: string;
};

type Asked = {
  /** The core's words on a text it took for no place, in the bytes or in the text that were shown. */
  readonly refused: null | { readonly inBytes: boolean; readonly text: string; readonly words: Text };
  readonly text: string;
  readonly viewer: null | number;
};

const nothingTyped = (viewer: null | number): Asked => ({ refused: null, text: '', viewer });

/**
 * Goes to a line, a part or an offset of the text of `viewer`, or to one of the last two of its bytes, which the core
 * reads. `awaitPlace` is called before it is asked and gives the number to ask with and what takes that back; `onGone`
 * once the core took the place.
 */
export const useGoTo = (
  viewer: null | number,
  isBytes: boolean,
  awaitPlace: SlidingText['awaitGoTo'],
  onGone: () => void,
): GoTo => {
  const send = useSend();
  const [asked, setAsked] = useState(() => nothingTyped(viewer));

  if (asked.viewer !== viewer) {
    setAsked(nothingTyped(viewer));
  }
  const { refused, text } = asked;

  const setRefused = (next: Asked['refused']): void => {
    setAsked((now) => ({ ...now, refused: next }));
  };

  return {
    refusal: refused?.text === text && refused.inBytes === isBytes ? refused.words : null,
    setText: (next): void => {
      setAsked((now) => ({ ...now, refused: null, text: next }));
    },
    submit: (): void => {
      if (viewer === null) {
        return;
      }
      setRefused(null);
      const { asked: number, forget } = awaitPlace();

      send(async () => {
        try {
          await askStep({ asked: number, kind: 'go-to', text, viewer });
          onGone();
        } catch (error) {
          forget();
          if (!(error instanceof CommandRefused && error.refusal.code === 'go-to-refused')) {
            throw error;
          }
          setRefused({ inBytes: isBytes, text, words: error.refusal.text });
        }
      });
    },
    text,
  };
};
