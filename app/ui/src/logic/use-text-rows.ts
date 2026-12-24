import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from 'react';

import type { FindState, TextRow, ViewerView } from '../ipc/bindings.generated';
import type { CoreStore } from '../state/store';
import type { HexRowModel, HexRowsModel, TextMarkModel, TextRowModel } from './models';

import { type AskNumbers, createAskNumbers } from './ask-numbers';
import { drawnHexRow, foundRow, hexWindow } from './hex-window';
import { shownText } from './shown-text';
import { createSlidingText, type SlidingText } from './sliding-text';
import { isHexRows, isTextRows } from './text-body';
import { type CodeOf, useHighlight } from './use-highlight';
import { useRowsKeys } from './use-rows-keys';
import { useCoreStore } from './use-send';
import { useSettingValue } from './use-setting-value';
import { WRAP } from './viewer-command';
import { showRowsOf } from './viewer-step';

type Held = { readonly numbers: AskNumbers; readonly text: SlidingText; readonly viewer: null | number };

const held = (store: CoreStore, viewer: null | number): Held => {
  const numbers = createAskNumbers();

  return { numbers, text: createSlidingText(showRowsOf(store, viewer), undefined, numbers), viewer };
};

type FoundMatch = Extract<FindState, { kind: 'found' }>;

/** The match found in the file, once it is. */
const foundIn = (view: null | ViewerView): FoundMatch | null =>
  view?.find?.state.kind === 'found' ? view.find.state : null;

/** Whether the mark from `from` in the row at `offset` is of the match found, whose end may be in the next row. */
const isCurrent = (found: FoundMatch | null, offset: number, from: number): boolean =>
  found !== null &&
  ((offset === found.offset && from === found.column) ||
    (offset !== found.offset && offset === found.to.offset && from === 0));

/** A row as it is drawn, but for what is selected in it. */
type DrawnRow = Omit<TextRowModel, 'selected'>;

const drawnRow = (row: TextRow, found: FoundMatch | null, codeOf: CodeOf): DrawnRow => {
  const { line, marks, offset, text } = row;

  return {
    // The places are those of the text as the core gave it, and the signs drawn for what hides stay one each.
    code: codeOf(row),
    line,
    marks: marks.map(([from, to]): TextMarkModel => ({
      current: isCurrent(found, offset, from),
      from,
      to,
    })),
    offset,
    text: shownText(text),
  };
};

/** What moves the rows, of a text and of bytes alike. */
type Moves = Pick<HexRowsModel, 'bar' | 'digits' | 'onArea' | 'onDrawn' | 'onResized' | 'onScrolled'>;

/**
 * The rows of the text or of the bytes shown and what moves them, each `null` while it is not shown, where a search in
 * it begins and what readies it for a place gone to. The place in the file is kept while it is the same one, whatever
 * its mode. The keys are taken wherever the focus is in the viewer, but not while it is `paused`.
 */
export const useTextRows = (
  view: null | ViewerView,
  paused: boolean,
): Pick<SlidingText, 'awaitGoTo' | 'beginFind' | 'endWait'> & {
  /** The rows of the text drawn now, as the core gave them. */
  readonly drawnNow: () => null | readonly TextRow[];
  readonly hex: (Moves & { readonly rows: readonly Omit<HexRowModel, 'selected'>[] }) | null;
  /** Those of the requests for a place of the file, for another mode that asks for one. */
  readonly numbers: AskNumbers;
  readonly rows: (Moves & { readonly rows: readonly DrawnRow[] }) | null;
} => {
  const store = useCoreStore();
  const viewer = view?.viewer ?? null;
  const [kept, setKept] = useState(() => held(store, viewer));

  if (kept.viewer !== viewer) {
    setKept(held(store, viewer));
  }
  const { numbers, text } = kept;
  const body = view?.body.kind === 'text' ? view.body : null;
  const bytes = view?.body.kind === 'hex' ? view.body : null;
  const isShown = body !== null || bytes !== null;
  const found = foundIn(view);

  // Before the paint, and before the rows are drawn: those on the screen are measured first.
  useLayoutEffect(() => {
    if (bytes !== null) {
      text.receive(hexWindow(bytes), found === null ? null : { column: 0, offset: foundRow(found) });
    } else if (body === null) {
      text.leave();
    } else {
      text.receive(body, found);
    }
  }, [body, bytes, found, text]);

  // The wrap is a key of the user's too, though the row at the top stays.
  const wraps = useSettingValue(WRAP) !== false;
  const wrappedRef = useRef(wraps);

  useEffect(() => {
    if (wrappedRef.current !== wraps) {
      wrappedRef.current = wraps;
      text.endWait(false);
    }
  }, [text, wraps]);

  const rows = useSyncExternalStore(text.subscribe, text.rows);

  useRowsKeys(rows !== null && isShown && !paused, text.onKey);

  // The rows of the mode before are held until those of the new one were taken: nothing is drawn of them.
  const isText = body !== null;
  const isBytes = bytes !== null;
  const textRows = isText && rows !== null && isTextRows(rows) ? rows : null;
  const codeOf = useHighlight(viewer, body, textRows, text.subscribeRest);
  const drawn = useMemo(() => textRows?.map((row) => drawnRow(row, found, codeOf)) ?? null, [codeOf, found, textRows]);
  const drawnBytes = useMemo(
    () => (isBytes && rows !== null && isHexRows(rows) ? rows.map((row) => drawnHexRow(row, found)) : null),
    [found, isBytes, rows],
  );
  const drawnNow = useCallback((): null | readonly TextRow[] => {
    const now = text.rows();

    return now !== null && isTextRows(now) ? now : null;
  }, [text]);
  const moves = {
    bar: text.bar,
    digits: text.digits(),
    onArea: text.onArea,
    onDrawn: text.onDrawn,
    onResized: text.onResized,
    onScrolled: text.onScrolled,
  };

  return {
    awaitGoTo: text.awaitGoTo,
    beginFind: text.beginFind,
    drawnNow,
    endWait: text.endWait,
    hex: drawnBytes === null ? null : { ...moves, rows: drawnBytes },
    numbers,
    rows: drawn === null ? null : { ...moves, rows: drawn },
  };
};
