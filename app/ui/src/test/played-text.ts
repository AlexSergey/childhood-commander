import type { FilePlace } from '../logic/sliding-rows';

import { createSlidingText, type RowsAsked, type SlidingText } from '../logic/sliding-text';
import { type LaidOut, layOut, LINE, type MadeText, numbersFrom, rowsOf } from './laid-out-text';
import { createMadeCore, type MadeCore } from './made-core';

const KIB = 1024;

/** The most places that are asked for after one jump, with nothing done since. */
const FEW = 8;

/**
 * The most places that are asked for once the user does nothing more: those of what was done last, and one more when the
 * core moves the text itself.
 */
const FEW_LEFT = 2;

/** How many acts a file goes through. */
const ACTS = 90;

type Log = (line: string) => void;

/** A made file with the core under its text, and the text laid out. */
type Played = {
  readonly acts: Readonly<Record<string, () => void>>;
  /** What was sent and is on its way comes to the core. */
  readonly arrive: () => Promise<void>;
  readonly core: MadeCore;
  /** The oldest view that was told and not taken comes; `false` without any. */
  readonly deliver: () => boolean;
  readonly goTo: (at: FilePlace, isLine: boolean) => void;
  readonly laid: LaidOut;
  readonly log: Log;
  /** A made number below the one given. */
  readonly next: (below: number) => number;
  /** The other mode is asked for; `isSeen`: the viewer says meanwhile that it opens. */
  readonly otherMode: (isSeen: boolean) => void;
  /** From now on nothing is refused, and the view has the height `view`. */
  readonly quieten: (view?: number) => void;
  /** The offsets of the rows of the file as it is now, in the mode it is shown in. */
  readonly rows: () => readonly number[];
  /** All that is under way comes to its end; `false` when that never is. */
  readonly settle: () => Promise<boolean>;
  /** How many requests for rows were sent. */
  readonly shows: () => number;
  readonly text: SlidingText;
};

/** What was sent waits: what it came to is told by a promise. */
const flush = async (): Promise<void> => {
  await Promise.resolve();
  await Promise.resolve();
  await Promise.resolve();
};

const callAll = (calls: (() => void)[]): number => {
  const all = calls.splice(0);

  for (const call of all) {
    call();
  }

  return all.length;
};

