import type { FilePlace, FoundPlace } from '../logic/sliding-rows';
import type { RowsAsked } from '../logic/sliding-text';
import type { ShownBody } from '../logic/text-body';

import { bytesAbout, type MadeText, rowsOf, windowAbout } from './laid-out-text';

/**
 * The text of a viewer, and its bytes, as the core's session keeps them: one read at a time, which a newer place
 * cancels, a line that is waited for, a search on a thread of its own, and the number of the last request that the rows
 * answer.
 */
export type MadeCore = {
  /** The file is another one: it is read again about the same place, and searched and counted again. */
  readonly change: (text: MadeText) => void;
  /** The bytes are shown in place of the text, or the text in place of the bytes. */
  readonly changeMode: () => void;
  /** The lines are counted: the one waited for is to be read. */
  readonly count: () => void;
  readonly endFind: () => void;
  /** The one end of the wait for a place: a copy calls it too. */
  readonly endWish: () => void;
  /** Searches for the row `index`, `null` for what is not in the file. */
  readonly find: (asked: number, index: null | number) => void;
  /** The search comes to its end. */
  readonly found: () => void;
  /** `isLine`: a place that is not known before the lines are counted. */
  readonly goTo: (asked: number, at: FilePlace, isLine: boolean) => void;
  readonly isHex: () => boolean;
  /** The info, and back: the rows are read again. */
  readonly leaveAndReturn: () => void;
  /** Whether it will move the text of itself: to a place found, or as the file is another one. */
  readonly moves: () => boolean;
  /** One half of a read: its begin or its end. `false` when none is waited for. */
  readonly read: () => boolean;
  readonly setEncoding: (encoding: string) => void;
  readonly show: (rows: RowsAsked) => void;
  /** Tells what is shown once more. */
  readonly tell: () => void;
  /** What was told and not taken yet. */
  readonly told: Told[];
};

/** What the core tells: the rows, and the place found in the file. */
export type Told = { readonly body: ShownBody; readonly found: FoundPlace | null };

type Place = { readonly at: FilePlace; readonly before: number };

const anew = <Body extends ShownBody>(body: Body): Body => ({ ...body, rows: [...body.rows] });

