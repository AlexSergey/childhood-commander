# 013/06/02 — The document on screen

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, modules, control, app,
ui, docs

A Markdown file opens as a document in the theme's look, with an outline and the pictures of its folder. The design:
[`../00-design.md`](../00-design.md), "The view" (`Markdown`), "The view channel", "The UI", "The keys" (`outline`).

**After this step** F3 on `readme.md` shows the finished document; `o` shows its headings, a click on one goes there; a
picture on the web is counted and not loaded. A link is drawn as text until 06/03: nothing that looks alive does
nothing.

## Consumes

- 06/01: `read_markdown`, `Read`, `Document`, `read_address`, `Address`, `MARKDOWN_LIMIT` and the other limits.
- 02/01: `Engine::serve`, `Channel { token, root, shown }`, `Session.channel`, `Token`, `PICTURE_LIMIT`, the token made
  anew by `Reload`; 02/02: `address_of`, `picture_size`, `PICTURE_PIXELS`; 02/03: the notes of the body, which go with
  their mode. 01/02: `FileKind::Markdown`. 01/03: `ViewerMode::Markdown`, `core.viewer.mode.markdown`, `Session`,
  `Session.work`. 01/04: `KeyCommand::Viewer`, `ViewerAct`, the presets' table, `NOT_EXPOSED`.
- 03/02: `SetEncoding`. 03/03: `viewer-find`, the find bar. 03/04: `viewer-copy`, `viewer-select-all`. 03/05: `parse` of
  `logic/highlighting.ts`, `WHOLE_TEXT`, `whole_text`. 05/01: `fall_back`,
  `core.viewer.note.too-large`.
- As built: `TextArg::Count` with plural forms, `openBrowse` and `core-mock.ts`.

## Files

- `crates/engine/Cargo.toml` (`commander-markdown`), `Cargo.lock`; `crates/engine/src/viewer/pages.rs`, `pages/tests.rs`
  (new), `viewer/{session,worker,channel}.rs`; `crates/engine/tests/it/viewer_markdown.rs` (new), `main.rs`.
- `crates/core/src/{texts,commands,keymap}.rs`, `viewer/view.rs`, `crates/core/locales/en.json`;
  `modules/hotkeys/src/presets.rs`; `crates/control/src/tools.rs` with its tests,
  `crates/e2e/tests/it/agent/reads.rs` (its list); `scripts/check-crate-deps.ts` with its
  test.
- `app/tauri/tests/bindings.rs`, `app/ui/src/ipc/bindings.generated.ts`; the goldens that hold the keymap
  (`fixtures/sandboxes/golden/`).
- `app/ui/src/logic/{use-viewer.ts,use-viewer-keys.ts,use-document.ts (new),models.ts,index.ts}`,
  `kit/{contract,index}.ts`, `themes/modern/{markdown-page.tsx,markdown-blocks.tsx,markdown.css}` (new),
  `themes/modern/{viewer.tsx,index.ts}`, `test/plain-kit/index.tsx`, `test/fixtures.ts`, `locales/en.json`, their tests;
  `app/ui/e2e/{viewer-markdown.spec.ts,fixtures/documents.ts}` (new).
- Docs, below.

## Produces

### The wire

```rust
// view.rs, ViewerBody
    Markdown { document: Document },
```

On the wire `{"kind":"markdown","document":{…}}`. The types of `document.rs` join `listed_types()` of
`app/tauri/tests/bindings.rs`. `ViewerAct` gains `Outline`: `viewer-outline`, "Outline", "Shows the headings of the
document, to go to one of them.", `o` in both presets, the UI's own, in `NOT_EXPOSED` (now 31).

### The engine (`viewer/pages.rs`)

```rust
/// The document of `text`, its images and its links into itself read; `page` relative to the root of the session.
pub(crate) fn document(text: &str, page: &Path, token: &Token) -> DocumentRead;
pub(crate) struct DocumentRead { pub document: Document, pub links: Vec<String>, pub remote_images: u32 }
```

A Markdown session gets a `Channel` of its own. `serve` knows from now on what a channel may give, beside the shown file
of a picture: **for a Markdown session any file below the root whose bytes are a picture the web view draws**, read by
`read_below`, and nothing else; the refusals of 02/01 numbered 19 and 20 hold for a picture's session alone, all others
for both. A picture of `PictureKind::System` is 404. A picture above `PICTURE_PIXELS` is 404 as well, by 02/02's second
look. Addresses are written by `address_of` alone.

