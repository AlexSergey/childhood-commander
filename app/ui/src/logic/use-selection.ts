import { useCallback, useEffect, useEffectEvent, useLayoutEffect, useMemo, useRef, useState } from 'react';

import type { CopyWhat, TextPoint, TextRow, ViewerView } from '../ipc/bindings.generated';
import type { HexPointerModel, HexRowModel, TextPointerModel, TextRowModel } from './models';
import type { SlidingText } from './sliding-text';

import { bytesSelected, hexPressed, type HexSelection, hexTaken, isSameHex, type SelectedBytes } from './hex-selection';
import { onSelection, type SelectionAct } from './selection-acts';
import { selectedIn, type TextSelection, wordAt } from './text-selection';
import { isTextField } from './use-keymap';
import { useSend } from './use-send';
import { askStep } from './viewer-step';

const START: TextPoint = { column: 0, offset: 0 };

type Selection = HexSelection | TextSelection;

/**
 * What a selection is of: a text, bytes, a table, a tree or a document; `null` for another mode. In a table and a tree
 * a move of the cursor ends it.
 */
const textOf = (view: null | ViewerView, moves: number): null | string => {
  if (view?.body.kind === 'table' || view?.body.kind === 'tree') {
    return [view.body.kind, view.viewer, view.body.read, moves].join(' ');
  }
  if (view?.body.kind === 'hex' || view?.body.kind === 'markdown') {
    return [view.body.kind, view.viewer, view.body.read].join(' ');
  }

  return view?.body.kind === 'text' ? ['text', view.viewer, view.body.encoding, view.body.read].join(' ') : null;
};

/** Whether a part of the document shown is selected: by the web view itself, which copies it too. */
export const isPartSelected = (view: null | ViewerView): boolean => {
  const selection = view?.body.kind === 'markdown' ? window.getSelection() : null;

  return selection !== null && !selection.isCollapsed;
};

/** What the core is to copy; `null` when nothing is selected. */
const wantedOf = (selection: Selection): CopyWhat | null => {
  if ('all' in selection) {
    return { kind: 'all' };
  }
  if ('pane' in selection) {
    const { from, pane, to } = selection;

    return from === to ? null : { asText: pane === 'text', from, kind: 'bytes', to };
  }
  const { from, to } = selection;

  return from.offset === to.offset && from.column === to.column ? null : { from, kind: 'text', to };
};

const isSame = (one: TextPoint, other: TextPoint): boolean =>
  one.offset === other.offset && one.column === other.column;

/** What a press at `at` selects in `rows`. */
const pressed = (rows: readonly TextRow[], at: TextPoint, clicks: number): TextSelection => {
  const row = clicks < 2 ? undefined : rows.find(({ offset }) => offset === at.offset);

  if (row === undefined) {
    return { from: at, to: at };
  }
  const { end, offset, text } = row;

  if (clicks > 2) {
    return { from: { column: 0, offset }, to: { column: 0, offset: end } };
  }
  const [from, to] = wordAt(text, at.column);

  return { from: { column: from, offset }, to: { column: to, offset } };
};

type Kept = { readonly of: null | string; readonly selection: null | Selection };

type Of = {
  /** What the cursor of the table or the tree shown is on, which is copied while not all of it is selected. */
  readonly chosen: () => CopyWhat | null;
  readonly endWait: SlidingText['endWait'];
  /** How many times that cursor was moved. */
  readonly moves: number;
  /** The rows of the text drawn now. */
  readonly rows: () => null | readonly TextRow[];
};

/**
 * What is selected in the text, the bytes, the table or the tree shown and what the pointer does to it. It is kept by
 * its places in the file, so the rows may go and come; it goes with the text it is of: another file, mode or encoding,
 * or a file that is read again.
 *
 * ⌘C and the copy event of the Edit menu do the same. The web view may tell the page of both for one press: the event is
 * dropped until the keys are let go. WebKit tells of no letter let go while ⌘ is held, so any key let go ends it, and so
 * does a new press. In a field both are the field's, and so they are the web view's while it has a part of a document
 * selected; with none of it selected the whole file is copied.
 */
