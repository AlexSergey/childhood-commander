# 013/03/05 — Highlighting

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, content, engine, app, ui, docs

A source text of at most 2 MB is shown in the colours of its language. The core names the language and gives the text;
the UI parses it in a Web Worker, and the text is plain until that is done. The design:
[`../00-design.md`](../00-design.md), "The UI" (Highlighting), "Dependencies", "The shell and the wire", "Limits";
agent's call 3.

**After this step** a source file has colours, and a 3 MB one is plain and as quick as before.

## Consumes

- 03/01: `Guess`, `TextEncoding`, `rows_from`. 03/02: `TextBody`, `TextRow`, `TextShown`. 03/03 and 03/04:
  `row-text.tsx` with its runs.
- As built: a command's four places (`app/tauri/src/{commands,lib}.rs`, `build.rs`, `capabilities/default.json`) and
  `app/ui/src/ipc/commands.ts`, held together by `app/tauri/tests/config.rs`.

## Files

- `crates/content/src/language.rs` (new), `lib.rs`; `fixtures/viewer/languages.json` (a golden: the names of
  `LANGUAGES`).
- `crates/core/src/viewer/view.rs`; `crates/engine/src/engine.rs`, `viewer.rs`, `viewer/{session,text,reader}.rs`;
  `crates/engine/tests/it/viewer_text.rs`.
- `app/tauri/src/{commands,lib}.rs`, `build.rs`, `capabilities/default.json`, `app/tauri/tests/config.rs` (63 handlers);
  the bindings.
- `app/ui/package.json`, `package-lock.json`: `@codemirror/language` 6.13.1, `@codemirror/language-data` 6.5.2,
  `@lezer/highlight` 1.2.5, exact.
- `app/ui/src/ipc/{commands,index}.ts`;
  `logic/{highlighter,bounded-parse,highlight-worker,highlighting,use-highlight}.ts` (new), `use-text-rows.ts`,
  `sliding-text.ts`, `models.ts`; `vite.config.ts` (`worker.format`); `themes/modern/row-text.tsx`, `code.css` (new),
  `tokens/{primitive,semantic}.css`, `tokens/contrast.test.ts`; `test/played-worker.ts`;
  `e2e/viewer-{text,highlight}.spec.ts`, `e2e/open-source.ts`, `e2e/core-mock.ts`.

## Produces

```rust
// crates/content/src/language.rs
/// The languages known, by the names `@codemirror/language-data` gives them.
pub const LANGUAGES: &[&str];
/// By the whole name (`Dockerfile`), else the extension, else the program of a `#!` line; the case is ignored.
pub fn language_of(name: &str, first_line: &str) -> Option<&'static str>;

// crates/core/src/viewer/view.rs
pub const WHOLE_TEXT: u64 = 2_000_000;
TextBody { …, pub language: Option<String>, pub whole: bool }
TextRow { …, pub start: Option<u32> }       // the UTF-16 units before the row in the whole text; `None` unless `whole`

// crates/engine/src/engine.rs
pub fn viewer_text(&self, viewer: ViewerId) -> Result<String, CommandError>;
// crates/engine/src/viewer/reader.rs
/// The whole file decoded, without its byte order mark, read `INDEX_BLOCK` at a time with the token looked at between two.
/// A file larger than `limit` is `TooLarge` and nothing of it is read. The table and the trees use it too (05).
pub(crate) fn whole_text(bytes: &dyn Bytes, encoding: TextEncoding, limit: u64, cancel: &CancelToken) -> Result<String, NotWhole>;
pub(crate) enum NotWhole { TooLarge, Cancelled, Content(ContentError) }
// app/tauri/src/commands.rs
pub fn read_viewer_text(viewer: ViewerId, …) -> Result<String, Refusal>       // `#[tauri::command(async)]`
```

- **`LANGUAGES`**: C, C++, C#, CMake, CSS, Clojure, Dart, diff, Dockerfile, Elm, Erlang, F#, Fortran, Go, Groovy, HTML,
  Haskell, Java, JavaScript, JSON, JSX, Julia, Kotlin, LESS, LaTeX, Lua, Markdown, Nginx, OCaml, Objective-C, PHP,
  Pascal, Perl, PowerShell, Properties files, ProtoBuf, Python, R, Ruby, Rust, SCSS, SQL, Sass, Scala, Scheme, Shell,
  Swift, TOML, TSX, Tcl, TypeScript, VB.NET, Verilog, VHDL, Vue, WebAssembly, XML, YAML. Plain text and a log have none.
- **`whole`**: the file is at most `WHOLE_TEXT` bytes and is read as text. The worker then reads it once and keeps it
  decoded in the session (`Arc<str>`), by `whole_text`: for a valid text the rows' texts joined with their line ends.
  `start` counts in that same text. **`whole` is sent as true only once the text is kept**, so the UI never asks too
  early. Another encoding or a file read again makes it anew; `Close` drops it.
- **One decoding for both**: `whole_text` decodes the bytes in one go, so a character over a block's border stays whole,
  and `start` is counted row by row; where a wrong byte beside a cut makes the two differ, the row is not the text at
  its `start` and stays plain (below).
- **`viewer_text`** clones what the session keeps, under the lock for the `Arc` alone; it reads no disk. `UnknownViewer`
  for another viewer, or a text not `whole`. Like every viewer text it is never in a log.
- A file of `whole` false has `language` too; the UI then loads nothing.

**UI**

```ts
// logic/highlighter.ts: the only file that imports the three packages; it runs in the worker, `highlight-worker.ts`
export type CodeRequest = { kind: 'text'; language: string; text: string } | { kind: 'rows'; rows: readonly CodeRow[] };
/** The runs of each row asked for, `null` for a row that is not in the text; `null` for a text that has no colours.
 *  The rows past the most runs are not in it. */
