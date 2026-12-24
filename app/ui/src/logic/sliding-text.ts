import { type AskNumbers, createAskNumbers } from './ask-numbers';
import { createGoings } from './goings';
import { createRowsSheet, type RowsArea, type RowsSheet, type SheetStep } from './rows-sheet';
import {
  beforeOf,
  beforeSlide,
  endsOf,
  type FilePlace,
  type FoundPlace,
  holds,
  placeIn,
  placeOf,
  type RowPlace,
  type SeenRows,
  slideFrom,
  startsInside,
  type Thumb,
  thumbOf,
  WHOLE,
} from './sliding-rows';
import { digitsOf, hasRow, isHex, isSame, type ShownBody, type ShownRows } from './text-body';

/** The scroll bar of the whole file. */
export type PlaceBarModel = {
  /** The thumb is let go of. */
  readonly onDrop: () => void;
  /** The thumb is taken: until `onDrop` it is where the pointer puts it. */
  readonly onGrab: () => void;
  /** The thumb is moved to `travel`, 0 to 1 of the way it can go. */
  readonly onMove: (travel: number) => void;
  readonly subscribe: (changed: () => void) => () => void;
  /** `null` when the whole file is seen. */
  readonly thumb: () => null | Thumb;
};

/** The rows about a place, as the core is asked for them. */
export type RowsAsked = {
  /** The number of the request: the rows say the last one they answer. */
  readonly asked: number;
  readonly at: FilePlace;
  readonly before: number;
  /** They only fill the view while a place gone to is waited for, which the core waits for still. */
  readonly fills: boolean;
};

/** Asks the core for rows; `false` when it was refused. */
export type ShowRows = (rows: RowsAsked) => Promise<boolean>;

/** The text of one file, or its bytes, as it slides: which of its rows are drawn and where they are put. */
export type SlidingText = {
  /**
   * A place is about to be gone to by the core, by a request of the number `asked`: it comes to the top, unless the user
   * does anything else to the text before it is there. `forget` takes that back, for a place that was refused: the wait
   * before it goes on.
   */
  readonly awaitGoTo: () => { readonly asked: number; readonly forget: () => void };
  readonly bar: PlaceBarModel;
  /**
   * A search is about to be asked for, by a request of the number `asked`: the place it finds is gone to. Unless it
   * `goesOn` from the place found last it begins at the row at the top: the core knows it once `begun` is there, `false`
   * when it refused to.
   */
  readonly beginFind: (goesOn: boolean) => { readonly asked: number; readonly begun: Promise<boolean> };
  /** How many digits the numbers of its rows have room for: never fewer than those of the same mode had. */
  readonly digits: () => number;
  /**
   * The user did something to the text that moves nothing: a place gone to is waited for no more. `isTold`: what is
   * asked of the core next ends its own wait.
   */
  readonly endWait: (isTold: boolean) => void;
  /** Shows a place of the file. */
  readonly jump: (place: FilePlace) => void;
  /** Another mode is shown: its rows are asked for no more; the place is kept. */
  readonly leave: () => void;
  readonly onArea: (area: null | RowsArea) => void;
  /** The rows were drawn: they are put at their place, before the paint. */
  readonly onDrawn: () => void;
  /** Whether the key, pressed with ⌥ or with no modifier, is one of the rows'. */
  readonly onKey: (key: string, withOption?: boolean) => boolean;
  /** The rows have another width or height: the row at the top stays. */
  readonly onResized: () => void;
  readonly onScrolled: () => void;
  /**
   * Takes the rows the core sent and the place found in the file: it is brought into sight when they say so. The bytes
   * of a file that had its text shown, or the other way round, begin at the same place.
   */
  readonly receive: (body: ShownBody, found?: FoundPlace | null) => void;
  /** The rows to draw; `null` until they are known. */
  readonly rows: () => null | ShownRows;
  readonly subscribe: (changed: () => void) => () => void;
  /** Calls `rested` with the rows seen each time the text came to rest: once it was scrolled, or drawn anew. */
  readonly subscribeRest: (rested: (seen: SeenRows) => void) => () => void;
};

const STEPS: ReadonlyMap<string, SheetStep> = new Map([
  ['ArrowDown', 'line-down'],
  ['ArrowUp', 'line-up'],
  ['PageDown', 'page-down'],
  ['PageUp', 'page-up'],
]);

const OPTION_STEPS: ReadonlyMap<string, 'end' | 'start'> = new Map([
  ['ArrowLeft', 'start'],
  ['ArrowRight', 'end'],
]);