export const useSelection = (
  view: null | ViewerView,
  paused: boolean,
  { chosen, endWait, moves, rows }: Of,
): {
  /** Whether all of what is shown is selected. */
  readonly all: boolean;
  readonly hexPointer: HexPointerModel;
  readonly hexSelection: null | SelectedBytes;
  readonly pointer: TextPointerModel;
  /** A press in the document: the web view selects from there. */
  readonly press: () => void;
  readonly selection: null | TextSelection;
} => {
  const send = useSend();
  const of = textOf(view, moves);
  const [kept, setKept] = useState<Kept>({ of, selection: null });
  // What is selected now, also before it is drawn: ⌘C may come right after ⌘A.
  const nowRef = useRef<null | Selection>(null);
  const viewer = view?.viewer ?? null;
  const body = view?.body;
  const read = body !== undefined && 'read' in body ? body.read : null;

  if (kept.of !== of) {
    setKept({ of, selection: null });
  }
  useLayoutEffect(() => {
    nowRef.current = null;
  }, [of]);

  const select = useCallback((selection: Selection): void => {
    nowRef.current = selection;
    setKept((before) => ({ ...before, selection }));
  }, []);
  const press = useCallback((): void => {
    nowRef.current = null;
    setKept((before) => (before.selection === null ? before : { ...before, selection: null }));
  }, []);
  const isDocument = body?.kind === 'markdown';
  const wantedNow = useEffectEvent((): CopyWhat | null =>
    isDocument ? { kind: 'all' } : nowRef.current === null ? chosen() : wantedOf(nowRef.current),
  );
  // Left to the web view then, which has it selected.
  const isLeft = useEffectEvent(
    (event: Event): boolean => isTextField(event.target) || isPartSelected(view) || wantedNow() === null,
  );
  const act = useEffectEvent((asked: SelectionAct): void => {
    if (asked === 'select-all') {
      endWait(false);
      if (isDocument) {
        window.getSelection()?.removeAllRanges();
      }
      select({ all: true });

      return;
    }
    const wanted = wantedNow();

    // The copy itself ends the core's wait.
    endWait(wanted !== null);
    if (wanted !== null && viewer !== null && read !== null) {
      send(() => askStep({ kind: 'copy', read, viewer, what: wanted }));
    }
  });

  const isListening = of !== null && !paused;

  useEffect(() => {
    if (!isListening) {
      return;
    }
    let isHeld = false;
    let isCopied = false;

    const onKeyDown = ({ repeat }: KeyboardEvent): void => {
      if (!repeat) {
        isHeld = true;
        isCopied = false;
      }
    };
    const letGo = (): void => {
      isHeld = false;
      isCopied = false;
    };
    // The web view disables Copy of the menu unless this is answered.
    const onBeforeCopy = (event: Event): void => {
      if (!isLeft(event)) {
        event.preventDefault();
      }
    };
    const onCopy = (event: Event): void => {
      if (isLeft(event)) {
        return;
      }
      event.preventDefault();
      if (!isCopied) {
        act('copy');
      }
    };
    // Select All of the menu asks the page here, on the body; a drag does on what is under it.
    const onSelectStart = (event: Event): void => {
      if (event.target === document.body) {
        event.preventDefault();
        act('select-all');
      }
    };
    const stop = onSelection((asked) => {
      act(asked);
      isCopied = asked === 'copy' && isHeld;
    });

    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('keyup', letGo, true);
    window.addEventListener('blur', letGo);
    window.addEventListener('beforecopy', onBeforeCopy);
    window.addEventListener('copy', onCopy);
    window.addEventListener('selectstart', onSelectStart);

    return (): void => {
      stop();
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('keyup', letGo, true);
      window.removeEventListener('blur', letGo);
      window.removeEventListener('beforecopy', onBeforeCopy);
      window.removeEventListener('copy', onCopy);
      window.removeEventListener('selectstart', onSelectStart);
    };
  }, [isListening]);

  const pointer = useMemo(
    (): TextPointerModel => ({
      onDrag: (to): void => {
        const now = nowRef.current;

        if (now !== null && !('all' in now) && !('pane' in now) && !isSame(now.to, to)) {
          select({ from: now.from, to });
        }
      },
      onPress: (at, clicks, extend): void => {
        const now = nowRef.current;
        const from = now === null || 'pane' in now ? at : 'all' in now ? START : now.from;

        endWait(false);
        select(extend ? { from, to: at } : pressed(rows() ?? [], at, clicks));
      },
    }),
    [endWait, rows, select],
  );

  const hexPointer = useMemo((): HexPointerModel => {
    const bytesNow = (): null | SelectedBytes => {
      const now = nowRef.current;

      return now !== null && ('all' in now || 'pane' in now) ? now : null;
    };

    return {
      onDrag: (to): void => {
        const now = bytesNow();

        if (now === null || 'all' in now) {
          return;
        }
        const taken = hexTaken(now, to);

        if (!isSameHex(now, taken)) {
          select(taken);
        }
      },
      onPress: (at, clicks, extend): void => {
        endWait(false);
        select(extend ? hexTaken(bytesNow(), at) : hexPressed(at, clicks));
      },
    };
  }, [endWait, select]);
  const shown = kept.of === of ? kept.selection : null;

  return {
    all: shown !== null && 'all' in shown,
    hexPointer,
    hexSelection: shown !== null && ('all' in shown || 'pane' in shown) ? shown : null,
    pointer,
    press,
    selection: shown !== null && 'pane' in shown ? null : shown,
  };
};

/** `rows`, each with what is selected in it. */
export const useSelectedRows = (
  rows: null | readonly Omit<TextRowModel, 'selected'>[],
  selection: null | TextSelection,
): null | readonly TextRowModel[] =>
  useMemo(() => rows?.map((row) => ({ ...row, selected: selectedIn(row, selection) })) ?? null, [rows, selection]);

/** `rows` of bytes, each with what is selected in it. */
export const useSelectedBytes = (
  rows: null | readonly Omit<HexRowModel, 'selected'>[],
  selection: null | SelectedBytes,
): null | readonly HexRowModel[] =>
  useMemo(() => rows?.map((row) => ({ ...row, selected: bytesSelected(row, selection) })) ?? null, [rows, selection]);