export type CodeAnswer = null | readonly (null | readonly CodeRunModel[])[];
// logic/highlighting.ts: the window's side; it imports types alone from the one above
export const createHighlighting = ({ language, read, tell }): { ask: (rows) => void; end: () => void };
```

- `LanguageDescription.matchLanguageName(languages, name)`, its `load()` (one chunk a language), then its parser by
  steps (`parser.startParse`, `parseWithin` of `logic/bounded-parse.ts`). `highlightTree` with `classHighlighter` runs
  over the range of each row asked for, so no list of a whole file's runs is kept.
- **One worker, one text.** `useHighlight(viewer, body, rows, subscribeRest)` asks for the text when `whole` and a
  language are there, and the worker is sent it once. Then the rows drawn are asked for, from the one at the top on; one
  question is on its way at a time, and after it the last window goes. Another viewer, mode, encoding, reading or
  language and the close end the worker, and what comes after is dropped.
- **Limits**: 5 s for an answer, the parse before the first one with it; 20 000 runs an answer, the rows past them left
  out of it and plain. A parser that keeps too much (30 million, counted between two steps) is given up, and a text of
  an older parser (`StreamLanguage`) with a line over 20 000 characters is not parsed: both are plain. No run ends
  inside a character.
- **The colours follow the scroll.** Once it is at rest (`SlidingText.subscribeRest`) and a row in view has no answer,
  the rows are asked for anew from the one really at the top on. The colours told before go, so the bound of the runs is
  that of the window; the same question is not asked twice in a row.
- **Stale colours are never drawn**: a row is coloured only when the text at `start` is the row's own text. When it is
  not (the file was read again meanwhile) the row is plain and the text is asked for again, once.
- A refusal, a worker or a chunk that does not load and a parser that throws leave the text plain; nothing is said.
- `row-text.tsx` cuts a row by the code runs, the marks and the selection together. The classes `tok-…` are coloured in
  `code.css` by tokens: `--code-keyword`, `--code-string`, `--code-number`, `--code-comment`, `--code-name`,
  `--code-type`, `--code-meta`, `--code-invalid`; no style is written by script, as the policy asks.

## Tests

`crates/content/src/language.rs`, negative: `a_text_and_a_log_have_no_language`,
`a_name_that_is_only_an_extension_has_none` (`.rs`), `an_unknown_program_has_none`. Positive: `tells_by_the_whole_name`,
`tells_by_the_extension_in_any_case`, `tells_by_the_first_line` (`#!/usr/bin/env python3`),
`every_answer_is_in_the_list`, `the_list_is_the_golden`.

`crates/engine/tests/it/viewer_text.rs`, negative: `a_text_above_the_limit_is_not_whole_and_not_given`,
`the_text_of_another_viewer_is_refused`, `the_text_is_gone_with_the_close`, `giving_the_text_reads_nothing`. Positive:
`the_rows_are_in_the_text_at_their_start` (each encoding of two bytes, a byte order mark, `\r\n`, an emoji, a cut line),
`another_encoding_gives_another_text`.

UI, negatives first. `highlighter.test.ts`: an unknown name, a broken text parses, a run never parts a character, the
bound of the runs, a line too long for an older parser, a parser given up for each of the two causes; **every name of
`fixtures/viewer/languages.json` is known to `language-data`**; the runs of a row are those of the whole text.
`highlighting.test.ts` over made workers (`test/played-worker.ts`): the time runs out for a text and for rows, a worker
that does not start or fails, nothing after the end, one question at a time. `use-highlight.test.tsx`: above the limit
nothing is asked; a late answer dropped; a row that is not in the text is plain; a refusal is silent; what is asked at
rest, and what is not asked again. `bounded-parse.test.ts` over made parses: the two counts, and a parse of which
nothing is known goes on. `use-text-rows.test.tsx`: `whole` and colours that come move nothing and end no wait; End in a
text of one long line has colours. `contrast.test.ts`: every `--code-…` at 4.5:1 on the rows, on a mark and on the
selection. Playwright: colours come under the app's own policy, a chunk is loaded for one language alone; hard texts and
a dense window leave the window's thread free (`viewer-highlight.spec.ts`); one screenshot.