/** `isMixed`: its bytes are shown too. */
const open = (seed: number, isMixed: boolean, log: Log): Played => {
  const next = numbersFrom(seed * 104_729);
  const oneOf = <Item>(items: readonly [Item, ...Item[]]): Item => items[next(items.length)] ?? items[0];
  const madeText = (): MadeText => {
    const most = oneOf([80, 80, 8 * KIB]);

    return { bytes: Array.from({ length: 300 + next(700) }, () => 1 + next(most)), windowBytes: KIB * KIB };
  };
  let made = madeText();
  let view = 100 + next(1_000);
  let isWrapped = next(2) === 0;
  let refuses = next(2) === 0;
  let shows = 0;
  const core = createMadeCore(made);
  const refusals: (() => void)[] = [];
  /** What was sent and overtaken: `after` so many more it comes to the core. */
  let onTheirWay: readonly { readonly after: number; readonly request: () => void }[] = [];

  const arriveAll = (): number => {
    const all = onTheirWay;

    onTheirWay = [];
    for (const { request } of all) {
      request();
    }

    return all.length;
  };
  /** A request comes to the core at once, or after some of those sent next. */
  const send = (request: () => void): void => {
    if (next(12) === 0) {
      onTheirWay = [...onTheirWay, { after: 1 + next(4), request }];

      return;
    }
    request();
    const all = onTheirWay.map((each) => ({ ...each, after: each.after - 1 }));

    onTheirWay = all.filter(({ after }) => after > 0);
    for (const late of all) {
      if (late.after === 0) {
        late.request();
      }
    }
  };
  const show = (rows: RowsAsked): Promise<boolean> => {
    shows += 1;
    log(`  show ${JSON.stringify(rows)}`);
    if (refuses && next(15) === 0) {
      log('  refused');

      return next(2) === 0
        ? Promise.resolve(false)
        : new Promise((resolve) => {
            refusals.push(() => {
              resolve(false);
            });
          });
    }
    send(() => {
      core.show(rows);
    });

    return Promise.resolve(true);
  };
  const text = createSlidingText(show, (): (() => void) => () => undefined);
  const heightOf = (offset: number): number => (isWrapped && !core.isHex() && offset % 7 === 0 ? 3 * LINE : LINE);
  const laid = layOut(text, () => view, heightOf, next(2) * 12);
  /** The oldest view that was told and not taken comes, or the newest in place of all. */
  const deliver = (isNewest = false): boolean => {
    const told = isNewest ? core.told.splice(0).at(-1) : core.told.shift();

    if (told === undefined) {
      return false;
    }
    const { body, found } = told;
    const { anchor, answers, gone, rows, size } = body;

    text.receive(body, found);
    log(
      `  told ${JSON.stringify({ anchor, answers, end: rows.at(-1)?.end, found: found?.offset, from: rows[0]?.offset, gone, size })} seen ${JSON.stringify(laid.seen())}`,
    );

    return true;
  };
  const rows = (): readonly number[] => {
    if (!core.isHex()) {
      return rowsOf(made).map(({ offset }) => offset);
    }
    const size = made.bytes.reduce((sum, length) => sum + length, 0);

    return Array.from({ length: Math.ceil(size / 16) }, (_, index) => index * 16);
  };
  const rowPlace = (): FilePlace => ({ kind: 'offset', offset: rows()[next(made.bytes.length)] ?? 0 });
  const otherMode = (isSeen: boolean): void => {
    if (isSeen) {
      text.leave();
    }
    core.told.length = 0;
    core.changeMode();
  };
  const goTo = (at: FilePlace, isLine: boolean): void => {
    const { asked, forget } = text.awaitGoTo();

    if (refuses && next(3) === 0) {
      refusals.push(forget);
    } else {
      send(() => {
        core.goTo(asked, at, isLine);
      });
    }
  };

  core.tell();
  deliver();

  return {
    acts: {
      bar: (): void => {
        text.bar.onGrab();
        for (let moves = 1 + next(4); moves > 0; moves -= 1) {
          text.bar.onMove(next(1_200) / 1_000 - 0.1);
        }
        if (next(3) > 0) {
          text.bar.onDrop();
        }
      },
      change: (): void => {
        made = madeText();
        core.change(made);
      },
      copy: (): void => {
        text.endWait(true);
        send(core.endWish);
      },
      count: core.count,
      encoding: (): void => {
        const encoding = oneOf(['UTF-8', 'KOI8-R']);

        text.endWait(false);
        send(() => {
          core.setEncoding(encoding);
        });
      },
      endFind: (): void => {
        send(core.endFind);
      },
      ends: (): void => {
        text.onKey(oneOf(['Home', 'End']));
      },
      find: (): void => {
        const { asked, begun } = text.beginFind(next(3) === 0);
        const index = next(4) === 0 ? null : next(1_000);

        void begun.then((isBegun) => {
          if (isBegun) {
            send(() => {
              core.find(asked, index);
            });
          }
        });
      },
      found: core.found,
      goToLine: (): void => {
        goTo(rowPlace(), true);
      },
      goToOffset: (): void => {
        goTo(rowPlace(), false);
      },
      keys: (): void => {
        text.onKey(oneOf(['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown']));
      },
      mode: (): void => {
        if (isMixed) {
          otherMode(next(2) === 0);

          return;
        }
        text.leave();
        core.told.length = 0;
        core.leaveAndReturn();
      },
      nudge: (): void => {
        laid.scroll(next(11) - 5);
      },
      // ⌘A too.
      press: (): void => {
        text.endWait(false);
      },
      refusal: (): void => {
        refusals.shift()?.();
      },
      resize: (): void => {
        view = 100 + next(1_500);
        text.onResized();
      },
      side: (): void => {
        text.onKey(oneOf(['ArrowLeft', 'ArrowRight']), true);
      },
      skip: (): void => {
        deliver(true);
      },
      tell: core.tell,
      wheel: (): void => {
        laid.scroll(next(9_000) - 4_500);
      },
      wrap: (): void => {
        isWrapped = !isWrapped;
        text.onResized();
        text.endWait(false);
      },
    },
    arrive: async (): Promise<void> => {
      await flush();
      arriveAll();
      await flush();
    },
    core,
    deliver,
    goTo,
    laid,
    log,
    next,
    otherMode,
    quieten: (height): void => {
      refuses = false;
      text.bar.onDrop();
      if (height !== undefined) {
        view = height;
        text.onResized();
      }
    },
    rows,
    settle: async (): Promise<boolean> => {
      for (let turn = 0; turn < 2_000; turn += 1) {
        const came = arriveAll() + callAll(refusals);

        await flush();
        const hasRead = core.read();

        if (!deliver() && !hasRead && came + onTheirWay.length === 0) {
          return true;
        }
      }

      return false;
    },
    shows: () => shows,
    text,
  };
};

