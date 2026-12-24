# 013/07/02b — The page on screen, part B: the clicks

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** engine, app, docs

A click on a link of a shown page does what it does in a Markdown document. The design:
[`../00-design.md`](../00-design.md), "The view channel", "The engine" (`page_navigates`), "Behaviour" ("Links").

**After this step** a click on a file of the folder opens it in the viewer, with the way back; one on the web asks, by
the number that `make_safe` wrote in its place; a file that leads out of the folder says that it is not opened. The web
view itself goes nowhere.

## Consumes

- 07/02 part A: `Engine::page_navigates` with its one `true`, the hook `may_open(url) || engine.page_navigates(url)`,
  `ViewerBody::Html`, `links_at`, `viewer_html.rs`; that `l/` is served by nobody. As built, the page is in its channel:
  `From::Page(Arc<ShownPage>)` in `channel.rs`, made by `Channel::to_page` and put in the session by
  `Session::give_for_page`, so a page, its token and its channel are kept or replaced together. `Paged`
  (`pages.rs`) knows only that a page is kept, and has its root (`Paged::root`).
- 07/01: `SafePage.links`, which `read_page` (`pages.rs`) drops today where it makes the `ShownPage`: this part keeps
  it, at most `PAGE_LINKS` addresses of the web, the n-th written in the page as `<links_at><n>`; a link that is refused
  has no `href` any more.
- 06/01: `read_address`, `Address`. 06/03: `links::go`, the way back, `link.refused`, the question of
  `Asker::OpenAddress`. 01/03: the mailbox, one waiting request of each kind.

## Files

- `crates/engine/src/engine.rs`, `crates/engine/src/viewer/{channel,links,pages,session,worker}.rs`;
  `crates/engine/src/viewer/links/tests.rs`, `crates/engine/tests/it/viewer_html.rs`.
- `app/tauri/src/links.rs`, its tests. Docs, below.

## Produces

```rust
// engine.rs
    /// What a click in the shown page asks for. `true`: the address is the page shown, and the web view may go on.
    /// `false`: it may not; what the address means was handed to the viewer's worker. Reads nothing and never waits.
    pub fn page_navigates(&self, address: &str) -> bool;

// viewer/channel.rs: a field more beside `html`, `page` and `root`
pub(super) struct ShownPage {
    /// `SafePage.links`.
    pub(super) links: Vec<String>,
}
// viewer/session.rs, Work: a kind of its own in the mailbox. `Work` is no longer `Copy`, and its `Debug`, by hand,
// prints the kind alone.
    /// A click in the page.
    Click(Address),

// viewer/links.rs
/// What an address asked for by a frame is to the page shown. No `Debug`: it holds words of the file.
#[derive(PartialEq, Eq)]
pub(crate) enum Click {
    /// The page itself, at any fragment.
    Here,
    /// A link to the web: its place in the session's list.
    Link(usize),
    /// `<rest>` of `f/<rest>`, as it came.
    Inside(String),
    /// Nothing of this page.
    Nothing,
}
/// Pure. `page`: `ViewerBody::Html.address` of the page shown, whose token is the only one that counts.
pub(crate) fn read_click(page: &str, address: &str) -> Click;
```

**`page_navigates`**, for the full viewer's session on `Html`, all under one hold of the lock:

| The address                                                           | `Click`   | Answer                                                                                       |
| --------------------------------------------------------------------- | --------- | -------------------------------------------------------------------------------------------- |
| its fragment taken off, exactly `ViewerBody::Html.address`            | `Here`    | `true`: a jump inside the page                                                               |
| `view://localhost/<this token>/l/<n>`, `<n>` as `make_safe` writes it | `Link`    | `false`; `read_address("", links[n])` to the worker; nothing when the list has no such place |
| `view://localhost/<this token>/f/<rest>`                              | `Inside`  | `false`; `read_address("", "./<rest>")` to the worker                                        |
| anything else, another token, no page shown                           | `Nothing` | `false`, and nothing else                                                                    |

- **`<n>` is `0`, or digits without a leading zero, to the address's end**: no sign, no query, no fragment, no further
  part. A number too large for `usize` is `Nothing`.
- **`./` before `<rest>`**: without it a file named `https:` in the page's folder would be read as an address of the
  web. `read_address` decodes the escapes of `<rest>`, which the web view has not decoded. An empty `<rest>` is
  `Refused`.
- **The address is taken from the list under the lock that looked at the token**, so a number never meets the list of
  another page: `links` is part of the `ShownPage`, which is in the channel with its token (part A). `read_address`
  is pure and refuses above `ADDRESS_LENGTH` at once, so the main thread may call it.
- **The worker** gives the `Address` to `links::go`: `Inside` opens the file, with the check of the root on the resolved
  path; `Web` asks the question of 06/03 with the whole address; `Refused` is `link.refused`. No second question is
  asked while one is shown or waits.
- **An address of the web never comes here itself**: `frame-src view:` stops it before the hook is asked, and
  `make_safe` left none in the page. Were one to come, it is `Nothing`: it asks nothing.