- A Markdown file has the modes `[Markdown, Text, Hex, Info]` and opens on `Markdown`. The text is read by `whole_text`
  with `MARKDOWN_LIMIT`; above it `fall_back` with `note.too-large`. Reading, parsing and this function run on the
  session's worker, the parsing outside `readers` and off the lock. The parser cannot be stopped: what it gives after
  its `Session.work` was cancelled is dropped.
- **The root of a session** is the folder of the file that was opened, resolved; `page` is the file's name, and after a
  followed link its path below the root (06/03).
- **Each image** by `read_address`: `Inside` is an address of the channel; `Web` is `None` and is counted once for each
  place it stands in; `Refused` and `Here` are `None`, not counted. Nothing is read for it now: the channel answers when
  the web view asks, and answers 404 for what is no picture.
- **Each link** whose address is `Here` gets `here`. Of any other link the UI learns only the number.
- The links stay in the session, never in the view.

| Note                                                                                                                                 | When                    |
| ------------------------------------------------------------------------------------------------------------------------------------ | ----------------------- |
| `core.viewer.note.cut`: Only the beginning is shown rendered.                                                                        | `document.cut`          |
| `core.viewer.note.remote-images.one` / `.other`: {count} image on the web is not loaded. · {count} images on the web are not loaded. | `remote_images` above 0 |

Both are notes of the body: they leave with the mode and come back with it.

`Copy { All }` gives the text of the file, as in the text mode. `Find` goes to a mode that has rows: see the UI.

### The UI

```ts
// logic/models.ts
export type DocumentModel = {
  readonly document: Document;
  readonly name: string;
  /** The headings, while the outline is shown; `null`: hidden. */
  readonly outline: null | readonly { readonly go: () => void; readonly level: number; readonly text: string }[];
  /** The block to bring into view, and a number that changes with each ask. */
  readonly target: null | { readonly ask: number; readonly block: number };
};
// kit/contract.ts
export type MarkdownPageProps = { readonly model: DocumentModel }; // ThemeKit.MarkdownPage
```

- `kit.MarkdownPage` is a `role="document"` named by the file. A switch over `Block` and one over `Inline` with no
  default make the elements; `react`'s way to set markup is never used, which a test holds over the sources of both
  kits.