/** Does random acts of a user and of the core, whose answers come late, equal, skipped, replaced and refused. */
const act = async ({ acts, core, deliver, log, next }: Played): Promise<void> => {
  const names = Object.keys(acts);

  for (let turn = 0; turn < ACTS; turn += 1) {
    const which = next(names.length + 14);
    const name = names[which];

    if (name !== undefined) {
      log(name);
      acts[name]?.();
    } else if (which < names.length + 8) {
      core.read();
    } else {
      deliver();
    }
    if (next(2) === 0) {
      await Promise.resolve();
    }
  }
};

/** Once nothing more is done, what is under way comes to an end, and few places are asked for till then. */
const comeToRest = async ({ core, laid, quieten, settle, shows }: Played): Promise<readonly string[]> => {
  quieten();
  const asked = shows();
  // A wheel faster than the answers left the rows behind: they follow by half a window. No wheel gets farther than this.
  const behind = Math.min(Math.round(Math.abs(laid.seen()?.past ?? 0) / (128 * LINE)), 2);
  const most = FEW_LEFT + behind + (core.moves() ? 1 : 0);
  const isQuiet = await settle();

  return [
    ...(isQuiet ? [] : ['never at rest after the acts']),
    ...(shows() - asked > most ? ['asks without input after the acts'] : []),
  ];
};

/** A jump comes to its place, whatever else is under way. */
const jumpAtLast = async (played: Played): Promise<readonly string[]> => {
  const { arrive, core, deliver, goTo, laid, log, next, quieten, rows, settle, text } = played;

  quieten();
  await arrive();
  core.found();
  // What the core does of itself, a place found or another file, is later than the jump; and no key is the text's while it
  // is not shown.
  if (core.moves() || text.rows() === null) {
    await settle();
  }
  while (deliver()) {
    log('  before the jump');
  }
  // The rows of another mode came, which are not drawn before those about the place.
  if (text.rows() === null) {
    await settle();
  }
  const all = rows();
  const end = all.at(-1) ?? 0;
  const offset = all[next(all.length)] ?? 0;
  const [name, wished, jump] = (
    [
      ['End', end, (): unknown => text.onKey('End')],
      ['Home', 0, (): unknown => text.onKey('Home')],
      [
        'a jump',
        offset,
        (): void => {
          text.jump({ kind: 'offset', offset });
        },
      ],
      [
        'a go to',
        offset,
        (): void => {
          goTo({ kind: 'offset', offset }, next(2) === 0);
        },
      ],
    ] as const
  )[next(4)] ?? ['', 0, (): void => undefined];

  log(`--- ${name} ${String(offset)}`);
  jump();
  if (next(2) === 0) {
    // Rows that only fill the view are asked for, and may come to the core before the jump.
    quieten(3_000);
  }
  await settle();
  core.count();
  await settle();
  const { bottom, bottomPart, top = -1 } = laid.seen() ?? {};
  // Rows before the end of the file are not at the top: the last one is at the bottom.
  const isThere = top === wished || (bottom === end && bottomPart === 1 && top <= wished);

  return isThere ? [] : [`${name} is lost`];
};

/** Nothing moves and nothing is asked for, though what is shown is told again and again. */
const stayAtRest = async ({ core, laid, settle, shows }: Played): Promise<readonly string[]> => {
  // Rows that were not drawn, as a request was refused, are asked for once.
  core.tell();
  let isQuiet = await settle();
  const [before, asked] = [JSON.stringify(laid.seen()), shows()];

  for (let turn = 0; turn < 20; turn += 1) {
    core.tell();
    isQuiet = (await settle()) && isQuiet;
  }

  return [
    ...(isQuiet ? [] : ['never at rest']),
    ...(JSON.stringify(laid.seen()) === before ? [] : ['moves at rest']),
    ...(shows() === asked ? [] : ['asks at rest']),
  ];
};

