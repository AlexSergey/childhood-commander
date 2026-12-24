import type { Page } from '@playwright/test';

import type { EntryView, Event, PanelId, PanelView, Refusal, ViewerView } from '../src/ipc/bindings.generated';
import type { TreeNode } from './fixtures/trees';

import { type CommandKey, COMMANDS } from '../src/ipc';
import { guardClipboard } from './clipboard-guard';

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

type Viewing = { readonly shown: ViewerView; readonly viewing: true };

/**
 * The `viewer` command over the file `shown`: `open` pushes it in `viewer-changed`, `set-mode` pushes it in the mode asked
 * (the info with its body),
 * `close` pushes no viewer.
 */
export const viewing = (shown: ViewerView): Viewing => ({ shown, viewing: true });

/** A picture of a folder, and the panel once the cursor is on its row. */
export type FolderPicture = { readonly panel: PanelView; readonly view: ViewerView };

type Reading = {
  /** The language of the text, whose whole text is then kept: each row says where in it it is. */
  readonly language: null | string;
  /** After how many milliseconds an answer comes. */
  readonly late: number;
  readonly reading: true;
  readonly shown: ViewerView;
  readonly texts: readonly string[];
};

/**
 * The `viewer` command over the text `shown`, whose lines are `texts`, each ended by a line feed: `open` pushes the
 * rows from the start, `show` those about the place asked, at most 256 of them, by the core's rules, `set-encoding` the
 * same under the name of the encoding, whose guess is UTF-8, `find` the rows about the next place of the query with all
 * its marks, from the place shown or found on and around the end; `copy` says that it was copied until the next
 * request; the rest as `viewing`. In the mode `hex` the same requests are answered with rows of the bytes of the lines,
 * a number alone goes to an offset and the bytes of a query are found. Every line has its number. Each push comes
 * `late` milliseconds after its request. With a `language` the rows say their places in the whole text, which
 * `readViewerText` is scripted to give.
 */
export const reading = (
  shown: ViewerView,
  texts: readonly string[],
  late = 0,
  language: null | string = null,
): Reading => ({
  language,
  late,
  reading: true,
  shown,
  texts,
});

type Tabling = { readonly rows: readonly (readonly string[])[]; readonly shown: ViewerView; readonly tabling: true };

/**
 * The `viewer` command over the table `shown`, whose cells are `rows` in the order of the file: `show` pushes the rows
 * about the row asked, at most 256 of them, `sort-table` the first ones by that column, one way, then the other, then
 * as the file has them, `find` those about the next row with the text, all with it marked; `copy` says that it was
 * copied until the next request; the rest as `viewing`.
 */
export const tabling = (shown: ViewerView, rows: Tabling['rows']): Tabling => ({ rows, shown, tabling: true });

type Treeing = { readonly nodes: number | readonly TreeNode[]; readonly shown: ViewerView; readonly treeing: true };

/**
 * The `viewer` command over the tree `shown`, whose nodes are `nodes` in the order of the file, at first the root alone
 * open: `show` pushes the rows about the row asked, at most 256 of them, `fold` the same window folded otherwise, `find`
 * those about the next node with the text, every branch above it open; `copy` and the rest as `tabling`. A number stands
 * for a list of so many numbers.
 */
export const treeing = (shown: ViewerView, nodes: Treeing['nodes']): Treeing => ({ nodes, shown, treeing: true });

type Browsing = { readonly browsing: true; readonly pictures: readonly FolderPicture[] };

/**
 * The `viewer` command over the pictures of the left panel's folder: `open` shows the first one, `browse` the one beside
 * the one shown under a new number, said to be opening first, and puts the panel's cursor on it; at an end it answers
 * and pushes nothing. `mark` turns the mark of the one shown, `close` pushes no viewer.
 */
export const browsing = (pictures: readonly FolderPicture[]): Browsing => ({ browsing: true, pictures });

const SUBSCRIBE = COMMANDS.subscribe;