- Headings are drawn one level lower than written (`h1` is the window's), at most `h6`. Front matter is a small table
  above the document. A task is a disabled check box with its text; `Details` a `<details>`; a footnote's mark and its
  text go to each other by a press, never by an `href`: the lint rules of 02/01 refuse one.
- **Drawn as they come into view**: the first 60 top blocks, then 60 more each time an `IntersectionObserver` sees the
  end of those drawn. A `target` further down draws up to it first. What was drawn stays.
- A code block is coloured by 03/05's worker (`logic/highlighting.ts`), given the word after the fence as the language,
  when its text is below `WHOLE_TEXT`, and only once it is in view; an unknown word leaves it plain.
- A picture is `<img alt loading="lazy">` at most as wide as the page; one without an address, or that fails, shows its
  `alt` in a frame with the word `ui.viewer.picture-not-shown`.
- The text is selected by the web view itself, and `⌘C` with such a selection is left to it; without one `viewer-copy`
  sends `All`. `viewer-find` first sends `SetMode { mode: Text }`, then opens the find bar: the matches are places in
  the text.
- Words: `ui.viewer.outline` "Outline", `ui.viewer.picture-not-shown` "Picture not shown", `ui.viewer.done` "Done",
  `ui.viewer.not-done` "Not done".

## Tests

`crates/engine/src/viewer/pages/tests.rs`, negative: `an_image_on_the_web_is_counted_and_has_no_address`,
`an_image_outside_the_folder_has_no_address_and_is_not_counted` (`../x.png`, `/x.png`, `file:`, `data:`, `javascript:`),
`the_view_holds_no_address_of_a_link` (the serialized view does not contain it). Positive:
`an_image_of_the_folder_is_an_address_of_the_channel` (a name with a space, `#`, `?`, `%` and an accent),
`a_link_into_the_document_has_its_anchor`.

`crates/engine/tests/it/viewer_markdown.rs`, negative:

- `a_file_above_8_mib_is_shown_as_text_and_says_so`
- `the_channel_serves_a_markdown_session_no_page_and_no_style` (`f/readme.md`, `f/x.html`, `f/x.css`)
- `an_image_through_a_link_that_leads_out_is_not_served`
- `a_file_beside_that_is_no_picture_is_not_served` (`f/secret.png` holding text)
- `a_cut_document_says_so`, `the_notes_of_a_document_go_with_its_mode`, `a_close_while_it_is_read_ends_it`

Positive: `a_markdown_file_opens_as_a_document`, `its_picture_is_served`, `another_encoding_reads_it_again`.

`crates/core`: `a_markdown_body_is_tagged`. `presets.rs`: `o` in both. `tools` tests: `viewer-outline` is not exposed.

UI, negative: `markdown-page.test.tsx` (`markup in every text is drawn as text`: each variant with `<img src=x
onerror=y>` as its text; `a picture without an address shows its words`; `a link is text without a press`),
`no-raw-markup.test.ts` (no source of `src/` names `dangerouslySetInnerHTML`, `innerHTML`, `outerHTML` or
`insertAdjacentHTML`). Positive: each block and inline; 60 blocks at first and 60 more at the end; the outline draws up
to its heading; `o` turns it; find goes to the text; both kits. `e2e/viewer-markdown.spec.ts`: negative, no request
leaves the page while a document with images on the web is shown; positive, a long document scrolled to its end, the
outline by the keys; a screenshot, light and dark.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-control -p commander-module-hotkeys`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, `UPDATE_GOLDEN=1 npm run test:e2e:core`, the
  diff read, then both without the variable
- `npx vitest run` on the changed tests, `npm run test:e2e:ui -- viewer-markdown.spec.ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run lint:ts`, `npm
run lint:code`, `npm run knip`, `npm run check:crate-deps`, `npm run test:scripts`

## Docs

- `docs/architecture/README.md`: the engine depends on `commander-markdown`; the document's way to the screen.

For 09/02's `viewer.md` (a real window): pictures of the folder, a selection copied by `⌘C` and by the Edit menu, a long
document scrolled by the trackpad.

## Pre-flight

- The channel opens for a Markdown session to pictures below its root, and to nothing else: no page, no style, no text,
  no link out. Rows 19 and 20 of 02/01 part A become a picture session's own; every other row holds for both.
- No markup is set anywhere: a test holds it over the sources of both kits.
- An address on the web is counted in the engine and never reaches the UI, so nothing there can load it.
- The body has no count of images: `notes` says it (the design's agent's calls).

## Commit

`feat(ui): a Markdown file shown as a finished document`

## Notes from the implementation

- **The body** is `Markdown { document: Arc<Document>, read }`: a view is copied at each change, and a document may be
  of 8 MiB. `read` tells the UI that it is another text.
- **`document`** takes `Option<&Token>`: a phone's file has no folder to give pictures of. The channel is
  `Channel::to_pictures_of`, `From::Folder` in it, with a new token for each read.
- **`DocumentModel`** has five fields more: `all`, `colours`, `place`, `press` and `said`.
- **A step is bounded by parts and characters too**, and nested blocks count: 60 blocks at the top may be the whole
  file. `End` is the page's own while something is not drawn, as the browser's goes to the end of what is.
- **Measured** in the WebKit of the tests, 20 000 blocks, from the outline to the last of 200 headings: there in about
  1.0 s, the thread held for 40 to 50 ms at a time. The test allows 500 ms.
- **For 03**: `DrawnInline` (`markdown-blocks.tsx`) draws a link as the inlines in it alone; its addresses are
  `DocumentRead.links`.
- In both browsers of the tests a wheel turned while the page grows stops at its old end: the test rolls it again.
- **`target`** is `{ block, take }`, and not a number that counts the asks: `take` is true once, so a page that is drawn
  anew goes nowhere. A scroll that went on before the wish, as after a flick of the trackpad, does not end it.
- **`←` and `→`** in wide code and a wide table are the page's own: WebKit scrolls no focused box sideways by itself.
- **A mark of a footnote** is text of the line with the button over it, so it stays with the word before it.