/** Calls `act` once nothing was scrolled for a while; the function it gives takes that back. */
export type AtRest = (act: () => void) => () => void;

/** No scroll for so many milliseconds is rest: a flick tells of one each frame. */
const REST = 200;

const afterRest: AtRest = (act) => {
  const timer = setTimeout(act, REST);

  return (): void => {
    clearTimeout(timer);
  };
};

/** The place of the row at the top, whatever its height comes to be. */
const topOf = ({ past, top, topPart }: SeenRows): RowPlace => ({ offset: top, part: topPart, past: Math.min(past, 0) });

const kindOf = (body: ShownBody): 'hex' | 'text' => (isHex(body) ? 'hex' : 'text');

/** Where a body moves the text; `null` when its row at the top stays. */
type Move =
  | null
  | { readonly at: FilePlace; readonly kind: 'gone' | 'jump' }
  | { readonly at: FoundPlace; readonly kind: 'found' };

type State = {
  /** What the core has not answered yet; its `jump` is `null` for a slide and for a jump overtaken by a newer one. */
  asked: null | { jump: FilePlace | null; readonly number: number };
  /**
   * The rows about the place that a mode is to be drawn at: asked for once, as the first of its rows did not hold it.
   * `number` is `null` once that mode was left before it was drawn.
   */
  awaited: null | { readonly number: null | number };
  /** Of the lines and of the offsets of bytes. */
  readonly digits: { hex: number; text: number };
  /** The mode drawn last. */
  drawn: 'hex' | 'text' | null;
  /** The place at the top that the row of the other mode there only holds: that mode has it again when it is back. */
  finer: null | { readonly at: number; readonly row: number };
  /** The last move of the text by the core that is known of. */
  gone: number;
  /** The thumb held by the pointer, or left where it was let go of until the place is there. */
  held: null | Thumb;
  isGrabbed: boolean;
  /** The last body of the core, drawn or not. */
  last: null | ShownBody;
  /** Where the rows are put once they are drawn; those of a slide are only kept there. */
  place: null | { readonly at: RowPlace; readonly isJump: boolean };
  /** The place found that is still to be brought into sight. */
  reveal: FoundPlace | null;
  /** The number of the last search. */
  searched: null | number;
  seen: null | SeenRows;
  /** The rows of the kit, while it has any. */
  sheet: null | RowsSheet;
  shown: null | ShownBody;
  thumb: null | Thumb;
  /** The place wished for since `asked` was asked for: only the last one. */
  wish: FilePlace | null;
};

/**
 * The text of one file. One place is asked for at a time, and the last one wished for goes out after it. `numbers` are
 * those of the file.
 */
