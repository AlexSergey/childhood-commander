# 013/07/02a — The page on screen, part A: the page and its barriers

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, app, ui, scripts, docs

An HTML file opens as its page, in a sandboxed frame on the view channel. The design:
[`../00-design.md`](../00-design.md), "The view" (`Html`), "The view channel", "Dictionary keys"; the promises of the
barriers: [the plan](./readme.md).

**After this step** F3 on `index.html` shows the page with its styles and pictures; a script never runs, nothing on the
web is loaded, and both are said. The hook refuses every click, and a link to the web is a number nobody follows yet
(part B).

## Consumes

- 07/01: `make_safe(html, page, links_at)`, `SafePage` (its `links` are part B's), `TooDeep`,
  `fixtures/viewer/hostile*.html` and their goldens.
- 02/01: `Engine::serve`, `Served::Found { bytes, media, page }`, `Channel`, `Token`, the two policies
  (`view_channel.rs`), `links`, `may_open` and the plugin's `on_navigation` (`links.rs`), `frame-src view:` in both
  policies of the app, and the two tests of the IPC
  (`a_request_from_the_view_origin_without_the_key_runs_nothing`, `the_key_alone_stands_there`).
- 03/05: `whole_text`. 01/03: `Session.work`. 05/01: `fall_back`, `note.too-large`. 05/02: `note.too-deep`. 06/02: the
  root, `page`, `note.remote-images`, what a Markdown session's channel gives. 02/03: the notes of the body, which go
  with their mode.
- 01/03: `ViewerMode::Html`, `core.viewer.mode.html`. 03/02: `SetEncoding`.
- As built: `app/ui/playwright.config.ts`.

## Files

- `crates/engine/Cargo.toml` (`commander-html`), `Cargo.lock`;
  `crates/engine/src/viewer/{pages,channel,session,worker}.rs`, `engine.rs`;
  `crates/engine/tests/it/viewer_html.rs` (new), `main.rs`; `scripts/check-crate-deps.ts` with its test.
- `crates/core/src/{texts.rs,viewer/view.rs}`, `crates/core/locales/en.json`.
- `app/tauri/src/{links,view_channel}.rs` with their tests; `app/tauri/tests/bindings.rs`.
- `fixtures/viewer/page-policy.txt` (new).
- `app/ui/src/ipc/bindings.generated.ts`, `logic/{use-viewer,models,index}.ts`, `kit/{contract,index,page-frame}.ts`
  (the last new), `themes/modern/{html-page.tsx,html-page.css}` (new), `themes/modern/{viewer.tsx,index.ts}`,
  `test/plain-kit/index.tsx`, `test/fixtures.ts`, `locales/en.json`, their tests;
  `app/ui/e2e/{viewer-html,barriers}.spec.ts` (new).
- `docs/deferred/{remote-images.md (new),README.md}` and the docs below.

## Produces

### The wire

```rust
// view.rs, ViewerBody
    Html { address: String },
```

`address` is `view://localhost/<token>/f/<page>`.

| Key                                             | English                                                                                         | When                    |
| ----------------------------------------------- | ----------------------------------------------------------------------------------------------- | ----------------------- |
| `core.viewer.note.scripts`                      | Scripts are never run.                                                                          | `scripts` above 0       |
| `core.viewer.note.frames.one` / `.other`        | {count} embedded page is not shown. · {count} embedded pages are not shown.                     | `frames` above 0        |
| `core.viewer.note.remote-images`                | as in 06/02                                                                                     | `remote_images` above 0 |
| `core.viewer.note.media.one` / `.other`         | {count} video or sound is not played. · {count} videos or sounds are not played.                | `media` above 0         |
| `core.viewer.note.remote-styles.one` / `.other` | {count} style sheet on the web is not loaded. · {count} style sheets on the web are not loaded. | `remote_styles` above 0 |

`ViewerView.notes` holds them in this order, as notes of the body: they leave with the mode and come back with it.

### The engine

```rust
// viewer/pages.rs
/// The largest HTML file shown as a page.
pub(crate) const PAGE_LIMIT: u64 = 16 * 1024 * 1024;
/// The largest style sheet the channel gives.
pub(crate) const STYLE_LIMIT: u64 = 4 * 1024 * 1024;
/// What stands before the number of a link of the page: `view://localhost/<token>/l/`.
pub(crate) fn links_at(token: &Token) -> String;
// viewer/session.rs, in `Session`. It is there only with the channel whose token its links were written with.
    page: Option<ShownPage>,
/// A page made safe, as the channel gives it. It has no `Debug`: it is the file's content.
pub(super) struct ShownPage { pub html: String }
// viewer/session.rs, impl Session
    /// Puts a page read anew in the place of the one before, its channel with it, also when the file is the same.
    pub(super) fn give_out_page(&mut self, channel: Channel, page: ShownPage);
// engine.rs
    /// Whether a frame may go to `address`: only when it is, its fragment taken off, exactly `ViewerBody::Html.address` of the
    /// page shown. Reads nothing and never waits. Part B hands every other address to the viewer.
    pub fn page_navigates(&self, address: &str) -> bool;
```

- An HTML file has the modes `[Html, Text, Hex, Info]` and opens on `Html`; one whose name is not UTF-8 has no address,
  so it has no `Html` and opens on `Text`. The worker reads it (`whole_text`, `PAGE_LIMIT`), makes a new channel with
  its token, runs `make_safe` with the page's path below the root and `links_at` of that token, and then, under one hold
  of the lock, puts the page and its channel in the session and publishes the address. Above the limit:
  `note.too-large`; `TooDeep`: `note.too-deep`; both as text.
- **`serve` answers the page from the session, never from the disk**, as `text/html; charset=utf-8` with the policy of a
  page. `f/` of any other file whose bytes or name say HTML is 404: a page that `make_safe` has not seen cannot be
  reached by any address. The limit of 16 MiB is that of the file, so the page kept may be longer.
- **Nothing is served under `l/`**: it is an unknown first part to `read_path`, so a 404 like any other, whatever the
  number, and no question comes of it. So a picture, a style or a frame that names a link does nothing.
- Of the files below the root the channel gives pictures, as in 06/02, and those named `.css`, as `text/css;
charset=utf-8` by their name, at most `STYLE_LIMIT`, read by `read_below` when asked. A style's own
  `@import` of a file of the root comes the same way.
- **A phone's page** has its text and its own styles; its channel serves that page alone.
- **A page, its list of links, its token and its channel are one thing**: kept together or replaced together, under one
  lock. The links are written with the token, so a page beside another token has links that do nothing, and a new list
  under an old token would answer a click in the older document.
  - **Kept**: another mode leaves all of it, and the way back to `Html` shows it at once with the same address
    (`at_hand`): nothing is read and nothing is made.
  - **Replaced**: whatever reads the page anew (`SetEncoding`, `Reload`, a file that changed) makes a new token and
    channel, **also when the file is the same**, so the web view loads it anew. `Session::give_out` keeps the channel of
    the same file (02/01), so a page never goes through it but through `give_out_page`.
  - **Dropped**: `SetEncoding`, `Reload`, a look that found the file changed, a failure and the end drop the page and
    the channel at once. A look at an HTML file gives out no channel by itself, and leaves the one of a page that is
    kept.

**The hook.** The plugin's `on_navigation` answers `may_open(url) || engine.page_navigates(url)`: what 02/01 refuses is
asked here, so its table stays as it is. The frame's own first load goes through the hook as any other, so the address
of the page shown must be let through already in this part, and nothing else is: a click on a link, a dead token,
another file of the root, a link's number are `false`. The hook is never asked for an address of the web: the app's
`frame-src view:` stops it before, and stays as it is. While the engine is not in the app's state the answer is
`may_open` alone.

### The UI

```ts
// kit/page-frame.ts
/** The `sandbox` of the page's frame: every restriction, no exception. */
export const PAGE_SANDBOX = '';
// kit/contract.ts
export type HtmlPageProps = { readonly model: { readonly address: string; readonly title: string } };
```

- `kit.HtmlPage` draws one `<iframe sandbox={PAGE_SANDBOX} referrerPolicy="no-referrer" src
title>`; `key` is the address, so a new page is a new frame. It has a white ground in both appearances, as a page
  expects. What was left out is among the notes, which `kit.Viewer` draws above it (01/05).
- **The keys stay the viewer's.** A frame that has the focus gives no key to the window, and a page without scripts
  cannot hand one on: when the window loses the focus to the frame by a press, the focus goes back to the viewer at
  once, so `Escape` always closes. Tab goes into the frame, where the arrows scroll it, and out of it after its last
  link. The wheel and the trackpad scroll it always.
- `viewer-find` and `⌘C` as in 06/02: find goes to the text; a selection in the page is copied by the web view.

## Tests

### Each barrier alone (`app/ui/e2e/barriers.spec.ts`, in both browsers)

Files are answered by the test itself (`page.route`) from two hosts that exist nowhere: `http://view.test/` stands for
the channel, `http://outside.test/` for the web; every request to the second is recorded. The host page is the test's
own, holds one frame, and keeps each message it gets. What is pressed is pressed each in a fresh load. The frame's
attribute is `PAGE_SANDBOX`, imported from the kit; the policy is `fixtures/viewer/page-policy.txt` with `view:`
replaced by `http://view.test`, and a Rust test holds that file equal to what the channel sends.

| Test, for `hostile.html`, `hostile-refresh.html` and `hostile-base.html`    | The page                | `sandbox` | The policy        | Expected                                                                                                                 |
| --------------------------------------------------------------------------- | ----------------------- | --------- | ----------------- | ------------------------------------------------------------------------------------------------------------------------ |
| `the control: without a barrier the scripts run and the requests go`        | as written              | none      | none              | s01, s04, s06, s08, s10, s21 ran; n01, n11, n14, n20, l01, c01, c02, r01, b01 came: the test can see both                     |
| `the frame alone runs no script`                                            | as written              | yes       | none              | no message; r01, r02 did not come; the host page is where it was, no window and no download was opened; n21 did not come; l01 came: the frame does not hold a click |
| `the policy alone runs no script and asks nothing outside`                  | as written              | none      | whole             | no message, no request outside, c01 to c06 included, but l01 to l04, as a policy of the page does not hold a click       |
| `the policy without its own sandbox still runs no script and loads nothing` | as written              | none      | without `sandbox` | no message; no request outside but r01 and l01 to l04, navigations, which a policy does not stop             |
| `make_safe alone runs no script and its markup asks nothing outside`        | the golden `.safe.html` | none      | none              | no message; no request outside but c01 to c06, the links pressed too                                                     |
| `the app's own frame-src stops a click that make_safe did not see`          | as written              | none      | none; the host page has `frame-src http://view.test` | l01 to l04 did not come                                                                  |

- No wait is by the clock: after the frame's `load` and the presses, the host page loads a second frame from `view.test`
  and waits for its `load`, twice; what has not come by then is judged not to have come. The control shows that it comes
  by then.
- Where one of the two browsers does not do a thing in the control, the line names it there; the numbers above are those
  both do. The step writes what each did in the conclusions.

`crates/engine/tests/it/viewer_html.rs`, negative:

- `the_page_served_is_the_one_made_safe` (the answer to `Html.address` is `hostile.safe.html`; the text `<script` is in
  no answer of the session, the token of `links_at` put in place of the golden's zeros)
- `another_page_of_the_folder_is_not_served`, by its name, and as `x.css` or `x.png` holding HTML: the last two are
  answered 404 or as `text/css`, never as a page
- `a_link_asked_of_the_channel_does_nothing` (`/<token>/l/0` of a page with a link, as an image's `src` or a
  frame's own load would ask for it: `NotFound`, no event, no question)
- `the_page_is_not_served_with_a_dead_token`, `a_page_read_again_has_a_new_token` (a table: `Reload`, `SetEncoding`, a
  file that changed; its path is the same each time, the old address is `NotFound`, and every `l/` in the page served
  has the token of its own address)
- `a_page_is_kept_while_another_mode_is_shown` (`Html`, `Info`, `Html`: the same address and the same page, and
  `FakeContent` was asked for nothing more)
- the same two with a click are written in part B, where a click first does something:
  `a_link_still_asks_after_the_mode_went_and_came_back` and
  `a_link_of_the_page_before_a_change_of_the_file_does_nothing`
- `a_file_above_16_mib_is_shown_as_text`, `a_page_too_deep_is_shown_as_text`
- `only_the_page_shown_may_be_gone_to` (a table: another token, a dead one, another file of the root, `l/0`, `file:`,
  `javascript:`, `data:`, `view://other/`, `https:`; no page shown), `page_navigates_does_not_wait_for_a_disk`
  (`FakeContent::held`)
- `a_page_whose_name_is_not_utf_8_opens_as_text`, `the_notes_of_a_page_go_with_its_mode`

Positive: `an_html_file_opens_as_its_page`, `its_style_and_picture_are_served`, `what_was_left_out_is_said_in_order`,
`the_page_shown_and_its_fragments_may_be_gone_to`.

`app/tauri`, negative:

- `view_channel.rs`: `the_policy_of_a_page_is_the_fixture` (`page-policy.txt`, byte for byte)
- `links.rs`: `every_other_address_is_refused_and_handed_over` (through the hook's function, over a fake engine's
  answer), with `the_shown_page_is_let_through` beside it
- the two tests of the IPC from the `view:` origin stand since 02/01 and are run again here: from this step
  on a page lives at that origin

`crates/core`: `an_html_body_is_tagged`. UI, negative: `html-page.test.tsx` (`the frame has every restriction`: the
attribute is there and empty; `a press in the page gives the focus back`), positive: a new address is a new frame; both
kits. `e2e/viewer-html.spec.ts`: negative, `Escape` closes after a press in the frame;
positive, the page under its notes. The mock answers no `view:`, so the frame is empty there and no screenshot of it is
taken: the picture is in `viewer.md`.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-html`, `cargo nextest run -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read, then without the variable
- `npx vitest run` on the changed tests, `npm run test:e2e:ui -- barriers.spec.ts viewer-html.spec.ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run lint:ts`, `npm
run lint:code`, `npm run knip`, `npm run check:crate-deps`, `npm run test:scripts`

## Docs

- `docs/deferred/remote-images.md` and its row: **Remote images on request**, agreed 2026-12-22 (design 013, decision
  14), due at plan 028. What is postponed: a button beside "{count} images on the web are not loaded" that loads them
  for the file shown, asked each time and never remembered (decisions 4 and 7), never a style sheet. Why: nothing guards
  the network yet. What it needs: the guard of plan 028, the addresses kept by the session, a policy that names them,
  the barriers' tests again with it.
- `docs/restrictions/shown-files.md`, "A shown file is untrusted", that 02/01 began: the table of the three barriers
  with their tests, and that CSS has one barrier against the network. `docs/restrictions/privacy.md`: what CSS of a
  shown page asks for is kept from the network by the policy alone.
- `docs/architecture/README.md`: the engine depends on `commander-html`; the page's way. `docs/testing.md`:
  `barriers.spec.ts` and its hosts.

For 09/02's `viewer.md` (a real window), each on macOS 13 too if one is at hand: a page with a style sheet, a picture
and a CSS background from its folder; `hostile.html` (nothing moves, no window, no request in the system's network
list); a click on `#part`; `Escape` after a press in the page; Tab into it and the arrows; a selection copied.

## Pre-flight

- The page served is the one kept in the session after `make_safe`; no address leads to the file as it is on the disk.
- Three barriers, each tested with the two others taken out; the policy's test uses the very text the channel sends.
- `PAGE_SANDBOX` is empty: no script, no form, no window, no download, an origin of its own. Never `allow-same-origin`.
- `page_navigates` is made here with one answer (the page shown), as without it the frame could not load at all; part B
  adds what happens to the rest.
- A page and its channel are put in the session by `give_out_page` alone and dropped together: no path leaves a page
  beside another token.
- No file writes an address of `l/`: `make_safe` alone does, with the token of this very page.
- The parsing runs outside `readers` and off the lock; what it gives after its `Session.work` was cancelled is dropped.

## Commit

`feat(ui): an HTML file shown as its page, with no script and nothing remote`

## Notes from the implementation

- **The page is in its channel**: `From::Page(Arc<ShownPage>)` holds the text, its path below the root and the root.
  There is no `Session.page` and no `give_out_page`: a document's own way does it (`Session::give_for_page`), and with
  one value less nothing can stand beside another token. `Paged` keeps the base, as for a document. `STYLE_LIMIT` and
  `links_at` are in `channel.rs`, where an address is made and read.
- **`give_out(None)` keeps the channel of what is kept**: a look at an HTML or a Markdown file finds no channel for it.
  A failure lets the page go first (`give_nothing`).
- **A page with a root** (a link was followed to it) has its path below that root in its address, and a folder on the
  way whose name is not UTF-8 takes the mode away as its own name does.
- **The focus goes back a frame of the screen after the press**, not in the `blur` itself: WebKit and Chromium then
  still give the keys to the page, although the document says that the viewer has the focus. In a `setTimeout` a second
  press of a double click left the focus nowhere in WebKit. What was selected stays selected.
- **`⌘C` and `⌘A` after a press in the page** (ruling V94): on their keydown the page gets the focus, the default is
  left alone, and the viewer has the focus back 100 ms later (`lendPageFocus`, `usePageFocus`). A fixed time, as no
  event tells the end: neither browser gives the window the `keyup` then, the page has it. A key pressed in these 100 ms
  is the page's. It holds until something else of the viewer is pressed or has the focus, and for that page alone.
  Without a press `⌘C` finds nothing selected and `⌘A` does nothing. Copy and Select All of the Edit menu, chosen by the
  mouse, are not helped: no key tells of them. That the web view then copies is not proved: no test writes the
  clipboard, and in the headless WebKit the default of the chord still went to the window's page. In the app the native
  menu should do it after the keydown.
- **After Tab into the page a press in it changes nothing**: the page has the focus already, so the window is told
  nothing and `Escape` does nothing until Tab leaves the page or the viewer is pressed outside it.
- **After Tab out of the page** the focus would go to what the viewer covers: it goes back to the viewer.
- **The web view's own menu on the page cannot be held**: its `contextmenu` goes to the page's document, which has
  another origin and runs no script, and the window hears nothing of it.
- **What each browser did in the control** (Playwright's WebKit and Chromium). Both ran s01 to s25, s27, s29 to s36 and
  s38; WebKit s37 and s40 too; neither s26, s28 and s39. Both asked for b01, b02, c01 to c05, l01 to l03, n01, n02, n04
  to n07, n10, n11, n13 to n18, n20 to n22, n26, n28, n38 to n41, n45 and r01; WebKit for l04, l09, n03, n29 and n46
  too, Chromium for c06, n09 and n25. r02 and r03 came in neither: r01 wins.
- **Behind the frame alone** what a `use` draws of `hostile.svg` is not drawn, as the page has an origin of its own: so
  l09 goes only where the policy has no `sandbox`.
- **For the presses** the lines n06 and n07 are taken out of the page: WebKit holds the page's `load` for 3 s over each.
  The first load of every test has them.
- **Every request is answered by the test**, and what none of its routes sees would go to a proxy that is not there.

- **w01 to w03** (ruling V95): a link to a new window, one that is a download (answered with `Content-Disposition:
  attachment`, as the attribute alone downloads nothing in a page without an origin) and one to the top page. In the
  control and behind the policy without its `sandbox` Chromium did all three, WebKit the window and the top page: a
  download of a frame is seen in no test of WebKit. The frame's test fails in both browsers with `allow-popups` or
  `allow-top-navigation` in the `sandbox`, with `allow-downloads` in Chromium alone; three tests of their own keep that
  proof.
- **A read of the text or the bytes that fails** drops a page or a document that is kept, with its channel
  (`Session::drop_rows`).

For 09/02's `viewer.md`, beside the list above. **The first check of a page**: words selected in it with the mouse, then
`⌘C`, pasted elsewhere and compared; `⌘A` and `⌘C` the same; `Escape` right after closes. If nothing is copied, it is a
known issue. Then: Copy of the Edit menu by the mouse after such a selection (not expected to copy); Tab into the page,
a selection, `⌘C`, a press in it and `Escape` (nothing until Tab leaves it); the web view's own menu on a link, a
picture, a selection and an empty place, and whether its Reload loads the page or the whole window anew.