export const createMadeCore = (made: MadeText): MadeCore => {
  const told: Told[] = [];
  let text = made;
  let [asked, gone, read, encoding] = [0, 0, 1, 'UTF-8'];
  /** The newest request but for those that only fill the view. */
  let moved = 0;
  let place: Place = { at: { kind: 'start' }, before: 0 };
  /** The rows about `place` are waited for; those about a line are not. */
  let isAwaited = false;
  let isCounted = false;
  let isHex = false;
  let isOpening = false;
  let reading: null | Place = null;
  let going: null | { readonly asked: number; readonly at: FilePlace; readonly isFound: boolean } = null;
  let line: null | Place = null;
  let search: null | { readonly asked: number; readonly index: null | number } = null;
  let found: FoundPlace | null = null;
  /** Something of a search is shown, also that nothing was found. */
  let isFindShown = false;
  let body: ShownBody = windowAbout(text, place.at, 0);

  /** The place held, when `at` is the row shown that holds it: a row of the other mode begins elsewhere. */
  const heldPlace = (at: FilePlace): FilePlace => {
    const held = place.at;

    if (isOpening || at.kind !== 'offset' || held.kind !== 'offset') {
      return at;
    }
    const row = body.rows.find(({ offset }) => offset === at.offset);

    return row !== undefined && held.offset >= row.offset && held.offset < row.end ? held : at;
  };
  const rowAt = (index: number): number => {
    const { bytes } = text;

    if (isHex) {
      return (index % Math.ceil(bytes.reduce((sum, length) => sum + length, 0) / 16)) * 16;
    }

    return rowsOf(text)[index % bytes.length]?.offset ?? 0;
  };

  const tell = (): void => {
    if (isOpening) {
      return;
    }
    // Each view and its rows are objects of their own, as they come over the wire.
    body = anew({ ...body, answers: isAwaited ? body.answers : asked });
    told.push({ body, found });
  };
  const endWish = (): void => {
    going = null;
    line = null;
  };
  const askAt = (at: FilePlace, before: number): void => {
    place = { at, before };
    isAwaited = true;
    reading = null;
  };
  const heard = (number: number): void => {
    asked = Math.max(asked, number);
    moved = Math.max(moved, number);
  };
  /** A request that came late is dropped, and answered now when no rows will. */
  const drop = (): void => {
    if (!isAwaited && body.answers < asked) {
      tell();
    }
  };
  const stopFind = (): void => {
    heard(search?.asked ?? 0);
    search = null;
  };
  const forgetFound = (): boolean => {
    const wasShown = isFindShown;

    found = null;
    isFindShown = false;

    return wasShown;
  };
  /** The place to read about next, a line that is counted by now before all; `null` for none. */
  const wanted = (): null | Place => (isCounted && line !== null ? line : isAwaited ? place : null);
  const endRead = ({ at, before }: Place): void => {
    reading = null;
    isAwaited = false;
    isOpening = false;
    if (going?.at === at) {
      gone = going.asked;
      going = null;
    }
    if (line?.at === at) {
      line = null;
    }
    const said = { answers: body.answers, gone, read };

    body = isHex
      ? { ...bytesAbout(text, at, before), ...said }
      : { ...windowAbout(text, at, before), ...said, encoding };
    place = { at, before };
    place = { at: heldPlace({ kind: 'offset', offset: body.anchor }), before };
    tell();
  };

  return {
    change: (next): void => {
      text = next;
      read += 1;
      isCounted = false;
      forgetFound();
      askAt(place.at, place.before);
    },
    changeMode: (): void => {
      endWish();
      stopFind();
      forgetFound();
      isHex = !isHex;
      isOpening = true;
      askAt(place.at, place.before);
    },
    count: (): void => {
      isCounted = true;
    },
    endFind: (): void => {
      stopFind();
      if (forgetFound()) {
        tell();
      }
    },
    endWish,
    find: (number, index): void => {
      endWish();
      stopFind();
      search = { asked: number, index };
    },
    found: (): void => {
      // The worker takes the answer once it is back from the read.
      if (search === null || reading !== null) {
        return;
      }
      const { asked: number, index } = search;
      const row = index === null ? null : rowAt(index);

      stopFind();
      isFindShown = true;
      found = row === null ? null : { column: 0, offset: row };
      if (row === null) {
        tell();
      } else if (!isOpening && body.rows.some(({ offset }) => offset === row)) {
        gone = number;
        body = { ...body, gone };
        tell();
      } else {
        endWish();
        going = { asked: number, at: { kind: 'offset', offset: row }, isFound: true };
        askAt(going.at, 96);
      }
    },
    goTo: (number, at, isLine): void => {
      if (number < moved) {
        drop();

        return;
      }
      heard(number);
      endWish();
      going = { asked: number, at, isFound: false };
      if (!isLine || isHex) {
        askAt(at, 96);

        return;
      }
      line = { at, before: 96 };
      if (isCounted) {
        reading = null;
      }
    },
    isHex: () => isHex,
    leaveAndReturn: (): void => {
      endWish();
      stopFind();
      isOpening = true;
      askAt(place.at, place.before);
    },
    moves: () => search !== null || going?.isFound === true || body.read !== read,
    read: (): boolean => {
      if (reading !== null) {
        endRead(reading);

        return true;
      }
      reading = wanted();

      return reading !== null;
    },
    setEncoding: (next): void => {
      if (next !== encoding) {
        encoding = next;
        isCounted = false;
        endWish();
        stopFind();
        forgetFound();
        askAt(place.at, place.before);
        tell();
      }
    },
    show: ({ asked: number, at, before, fills }): void => {
      const isGoing = going !== null && line === null;
      const isLate = number < asked;

      asked = Math.max(asked, number);
      if (!fills) {
        heard(number);
      }
      if (isLate) {
        drop();

        return;
      }
      if (!fills) {
        endWish();
      } else if (isGoing) {
        return;
      }
      askAt(heldPlace(at), before);
    },
    tell,
    told,
  };
};