export const createSlidingText = (
  show: ShowRows,
  atRest: AtRest = afterRest,
  numbers: AskNumbers = createAskNumbers(),
): SlidingText => {
  const listeners = new Set<() => void>();
  const resters = new Set<(seen: SeenRows) => void>();
  const goings = createGoings();
  const state: State = {
    asked: null,
    awaited: null,
    digits: { hex: 0, text: 0 },
    drawn: null,
    finer: null,
    gone: 0,
    held: null,
    isGrabbed: false,
    last: null,
    place: null,
    reveal: null,
    searched: null,
    seen: null,
    sheet: null,
    shown: null,
    thumb: null,
    wish: null,
  };

  const notify = (): void => {
    listeners.forEach((changed) => {
      changed();
    });
  };

  const setThumb = (thumb: null | Thumb): void => {
    if (thumb?.from !== state.thumb?.from || thumb?.length !== state.thumb?.length) {
      state.thumb = thumb;
      notify();
    }
  };

  const drawThumb = (): void => {
    const isWaiting = state.wish !== null || (state.asked !== null && state.asked.jump !== null);

    if (!state.isGrabbed && !isWaiting) {
      state.held = null;
    }
    if (state.held !== null) {
      setThumb(state.held);
    } else if (state.shown !== null && state.seen !== null) {
      const thumb = thumbOf(state.shown, state.seen);

      setThumb(thumb.length < 1 ? thumb : null);
    } else {
      setThumb(null);
    }
  };

  const ask = (at: FilePlace, jump: FilePlace | null, before: number): Promise<boolean> => {
    const asked = { jump, number: numbers.next() };

    goings.told();
    state.asked = asked;

    return show({ asked: asked.number, at, before, fills: goings.isWaiting() }).then((isAccepted) => {
      if (!isAccepted && state.asked === asked) {
        state.asked = null;
        goOn();
        drawThumb();
      }

      return isAccepted;
    });
  };

  const slide = (): void => {
    if (state.shown === null || state.seen === null || state.asked !== null) {
      return;
    }
    const from = slideFrom(state.shown, state.seen);

    if (from !== null) {
      void ask({ kind: 'offset', offset: from }, null, beforeSlide(state.shown, state.seen));
    }
  };

  let area: null | RowsArea = null;
  let notAtRest = (): void => undefined;

  const viewNow = (): number => area?.view() ?? 0;

  /** The core is told where the text is once the wait is left, so that it waits no more either. No answer is waited for. */
  const tellLeft = (): void => {
    const { seen, shown } = state;

    if (state.asked === null && seen !== null && shown !== null && goings.endsUntold()) {
      void show({
        asked: numbers.next(),
        at: { kind: 'offset', offset: seen.top },
        before: beforeOf(shown, seen),
        fills: false,
      });
    }
  };

  const endWait = (isTold: boolean): void => {
    goings.leave();
    if (isTold) {
      goings.told();
    }
    tellLeft();
  };

  const rest = (): void => {
    const { seen, shown } = state;

    state.sheet?.settle();
    if (seen !== null && shown !== null) {
      resters.forEach((rested) => {
        rested(seen);
      });
    }
  };

  /** `isOwn`: the rows were put where they are by the text itself, not scrolled there. */
  const look = (isOwn = true): void => {
    notAtRest();
    notAtRest = atRest(rest);
    state.seen = state.sheet?.measure() ?? state.seen;
    goings[isOwn ? 'rests' : 'notice'](state.seen, viewNow());
    drawThumb();
    slide();
    tellLeft();
  };

  const jump = (place: FilePlace): void => {
    const { shown } = state;

    if (shown === null) {
      return;
    }
    state.reveal = null;
    // Rows of a file that was read again since are not asked where a place of it is.
    if (shown.read === state.last?.read && startsInside(shown, place)) {
      state.wish = null;
      if (state.asked !== null) {
        state.asked.jump = null;
      }
      state.sheet?.put(placeOf(shown, place), endsOf(shown));
      look();
    } else if (state.asked === null) {
      void ask(place, place, beforeOf(shown, state.seen));
    } else {
      state.wish = place;
    }
  };

  /** A jump the user asked for now. */
  const jumpByUser = (place: FilePlace): void => {
    goings.leave();
    state.finer = null;
    jump(place);
  };

  const goOn = (): void => {
    const { wish } = state;

    if (state.asked === null && wish !== null) {
      state.wish = null;
      jump(wish);
    }
  };

  /** The rows that came are not for the text as it is scrolled now: the last wish goes out, else those where it is. */
  const askAgain = (shown: ShownBody, seen: SeenRows): void => {
    if (state.wish === null) {
      void ask({ kind: 'offset', offset: seen.top }, null, beforeOf(shown, seen));
    } else {
      goOn();
    }
  };

  /** The core moved the text from the finer place, or the rows about it came: another row holds it. */
  const moveFiner = (body: ShownBody, move: Move): void => {
    const { finer, place } = state;

    if (move !== null && finer !== null) {
      const isOfIt = move.kind === 'jump' && place !== null && holds(body, finer.at);

      state.finer = isOfIt ? { ...finer, row: place.at.offset } : null;
    }
  };

  const draw = (body: ShownBody): void => {
    const kind = kindOf(body);

    state.digits[kind] = Math.max(state.digits[kind], digitsOf(body));
    state.drawn = kind;
    state.shown = body;
    notify();
  };

  const reveal = (isMoved: boolean): void => {
    const { reveal: point, sheet, shown } = state;

    if (point !== null && sheet !== null && shown !== null && hasRow(shown, point)) {
      state.reveal = null;
      sheet.reveal(point.offset, area?.mark() ?? null, endsOf(shown), isMoved);
      area?.scrollAcross('mark');
    }
  };

  /** What of `body` moves the text: a place gone to, the place found, or the jump it answers. */
  const moveOf = (body: ShownBody, found: FoundPlace | null, answered: State['asked']): Move => {
    const isNew = state.last !== null && body.gone !== state.last.gone;
    const going = isNew ? goings.take(body.gone) : null;

    if (going !== null) {
      return going.isLeft ? null : { at: { kind: 'offset', offset: body.anchor }, kind: 'gone' };
    }
    if (isNew && found !== null && hasRow(body, found)) {
      return { at: found, kind: 'found' };
    }

    const at = answered?.jump ?? null;

    // The rows of a later request answer it too: a place gone to that was left since.
    return at !== null && startsInside(body, at) ? { at, kind: 'jump' } : null;
  };

  const know = (body: ShownBody): void => {
    state.last = body;
    state.gone = body.gone;
    numbers.know(body.answers);
  };

  const leave = (): void => {
    if (state.last === null) {
      return;
    }
    state.asked = null;
    state.awaited = state.awaited === null ? null : { number: null };
    goings.clear();
    state.held = null;
    state.isGrabbed = false;
    state.last = null;
    state.place = null;
    state.reveal = null;
    state.shown = null;
    state.wish = null;
    notify();
  };

  /** The first rows of a mode are drawn, with the row that holds the place `at` at the top as near as they can. */
  const begin = (body: ShownBody, at: null | number): void => {
    const place = placeIn(body, at === null ? null : { offset: at, part: 0, past: 0 }, null);

    state.awaited = null;
    if (state.asked !== null && body.answers >= state.asked.number) {
      state.asked = null;
    }
    state.finer = at === null ? null : { at, row: place.offset };
    state.place = { at: place, isJump: true };
    draw(body);
  };

  /** Asks once for the rows about `at`; when that is refused, those held are drawn. */
  const askAbout = (body: ShownBody, at: number): void => {
    const asking = ask({ kind: 'offset', offset: at }, null, beforeOf(body, state.seen));
    const awaited = { number: numbers.last() };

    state.awaited = awaited;
    void asking.then((isAccepted) => {
      if (!isAccepted && state.awaited === awaited && state.last !== null) {
        begin(state.last, at);
      }
    });
  };

  /**
   * The first rows of the other mode: the place at the top stays, in whichever row holds it. Where the core moved the
   * text meanwhile it is the core's, and the place that a search `found` is brought into sight. Rows that do not hold it
   * are not drawn: those about it are asked for.
   */
  const change = (body: ShownBody, found: FoundPlace | null): void => {
    const { finer, gone, seen } = state;
    const at = seen === null || body.gone !== gone ? null : finer?.row === seen.top ? finer.at : seen.top;

    // A place gone to since is not left for the one found before it.
    if (body.gone !== gone && body.gone === state.searched && found !== null && hasRow(body, found)) {
      state.reveal = found;
    }
    know(body);
    if (at === null || holds(body, at) || at >= body.size) {
      begin(body, at);

      return;
    }
    const number = state.awaited?.number ?? null;

    if (number === null) {
      askAbout(body, at);
    } else if (body.answers >= number) {
      begin(body, at);
    }
  };

  // A number that is not older ends the wait; the text moves only to rows that hold the place.
  const take = (body: ShownBody, found: FoundPlace | null): void => {
    const answered = state.asked !== null && body.answers >= state.asked.number ? state.asked : null;

    // The rows drawn are still the ones before: a scroll that no event has told of yet counts too.
    state.seen = state.sheet?.measure() ?? state.seen;
    goings.notice(state.seen, viewNow());
    const move = moveOf(body, found, answered);

    know(body);
    if (answered !== null) {
      state.asked = null;
    }
    if (move?.kind === 'gone') {
      // Neither a jump that waits nor one that was sent after the go to is wanted any more.
      if (state.asked !== null) {
        state.asked.jump = null;
      }
      state.wish = null;
      state.reveal = null;
    } else if (move?.kind === 'found') {
      state.reveal = move.at;
    }
    const { place, seen, shown } = state;
    const top = place?.at ?? (seen === null ? null : topOf(seen));
    const isTopHeld = top === null || holds(body, top.offset);

    if (move === null && shown !== null && seen !== null) {
      // They would move the text. A file that ends before its top row has no others.
      if (!isTopHeld && top.offset < body.size) {
        if (state.asked === null) {
          askAgain(shown, seen);
        }
        drawThumb();

        return;
      }
      if (isSame(shown, body)) {
        goOn();
        look();

        return;
      }
    }
    // None of the rows seen is there any more: the place found is gone to from afar.
    const isFar = move?.kind === 'found' ? !isTopHeld : move !== null;

    state.place = {
      at: placeIn(body, top, move === null || move.kind === 'found' ? null : move.at),
      isJump: isFar || place?.isJump === true,
    };
    moveFiner(body, move);
    draw(body);
  };

  const receive = (body: ShownBody, found: FoundPlace | null = null): void => {
    const { awaited, drawn, last, shown } = state;

    if (awaited === null && (drawn === null || drawn === kindOf(body))) {
      take(body, found);

      return;
    }
    state.seen = state.sheet?.measure() ?? state.seen;
    // The rows awaited are of the mode that came last.
    if (shown !== null || (last !== null && kindOf(last) !== kindOf(body))) {
      leave();
    }
    change(body, found);
  };

  return {
    awaitGoTo: (): ReturnType<SlidingText['awaitGoTo']> => {
      const asked = numbers.next();

      goings.add(asked);
      goings.rests(state.sheet?.measure() ?? state.seen, viewNow());

      return {
        asked,
        forget: (): void => {
          goings.forget(asked);
        },
      };
    },
    bar: {
      onDrop: (): void => {
        state.isGrabbed = false;
        drawThumb();
      },
      onGrab: (): void => {
        state.isGrabbed = true;
        state.held = state.thumb;
      },
      onMove: (travel): void => {
        if (!state.isGrabbed || state.held === null) {
          return;
        }
        const { length } = state.held;
        const from = Math.min(Math.max(travel, 0), 1) * (1 - length);

        state.held = { from, length };
        setThumb(state.held);
        jumpByUser(
          travel <= 0
            ? { kind: 'start' }
            : travel >= 1
              ? { kind: 'end' }
              : { kind: 'fraction', of: Math.min(Math.round(from * WHOLE), WHOLE - 1) },
        );
      },
      subscribe: (changed): (() => void) => {
        listeners.add(changed);

        return (): void => {
          listeners.delete(changed);
        };
      },
      thumb: () => state.thumb,
    },
    beginFind: (goesOn): ReturnType<SlidingText['beginFind']> => {
      // The search tells the core itself.
      endWait(true);
      // It is the later act of the user.
      state.wish = null;
      const { last, shown } = state;
      const seen = state.sheet?.measure() ?? state.seen;
      const isKnown = seen?.top === last?.anchor && last?.answers === numbers.last();
      let begun = Promise.resolve(true);

      if (!goesOn && !isKnown && shown !== null && seen !== null) {
        // It takes the place of what was asked for before.
        begun = ask({ kind: 'offset', offset: seen.top }, null, beforeOf(shown, seen));
        drawThumb();
      }

      const asked = numbers.next();

      state.searched = asked;

      return { asked, begun };
    },
    digits: () => state.digits[state.drawn ?? 'text'],
    endWait,
    jump: jumpByUser,
    leave,
    onArea: (next): void => {
      notAtRest();
      area = next;
      state.sheet = next === null ? null : createRowsSheet(next);
    },
    onDrawn: (): void => {
      const { place, sheet, shown } = state;

      goings.notice(sheet?.measure() ?? null, viewNow());
      if (place !== null && shown !== null) {
        state.place = null;
        sheet?.[place.isJump ? 'put' : 'keep'](place.at, endsOf(shown));
      }
      reveal(place?.isJump ?? false);
      goOn();
      look();
      // Near an end another row than the one that holds the place is at the top.
      if (place?.isJump === true && state.finer !== null && state.seen !== null) {
        state.finer = { ...state.finer, row: state.seen.top };
      }
    },
    onKey: (key, withOption = false): boolean => {
      const step = withOption ? undefined : STEPS.get(key);
      const across = withOption ? OPTION_STEPS.get(key) : undefined;

      if (across !== undefined) {
        area?.scrollAcross(across);
        goings.leave();
        tellLeft();
      } else if (step !== undefined) {
        state.sheet?.scroll(step);
        goings.leave();
        look();
      } else if (!withOption && (key === 'Home' || key === 'End')) {
        jumpByUser({ kind: key === 'Home' ? 'start' : 'end' });
      } else {
        return false;
      }

      return true;
    },
    onResized: (): void => {
      const { place, seen, sheet, shown } = state;

      // A scroll that no event has told of yet counts; what the resize itself moves does not.
      goings.notice(sheet?.measure() ?? null, viewNow());
      sheet?.layAnew();
      if (seen !== null && place === null && shown !== null) {
        sheet?.keep(topOf(seen), endsOf(shown));
      }
      look();
    },
    onScrolled: (): void => {
      look(false);
    },
    receive,
    rows: () => state.shown?.rows ?? null,
    subscribe: (changed): (() => void) => {
      listeners.add(changed);

      return (): void => {
        listeners.delete(changed);
      };
    },
    subscribeRest: (rested): (() => void) => {
      resters.add(rested);

      return (): void => {
        resters.delete(rested);
      };
    },
  };
};