/** Whether the rows shown, if any, hold the place `at`. */
const showsPlace = (text: SlidingText, at: number): boolean => {
  const rows = text.rows() ?? [];
  const [first, last] = [rows[0], rows.at(-1)];

  return first === undefined || last === undefined || (at >= first.offset && at < last.end);
};

/**
 * The other mode is shown, and the first one again: whether no rows without the row `top` were drawn on the way back.
 */
const goAndReturn = async ({ core, deliver, next, otherMode, settle, text }: Played, top: number): Promise<boolean> => {
  let isHeld = true;

  otherMode(next(2) === 0);
  await settle();
  otherMode(next(2) === 0);
  while (core.read()) {
    while (deliver()) {
      isHeld = isHeld && showsPlace(text, top);
    }
    await flush();
  }
  await settle();

  return isHeld;
};

/** There and back, again and again and from anywhere, ends at the row it began at. */
const goThereAndBack = async (played: Played): Promise<readonly string[]> => {
  const { laid, next, settle, text } = played;
  const wrong = new Set<string>();
  const ways = [
    (): void => undefined,
    (): void => {
      text.onKey('End');
    },
    (): void => {
      text.onKey('Home');
    },
    (): void => {
      text.jump({ kind: 'fraction', of: next(10_000) });
    },
    (): void => {
      laid.scroll(next(9_000) - 4_500);
    },
  ];

  for (const go of ways) {
    go();
    await settle();
    const top = laid.top();

    for (let turn = 0; turn < 2; turn += 1) {
      if (!(await goAndReturn(played, top))) {
        wrong.add('rows without the place are drawn');
      }
      if (laid.top() !== top) {
        wrong.add('the way back ends elsewhere');
      }
    }
  }

  return [...wrong];
};

/** The ends are a key away, and by the wheel every row is seen on the way down and up. */
const reachAll = async ({ laid, quieten, rows, settle, shows, text }: Played): Promise<readonly string[]> => {
  const wrong: string[] = [];
  const all = rows();

  quieten(400);
  await settle();
  for (const [key, isThere] of [
    ['End', (): boolean => laid.seen()?.bottom === all.at(-1)],
    ['Home', (): boolean => laid.seen()?.top === 0],
  ] as const) {
    const asked = shows();

    text.onKey(key);
    await settle();
    if (!isThere()) {
      wrong.push(`${key} is not reached`);
    }
    if (shows() - asked > FEW) {
      wrong.push('asks without input');
    }
  }
  for (const step of [360, -360]) {
    const met = new Set<number>();
    const written = laid.writes();

    for (let turn = 0; turn <= all.length; turn += 1) {
      const { bottom = -1, top = 0 } = laid.seen() ?? {};

      for (const offset of all.slice(all.indexOf(top), all.indexOf(bottom) + 1)) {
        met.add(offset);
      }
      laid.scroll(step);
      await settle();
    }
    if (met.size < all.length) {
      wrong.push(`rows are missed by ${String(step)}`);
    }
    if (laid.writes() > written) {
      wrong.push('a slide wrote scrollTop');
    }
  }

  return wrong;
};

/**
 * Plays the made file `seed`; what is wrong with its text at the end, nothing for one that works. `isMixed`: the mode
 * goes from the text to the bytes and back too.
 */
export const play = async (seed: number, isMixed = false, log: Log = () => undefined): Promise<readonly string[]> => {
  const played = open(seed, isMixed, log);

  await act(played);

  const wrong = [
    ...(await comeToRest(played)),
    ...(await jumpAtLast(played)),
    ...(await stayAtRest(played)),
    ...(isMixed ? await goThereAndBack(played) : []),
  ];

  // The bytes have far more rows than the text: no wheel goes over each.
  if (played.core.isHex()) {
    played.otherMode(true);
    await played.settle();
  }

  return [...wrong, ...(await reachAll(played))];
};