// The Rust core replaced in the browser, by the command keys of src/ipc/index.ts, injected before the page loads.
// `@tauri-apps/api` calls `window.__TAURI_INTERNALS__.invoke`, so that is all the page needs. `subscribe` is always
// answered and its channel kept, so `pushEvent` can deliver the core's events to it; a scripted answer pushes its events
// after it, and every command is recorded in `window.__coreCalls`. No page opened so reaches the Mac's clipboard.
export const mockCore = async (page: Page, answers: Answers): Promise<void> => {
  // `show_rows`, the two ways up, the native bar, its popups and the viewer are answered unless a spec gives its own answer: a kit
  // never meets an unanswered command.
  const answered: Answers = {
    completeFolder: null,
    findCommands: [],
    openAncestor: null,
    openParent: null,
    popupMenu: null,
    setMenu: null,
    showRows: null,
    viewer: null,
    ...answers,
  };
  const table = Object.fromEntries(
    (Object.keys(answered) as (keyof Answers)[]).map((key) => [COMMANDS[key], answered[key]]),
  );

  await guardClipboard(page.context());
  await page.addInitScript(
    ({ byCommand, subscribe }: { byCommand: Readonly<Record<string, unknown>>; subscribe: string }) => {
      const callbacks = new Map<number, (message: unknown) => void>();
      let nextCallback = 1;
      let channelId: number | undefined;
      let index = 0;
      const turns = new Map<string, number>();
      const recorded: { args: unknown; command: string }[] = [];
      const unanswered: string[] = [];

      // The picture shown of a folder's, its number and which of them are marked.
      const folder = { at: 0, marked: new Set<number>(), viewer: 0 };

      type Place = {
        at?: { kind: string; line?: number; of?: number; offset?: number; row?: number };
        before?: number;
      };

      // The place of the text shown.
      let place: Place = {};
      let encoding = 'UTF-8';
      // The mode asked for last; that of the view until one is.
      let modeAsked: null | string = null;
      // The number of the last request the rows answer, and of the last one that moved the text.
      let [lastAsked, gone] = [0, 0];

      /** The place a text typed names, as the core reads it, for the few forms the specs type; `null` for none. */
      const placeTyped = (typed: string, isHex: boolean): null | Place['at'] => {
        if (/^\d+%$/u.test(typed)) {
          return { kind: 'fraction', of: Number(typed.slice(0, -1)) * 100 };
        }
        if (/^0x[\da-f]+$/iu.test(typed) || (isHex && /^\d+$/u.test(typed))) {
          return { kind: 'offset', offset: Number(typed) };
        }

        return /^[1-9]\d*$/u.test(typed) ? { kind: 'line', line: Number(typed) } : null;
      };

      type Query = { how: string; matchCase: boolean; text: string; wholeWords: boolean };
      type Found = { column: number; end: number; line: number };

      let search: null | { found: Found | null; pattern: null | RegExp; query: Query } = null;

      const patternOf = ({ how, matchCase, text, wholeWords }: Query): null | RegExp => {
        const source = how === 'regex' ? text : text.replaceAll(/[$()*+.?[\\\]^{|}]/gu, String.raw`\$&`);

        try {
          return new RegExp(wholeWords ? String.raw`\b(?:${source})\b` : source, matchCase ? 'gu' : 'giu');
        } catch {
          return null;
        }
      };

      const marksOf = (text: string): [number, number][] =>
        search?.pattern == null
          ? []
          : [...text.matchAll(search.pattern)].map((match) => [match.index, match.index + match[0].length]);

      const searchFor = (texts: readonly string[], query: Query, back: boolean): void => {
        const isSame = JSON.stringify(search?.query) === JSON.stringify(query);
        const from = isSame ? (search?.found ?? null) : null;
        const { anchor, rows } = rowsAbout(texts, place) as {
          anchor: number;
          rows: { line: number; offset: number }[];
        };
        const first = from ?? {
          column: 0,
          end: 0,
          line: (rows.find(({ offset }) => offset === anchor)?.line ?? 1) - 1,
        };

        search = { found: null, pattern: patternOf(query), query };
        const all = texts.flatMap((text, line) => marksOf(text).map(([column, end]) => ({ column, end, line })));
        const order = ({ column, line }: Found): number => line * 1_000_000 + column;
        const at = order(first);

        search.found =
          (back
            ? (all.findLast((each) => order(each) < at) ?? all.at(-1))
            : (all.find((each) => (from === null ? order(each) >= at : order(each) > at)) ?? all[0])) ?? null;
      };

      const findView = (texts: readonly string[]): null | object => {
        if (search === null) {
          return null;
        }
        const { found, pattern, query } = search;
        const offset = texts
          .slice(0, found?.line ?? 0)
          .reduce((sum, text) => sum + new TextEncoder().encode(text).length + 1, 0);

        return {
          query,
          state:
            pattern === null
              ? { kind: 'invalid', reason: { args: {}, key: 'core.viewer.find.bad-pattern' } }
              : found === null
                ? { kind: 'not-found' }
                : { column: found.column, kind: 'found', offset, to: { column: found.end, offset } },
        };
      };

      const rowsAbout = (
        texts: readonly string[],
        { at, before = 0 }: Place,
        language: null | string = null,
      ): object => {
        let end = 0;
        let units = 0;
        const all = texts.map((text, number) => {
          const offset = end;
          const start = language === null ? null : units;

          end += new TextEncoder().encode(text).length + 1;
          units += text.length + 1;

          return { end, line: number + 1, marks: marksOf(text), offset, start, text };
        });
        const size = end;
        const wished =
          at?.kind === 'end'
            ? size
            : at?.kind === 'fraction'
              ? (size * (at.of ?? 0)) / 10_000
              : at?.kind === 'line'
                ? (all[(at.line ?? 1) - 1]?.offset ?? size)
                : (at?.offset ?? 0);
        const anchor = Math.max(
          all.findLastIndex((row) => row.offset <= wished),
          0,
        );
        const first = Math.max(0, Math.min(anchor - before, all.length - 256));

        return {
          anchor: all[anchor]?.offset ?? 0,
          answers: lastAsked,
          encoding,
          encodings: ['UTF-8', 'windows-1251', 'KOI8-R'],
          endings: 'lf',
          gone,
          guessed: false,
          kind: 'text',
          language,
          read: 1,
          rows: all.slice(first, first + 256),
          size,
          whole: language !== null,
        };
      };

      const bytesOf = (texts: readonly string[]): Uint8Array =>
        new TextEncoder().encode(texts.map((text) => `${text}\n`).join(''));

      // The bytes that a query asks for, small letters for either case; `null` for what is no bytes.
      const wantedBytes = ({ how, text }: Query): null | readonly number[] => {
        if (how !== 'bytes') {
          return [...new TextEncoder().encode(text.toLowerCase())];
        }
        const digits = text.replaceAll(' ', '');

        return /^(?:[\da-f]{2})+$/iu.test(digits)
          ? Array.from({ length: digits.length / 2 }, (_, pair) =>
              Number.parseInt(digits.slice(pair * 2, pair * 2 + 2), 16),
            )
          : null;
      };

      type BytesFound = { at: null | number; isBad: boolean; length: number; query: Query };

      let bytesFound: BytesFound | null = null;

      const matchesIn = (bytes: Uint8Array, query: Query): readonly number[] => {
        const wanted = wantedBytes(query) ?? [];
        const small = (byte = -1): number => (query.how !== 'bytes' && byte > 64 && byte < 91 ? byte + 32 : byte);

        return wanted.length === 0
          ? []
          : Array.from(bytes.keys()).filter((at) => wanted.every((byte, after) => byte === small(bytes[at + after])));
      };

      const searchBytes = (bytes: Uint8Array, query: Query, back: boolean): void => {
        const isSame = JSON.stringify(bytesFound?.query) === JSON.stringify(query);
        const from = isSame ? (bytesFound?.at ?? null) : null;
        const start = from ?? (place.at?.offset ?? 0) - (back ? 0 : 1);
        const all = matchesIn(bytes, query);
        const next = back ? (all.findLast((at) => at < start) ?? all.at(-1)) : (all.find((at) => at > start) ?? all[0]);

        bytesFound = {
          at: next ?? null,
          isBad: wantedBytes(query) === null,
          length: wantedBytes(query)?.length ?? 0,
          query,
        };
      };

      const bytesFindView = (): null | object => {
        if (bytesFound === null) {
          return null;
        }
        const { at, isBad, length, query } = bytesFound;

        return {
          query,
          state: isBad
            ? { kind: 'invalid', reason: { args: {}, key: 'core.viewer.find.bad-bytes' } }
            : at === null
              ? { kind: 'not-found' }
              : { column: 0, kind: 'found', offset: at, to: { column: 0, offset: at + length } },
        };
      };

      const bytesAbout = (bytes: Uint8Array, { at, before = 0 }: Place): object => {
        const size = bytes.length;
        const count = Math.ceil(size / 16);
        const wished =
          at?.kind === 'end' ? size - 1 : at?.kind === 'fraction' ? (size * (at.of ?? 0)) / 10_000 : (at?.offset ?? 0);
        const anchor = Math.max(0, Math.min(Math.floor(wished / 16), count - 1));
        const first = Math.max(0, Math.min(anchor - before, count - 256));
        const matches = bytesFound === null ? [] : matchesIn(bytes, bytesFound.query);
        const length = bytesFound?.length ?? 0;

        return {
          anchor: anchor * 16,
          answers: lastAsked,
          gone,
          kind: 'hex',
          read: 1,
          rows: Array.from({ length: Math.min(256, count - first) }, (_, number) => {
            const offset = (first + number) * 16;
            const row = [...bytes.slice(offset, offset + 16)];

            return {
              bytes: row,
              marks: matches
                .filter((match) => match < offset + row.length && match + length > offset)
                .map((match) => [Math.max(0, match - offset), Math.min(row.length, match + length - offset)]),
              offset,
              text: row.map((byte) => (byte > 31 && byte < 127 ? String.fromCodePoint(byte) : '.')).join(''),
            };
          }),
          size,
        };
      };

      // What a request does to the bytes shown, and they after it.
      const hexAfter = (texts: readonly string[], request: Request): object => {
        const bytes = bytesOf(texts);

        if (request.kind === 'find' && request.query !== undefined) {
          searchBytes(bytes, request.query, request.back === true);
          if (bytesFound?.at != null) {
            place = { at: { kind: 'offset', offset: bytesFound.at }, before: 96 };
            gone = lastAsked;
          }
        }

        return { body: bytesAbout(bytes, place), find: bytesFindView(), mode: 'hex' };
      };

      type Request = Place & {
        asked?: number;
        back?: boolean;
        column?: number;
        encoding?: null | string;
        kind: string;
        mode?: string;
        node?: number;
        open?: boolean;
        query?: Query;
        text?: string;
      };

      const INFO = { kind: 'info', preview: null, quickLook: true };

      /** The core's refusal of what was typed to go to in a text, `null` for anything else. */
      const isBytes = (answer: unknown): boolean =>
        (modeAsked ?? (answer as { shown?: { mode: string } }).shown?.mode) === 'hex';

      // Whatever a spec gives the full viewer, the quick view answers nothing: a spec pushes its events.
      const answerTo = (command: string, args: unknown): unknown => {
        const request = (args as undefined | { request?: Request })?.request;

        return command === 'viewer' && request?.kind === 'toggle-quick-view' ? null : byCommand[command];
      };

      const refusedPlace = (answer: unknown, args: unknown): null | object => {
        const request = (args as undefined | { request?: Request })?.request;
        const isText = typeof answer === 'object' && answer !== null && 'reading' in answer;

        if (!isText || request?.kind !== 'go-to' || placeTyped(request.text ?? '', isBytes(answer)) !== null) {
          return null;
        }
        const key = isBytes(answer) ? 'core.viewer.go-to.refused-bytes' : 'core.viewer.go-to.refused';

        return { code: 'go-to-refused', fields: [], text: { args: {}, key } };
      };

      // What is shown after a request to a viewer of one file; `undefined` for another answer.
      const viewerAfter = (answer: unknown, args: unknown): null | object | undefined => {
        if (typeof answer !== 'object' || answer === null || !('viewing' in answer || 'reading' in answer)) {
          return undefined;
        }
        const { language, shown, texts } = answer as unknown as {
          language?: null | string;
          shown: object;
          texts?: readonly string[];
        };
        const { request } = args as { request: Request };

        if (request.kind === 'close') {
          return null;
        }
        lastAsked = Math.max(lastAsked, request.asked ?? 0);
        if (request.kind === 'show') {
          place = request;
        }
        if (request.kind === 'open') {
          modeAsked = null;
        }
        if (request.mode !== undefined && request.mode !== modeAsked) {
          // The search ends with the mode.
          modeAsked = request.mode;
          search = null;
          bytesFound = null;
        }
        const modeNow = modeAsked ?? (shown as { mode: string }).mode;
        const gonePlace = request.kind === 'go-to' ? placeTyped(request.text ?? '', modeNow === 'hex') : null;

        if (gonePlace != null) {
          place = { at: gonePlace, before: 96 };
          gone = lastAsked;
        }
        if (request.kind === 'end-find') {
          search = null;
          bytesFound = null;
        }
        if (request.kind === 'find' && request.query !== undefined && texts !== undefined && modeNow !== 'hex') {
          searchFor(texts, request.query, request.back === true);
          if (search?.found != null) {
            const { offset } = (findView(texts) as { state: { offset: number } }).state;

            place = { at: { kind: 'offset', offset }, before: 96 };
            gone = lastAsked;
          }
        }
        if (request.kind === 'set-encoding') {
          encoding = request.encoding ?? 'UTF-8';
        }
        const mode = modeAsked === null ? {} : { mode: modeAsked };

        // The info has a body of its own.
        if (modeAsked === 'info') {
          return { ...shown, ...mode, body: INFO };
        }

        // What came of a copy is said until the next request.
        const said = request.kind === 'copy' ? { args: {}, key: 'core.viewer.copied' } : null;

        if (texts !== undefined && modeNow === 'hex') {
          return { ...shown, ...hexAfter(texts, request), said };
        }

        return texts === undefined
          ? { ...shown, ...mode }
          : { ...shown, ...mode, body: rowsAbout(texts, place, language), find: findView(texts), said };
      };

      type Columns = readonly { numeric: boolean }[];
      type Tabled = { rows: readonly (readonly string[])[]; shown: { body: { columns: Columns }; mode: string } };

      let sort: null | { column: number; descending: boolean } = null;
      let tableFind: null | { found: null | number; query: Query } = null;

      /** What is shown after a request to a viewer of a table; `undefined` for another answer. */
      const tableAfter = (answer: unknown, args: unknown): null | object | undefined => {
        if (typeof answer !== 'object' || answer === null || !('tabling' in answer)) {
          return undefined;
        }
        const { rows, shown } = answer as unknown as Tabled;
        const { request } = args as { request: Request };

        if (request.kind === 'close') {
          return null;
        }
        lastAsked = Math.max(lastAsked, request.asked ?? 0);
        modeAsked = request.kind === 'open' ? null : (request.mode ?? modeAsked);
        if (request.kind === 'show') {
          place = request;
        }
        if (request.kind === 'sort-table') {
          const column = request.column ?? 0;

          sort =
            sort?.column !== column
              ? { column, descending: false }
              : sort.descending
                ? null
                : { column, descending: true };
          place = {};
          tableFind = null;
          gone = lastAsked;
        }
        const numbered = rows.map((cells, row) => ({ cells, row }));

        if (sort !== null) {
          const { column, descending } = sort;
          const isNumeric = shown.body.columns[column]?.numeric === true;

          numbered.sort(({ cells: one }, { cells: other }) => {
            const [first = '', second = ''] = [one[column], other[column]];
            const order = isNumeric ? Number(first) - Number(second) : first.localeCompare(second);

            return descending ? -order : order;
          });
        }
        const holds = ({ cells }: { cells: readonly string[] }): boolean =>
          tableFind !== null && cells.some((cell) => cell.includes(tableFind?.query.text ?? ''));

        if (request.kind === 'find' && request.query !== undefined) {
          const from = tableFind?.found ?? (place.at?.row ?? 0) - 1;

          tableFind = { found: null, query: request.query };
          const next = numbered.findIndex((row, at) => at > from && holds(row));

          tableFind.found = next < 0 ? numbered.findIndex(holds) : next;
          place = { at: { kind: 'row', row: tableFind.found }, before: 96 };
          gone = lastAsked;
        }
        if (request.kind === 'end-find') {
          tableFind = null;
        }
        if (modeAsked === 'info') {
          return { ...shown, body: INFO, mode: 'info' };
        }
        const total = rows.length;
        const first = Math.max(Math.min((place.at?.row ?? 0) - (place.before ?? 0), total - 256), 0);
        const at = { column: 0, offset: tableFind?.found ?? 0 };
        const body = {
          ...shown.body,
          answers: lastAsked,
          first,
          gone,
          rows: numbered.slice(first, first + 256).map((row) => ({ ...row, marked: holds(row) })),
          sort,
          total,
        };

        return {
          ...shown,
          body,
          find: tableFind === null ? null : { query: tableFind.query, state: { ...at, kind: 'found', to: at } },
          said: request.kind === 'copy' ? { args: {}, key: 'core.viewer.copied' } : null,
        };
      };

      type Nodes = readonly {
        children: number;
        name: null | string;
        node: number;
        value: string;
        within: null | number;
      }[];

      const openNodes = new Set([0]);
      let folds = 0;
      let treeFind: null | { found: number; query: Query } = null;

      let list: Nodes = [];

      /** The nodes of a list of `count` numbers, made once: too many to be sent to the page. */
      const listOf = (count: number): Nodes => {
        if (list.length === 0) {
          const each = { children: 0, depth: 1, kind: 'number', of: count };

          list = [
            { at: 1, children: count, depth: 0, kind: 'array', name: null, node: 0, of: 1, value: '', within: null },
            ...Array.from({ length: count }, (_, nth) => ({
              ...each,
              at: nth + 1,
              name: String(nth),
              node: nth + 1,
              value: String(nth),
              within: 0,
            })),
          ] as Nodes;
        }

        return list;
      };

      /** What is shown after a request to a viewer of a tree; `undefined` for another answer. */
      const treeAfter = (answer: unknown, args: unknown): null | object | undefined => {
        if (typeof answer !== 'object' || answer === null || !('treeing' in answer)) {
          return undefined;
        }
        const { nodes: given, shown } = answer as unknown as { nodes: Nodes | number; shown: { body: object } };
        const nodes = typeof given === 'number' ? listOf(given) : given;
        const { request } = args as { request: Request };

        if (request.kind === 'close') {
          return null;
        }
        lastAsked = Math.max(lastAsked, request.asked ?? 0);
        modeAsked = request.kind === 'open' ? null : (request.mode ?? modeAsked);
        if (request.kind === 'show') {
          place = request;
        }
        if (request.kind === 'fold' && request.node !== undefined) {
          folds += 1;
          if (request.open === true) {
            openNodes.add(request.node);
          } else {
            openNodes.delete(request.node);
          }
        }
        const seen = (): Nodes => {
          const places = new Set<null | number>([null]);

          return nodes.filter(({ node, within }) => {
            const isSeen = places.has(within);

            if (isSeen && openNodes.has(node)) {
              places.add(node);
            }

            return isSeen;
          });
        };
        const holds = ({ name, value }: Nodes[number]): boolean =>
          treeFind !== null && [name ?? '', value].some((each) => each.includes(treeFind?.query.text ?? ''));

        if (request.kind === 'find' && request.query !== undefined) {
          const from = treeFind?.found ?? (seen()[place.at?.row ?? 0]?.node ?? 0) - 1;

          treeFind = { found: from, query: request.query };
          treeFind.found = (nodes.find((each) => each.node > from && holds(each)) ?? nodes.find(holds))?.node ?? 0;
          for (
            let above = nodes[treeFind.found]?.within ?? null;
            above !== null;
            above = nodes[above]?.within ?? null
          ) {
            openNodes.add(above);
          }
          folds += 1;
          place = { at: { kind: 'row', row: seen().findIndex(({ node }) => node === treeFind?.found) }, before: 96 };
          gone = lastAsked;
        }
        if (request.kind === 'end-find') {
          treeFind = null;
        }
        if (modeAsked === 'info') {
          return { ...shown, body: INFO, mode: 'info' };
        }
        const now = seen();
        const placeOf = (node: null | number): null | number =>
          node === null ? null : now.findIndex((each) => each.node === node);
        const total = now.length;
        const first = Math.max(Math.min((place.at?.row ?? 0) - (place.before ?? 0), total - 256), 0);
        const at = { column: 0, offset: placeOf(treeFind?.found ?? 0) };
        const rows = now.slice(first, first + 256).map(({ within, ...each }) => ({
          ...each,
          marked: holds({ ...each, within }),
          open: each.children > 0 && openNodes.has(each.node),
          parent: placeOf(within),
        }));

        return {
          ...shown,
          body: { ...shown.body, answers: lastAsked, first, folds, gone, rows, total },
          find: treeFind === null ? null : { query: treeFind.query, state: { ...at, kind: 'found', to: at } },
          said: request.kind === 'copy' ? { args: {}, key: 'core.viewer.copied' } : null,
        };
      };

      type Pictures = readonly { panel: object; view: object }[];
      type Browse = { kind: string; step?: string; viewer?: number };

      const picturesOf = (answer: unknown): null | Pictures =>
        typeof answer === 'object' && answer !== null && 'browsing' in answer
          ? (answer as unknown as { pictures: Pictures }).pictures
          : null;

      // What the core says after a request about the pictures of a folder.
      const browsed = (pictures: Pictures, request: Browse): readonly unknown[] => {
        const shown = (over: object = {}): unknown => {
          const { at, marked, viewer } = folder;
          const browse = { at: at + 1, marked: marked.has(at), of: pictures.length };

          return { type: 'viewer-changed', viewer: { ...pictures[at]?.view, browse, viewer, ...over } };
        };

        if (request.kind === 'close') {
          return [{ type: 'viewer-changed', viewer: null }];
        }
        if (request.kind === 'open') {
          folder.viewer += 1;

          return [shown()];
        }
        if (request.viewer !== folder.viewer) {
          return [];
        }
        if (request.kind === 'mark') {
          if (!folder.marked.delete(folder.at)) {
            folder.marked.add(folder.at);
          }

          return [shown()];
        }
        const to = folder.at + (request.step === 'previous' ? -1 : 1);
        const next = pictures[to];

        if (request.kind !== 'browse' || next === undefined) {
          return [];
        }
        folder.at = to;
        folder.viewer += 1;

        return [
          shown({ body: { kind: 'opening' }, facts: [] }),
          { panel: 'left', type: 'panel-changed', view: next.panel },
          shown(),
        ];
      };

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

            const given = answerTo(command, args) as
              | null
              | Script
              | undefined
              | { browsing: true; pictures: Pictures }
              | { holding: true }
              | { late: number; reading: true; shown: object; texts: string[] }
              | { nodes: Nodes; shown: object; treeing: true }
              | { panel: string; view: { total: number }; windowed: true }
              | { rows: string[][]; shown: object; tabling: true }
              | { sequence: Script[]; sequenced: true }
              | { shown: object; viewing: true };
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

            const refusal = refusedPlace(answer, args);

            if (refusal !== null) {
              // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors -- the core's refusal
              return Promise.reject(refusal);
            }

            const tabled = tableAfter(answer, args);
            const told = tabled === undefined ? treeAfter(answer, args) : tabled;
            const viewer = told === undefined ? viewerAfter(answer, args) : told;

            if (viewer !== undefined) {
              const late = typeof answer === 'object' && answer !== null && 'late' in answer ? answer.late : 0;

              setTimeout(() => {
                deliver({ type: 'viewer-changed', viewer });
              }, late);

              return Promise.resolve(null);
            }

            const pictures = picturesOf(answer);

            if (pictures !== null) {
              const pushes = browsed(pictures, (args as unknown as { request: Browse }).request);

              setTimeout(() => {
                pushes.forEach(deliver);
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
