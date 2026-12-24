import { type KeyboardEvent, type MouseEvent, useEffect, useRef } from 'react';

import type { AnswerModel, QuestionModel } from '../logic/models';

/** How long a guarded question is there before a press answers it, in milliseconds: long enough to be seen. */
const SEEN = 500;

/** A press that answers nothing whenever it ends: a key that was held before. */
const HELD = Number.NEGATIVE_INFINITY;

type AnswerPress = {
  readonly onBlur?: () => void;
  readonly onClick: (event: MouseEvent) => void;
  readonly onKeyDown?: (event: KeyboardEvent) => void;
  readonly onKeyUp?: (event: KeyboardEvent) => void;
  readonly onMouseDown?: (event: MouseEvent) => void;
};

/**
 * The handlers of each answer's button. An answer that destroys takes no second press of a double one: the first may
 * have answered the question before. In a guarded question all but Cancel take only a press that began on the button,
 * that is no second one either, and that began once the question was there for `SEEN`; the times are those of the
 * events. So a press meant for what lay there before opens nothing. What a held key does is the question's `onKeyDown`.
 */
export const useAnswerPress = ({
  guarded,
  id,
}: Pick<QuestionModel, 'guarded' | 'id'>): ((answer: AnswerModel) => AnswerPress) => {
  const drawnRef = useRef(Number.POSITIVE_INFINITY);
  // When the press going on began, by a pointer and by a key.
  const pointerRef = useRef<null | number>(null);
  const keyRef = useRef<null | number>(null);

  useEffect(() => {
    drawnRef.current = performance.now();
    pointerRef.current = null;
    keyRef.current = null;

    return (): void => {
      drawnRef.current = Number.POSITIVE_INFINITY;
    };
  }, [id]);

  return (answer) => {
    if (!guarded || answer.key === 'cancel') {
      return {
        onClick: (event): void => {
          if (answer.tone !== 'danger' || event.detail <= 1) {
            answer.choose();
          }
        },
      };
    }

    return {
      // The key-up of a key held as the window loses the focus never comes.
      onBlur: (): void => {
        keyRef.current = null;
      },
      onClick: (event): void => {
        // A click of no pointer and no key is a press by itself: VoiceOver's.
        const ofPointer = event.detail > 0;
        const began = (ofPointer ? pointerRef : keyRef).current ?? (ofPointer ? HELD : event.timeStamp);

        pointerRef.current = null;
        keyRef.current = null;
        if (event.detail <= 1 && began - drawnRef.current >= SEEN) {
          answer.choose();
        }
      },
      onKeyDown: (event): void => {
        if (event.key === 'Enter' || event.key === ' ') {
          keyRef.current = event.repeat ? HELD : event.timeStamp;
        }
      },
      // Enter clicks as it goes down, Space only after it comes up.
      onKeyUp: (event): void => {
        if (event.key === 'Enter') {
          keyRef.current = null;
        }
      },
      onMouseDown: (event): void => {
        pointerRef.current = event.timeStamp;
      },
    };
  };
};