## Checks

- `cargo nextest run -p commander-content -p commander-core -p commander-engine -p commander-app`; the bindings as in
  03/02
- `npm run test --workspace app/ui`, `npm run build --workspace app/ui` (the size of the first chunk before and after,
  written in this plan's conclusions: it must not hold the parsers),
  `npm run test:e2e --workspace app/ui -- viewer-text`
- `npm run lint`, `npm run knip`, `npm run check:locks`

## Docs

- `docs/dependencies.md`: the three packages with every package they bring, each licence looked at (all must be
  permissive; one that is not stops the step). `docs/architecture/README.md`: who highlights. `docs/testing.md`: the
  golden of names.

## Pre-flight

- `viewer_text` is the one command that gives a file's text whole: 2 MB at most, of the open session alone, from memory.
- The parser runs in a worker, which is ended when its text goes; a late answer is dropped; a row is coloured only when
  the text at its `start` is its own.
- `whole_text` and `NotWhole` are born here; 05 and 06 use them.
- The IPC goes from 62 handlers to 63, in `build.rs`, `lib.rs`, the capability, `COMMANDS` and `tests/config.rs`.
- Colours come from classes alone: nothing writes a style, so the app's policy needs no change.

## Commit

`feat(ui): highlighting of source texts in the viewer`

## Notes from the implementation

- **Only a text of a language is kept.** `whole` is true for one of at most `WHOLE_TEXT` bytes that `language_of`
  names: nobody asks for another, so it costs no read and no memory.
- **The text is read after the first rows are told**, which never wait for it; the same rows are told again with
  `whole` and their `start`, and the text does not move.
- **The core keeps the bytes beside the text**, and a row's start of each 4 KiB, so that the start of any row is counted
  from the one before it, with no lock held and no read of the disk.
- **A row that is not in the text asks for it again once** for each reading: one with a wrong byte beside a cut never
  is, and asks no more.
- **The read of the whole text gives way.** A request that comes ends it between two blocks, and it begins anew once
  that one is answered; the count of the lines, which nobody asked for, does not.
- **Parsed in a worker, not in slices** (fix round 1). A step of a parser cannot be stopped, and each parser has a bad
  input of its own: 4 KB of digits as CMake held the window's thread for 8 s, and limits on lines and blocks left
  ordinary Markdown without colours. In the worker the same text leaves the thread free, and is given up after 5 s.
- **A dense window** (20 000 runs in ten rows of `1,1,1,…`) still took WebKit 3.3 s to draw, for two reasons that are in
  no count of runs. With `overflow-wrap: anywhere` a line is laid out in the square of its elements; `break-word`
  breaks the same rows at the same places, as a line may be narrower than its text (`min-width: 0`), and does not.
  And `dir="auto"` looks for the direction anew at each child that comes into a line, so the runs of a part come in one
  element. After both it is 0.1 s.
- **The memory is bounded by a count** (fix round 2), as neither less time nor less text bounds it: 60 KB of `if(` as C
  took 1.6 GB in 0.4 s. At each error a parser splits its stack and keeps the one before, and it makes one more parser
  for each place in another language, before the first of them runs. So between two steps the length of each new stack
  and 60 is counted, and 600 for each new parser, up to 30 million. Nearly all ordinary files keep less than a third of
  it. Headers full of macros come near it (18 and 27 million seen), and one of 504 KB passes it, with 55 million, and is
  plain. A text given up so takes 0.4 to 0.7 GB in WebKit, the worst one found 1.2 GB. The fields counted are in no
  types: where an update takes them away the parse goes on unbounded, and one test for each cause says so.
- **An ended worker goes on until its regular expression is done** (fix round 2): one line of 400 000 digits as CMake
  kept a processor for 29 s after `terminate()`. So the older parsers, which read a line by such expressions, get no
  line over 20 000 characters: just under 100 000 some of them (Clojure, Verilog, Stylus) went on for 3 to 17 s, and
  at 20 000 for 0.1 s at most. The others have no such limit: a minified file of one line has its colours.
- **A dense window is asked about again at rest** (fix round 2). A minified file is one window, which never slides: only
  its first rows had colours before. A row with more than 20 000 runs by itself is plain and keeps none from the others.

For 09/02's `viewer.md` (a real window): colours come in the built app, whose page and worker are of `tauri://`, on
macOS 13 too if one is at hand; a source text of 2 MB and one of a single long line are scrolled without a stall; the
viewer is closed at once while a text made to be hard (4 000 digits in `CMakeLists.txt`) is parsed.