- **A page cannot bring up a question by itself, but the hook does not know that a click brought it.** Tauri gives it
  the address alone. What could go to `l/<n>` without a press is gone: a script, `meta refresh`, a form and an inner
  frame (`make_safe`, and the frame's sandbox), and the frame's own load is always `Html.address`. A picture or a style
  asks the channel, not the hook, and gets its 404. What is left if all that failed is one question whose default is
  Cancel.
- The quick view's page (08/01) is never followed: its token is not the full viewer's.

The hook runs on the main thread: `page_navigates` takes the lock for a moment, puts the `Address` in the session's
mailbox as a kind of its own (a newer click takes the place of a waiting one) and returns.

## Tests

`crates/engine/src/viewer/links/tests.rs`, negative: `a_number_that_make_safe_does_not_write_is_nothing` (a table: `l/`,
`l/-1`, `l/+1`, `l/01`, `l/1x`, `l/1/2`, `l/0?q`, `l/0#p`, `l/%30`, `L/0`, a number of 40 digits),
`another_token_host_or_scheme_is_nothing` (`f/` and `l/` each, `view://other/`, a port, `https:`, `mailto:`, `file:`,
`javascript:`, `data:`). Positive: `the_page_at_any_fragment_is_here`, `a_number_and_a_path_are_read`.

`crates/engine/tests/it/viewer_html.rs`, negative:

- `a_link_of_another_token_does_nothing` (the page's own list has that number),
  `a_link_of_the_page_before_a_reload_does_nothing`
- `a_link_of_the_page_before_a_change_of_the_file_does_nothing` (the file changed and was read again, its new page has
  that number too: the old address asks nothing, the new one asks the new page's address)
- `a_number_out_of_the_list_does_nothing` (`links.len()`, and any in a page without links)
- `a_link_asked_of_the_channel_does_nothing`: what an image's `src` and a frame's own load come to, `serve` of
  `/<token>/l/0`: `NotFound`, no event, no question
- `a_web_address_asked_by_a_frame_asks_nothing`, `a_navigation_without_a_page_does_nothing`
- `a_click_repeated_while_its_question_is_open_asks_no_second`, `a_hundred_navigations_ask_one_question`
- `cancel_opens_nothing_and_a_new_click_asks_again` (`FakeDesktop`)
- `a_click_that_leaves_the_folder_is_said` (a file of the folder that is a link out of it)
- `a_file_named_as_an_address_is_a_file` (`./https:/x.html`: no question)
- `a_click_does_not_wait_for_a_disk` (`FakeContent::held`), `nothing_prints_the_address_of_a_click` (`Work`)

Positive: `a_click_on_a_file_opens_it_and_back_returns`, `a_click_on_the_web_asks_with_its_whole_address` (`https` and
`mailto`; the second link of a page asks the second address; Open gives it to `FakeDesktop` once),
`a_fragment_of_the_page_may_go_on`, `a_link_still_asks_after_the_mode_went_and_came_back` (`Html`, `Info`, `Html`, then
`l/0` of the address shown).

`app/tauri/src/links.rs`, negative: `every_other_address_is_refused_and_handed_over` (the table above through the hook's
function: the answer is `false`, and the engine was given the address as it came).

## Checks

- `cargo nextest run -p commander-engine`, `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`

## Docs

- `docs/architecture/README.md`: the click's way from the hook to the viewer. `docs/restrictions/shown-files.md`: what a
  click in a page can do, and that `l/<n>` is asked of the hook alone.

For 09/02's `viewer.md` (a real window): a click on a file, on `#part`, on the web (`https:` and `mailto:`:
the question with the whole address, Cancel, then Open), Return on a link reached by Tab, `⌘` and a click, and Open Link
and Copy Link in the web view's own menu, if it shows one: the first asks too, the second gives the number; `⌘[` back to
the page.

## Pre-flight

- Every answer to the web view but the page shown is `false`; neither `frame-src` nor the frame's sandbox is changed.
- A number is looked for in the list of its own token alone; what the address means is read by `read_address` alone and
  goes by `links::go`, with the same root check and the same question as a Markdown link.
- Nothing waits on the main thread, and a page cannot flood it: one waiting click, one question.

## Commit

`feat(engine): links of a shown page open in the viewer or ask`

## Notes from the implementation

- **The list is reached through the channel** (`Channel::link`, `Session::page_link`), as the page is private to it.
- **Each click has a number of its session** (`Work::Click`), and the one that counts is kept under the state's lock
  (`Session::clicked`). A newer click takes its place; another mode, encoding or file, a reload and the close leave
  none. The worker does a click only when its number is still that one, so a click it already took does nothing either,
  whatever came since.
- **"Nothing came" of the integration tests** waits for the end of the count of the lines, which the worker is handed
  after the click: a barrier that is itself a click would take the place of the one it looks for.
- **A click on the web is not handed over while an address is asked about or opened.** `ask` alone would drop it only if
  the worker came to it before the answer.
- **A newer click ends the search for the file of the one before**, at the hook, as the disk may not answer for it.
- **Other spellings:** the scheme, host, token, `f` and `l` count only byte for byte. Below `f/` the path is read by
  `read_address`, so another spelling of the page's own name (`%70age.html`, `page.html?q`) is refused to the web view
  and opens that file in the viewer as a link to it would, with the way back.
- **`l/<n>`** is read by the rule of `p/<n>` (`number_of`), whose numbers have 32 bits.
- `nothing_prints_the_address_of_a_click` is in `links/tests.rs`, as `Work` is the engine's own.
- Not proved by a test: that a real web view gives the hook each click. It is on the list for 09/02 above.
