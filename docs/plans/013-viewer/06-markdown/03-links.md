# 013/06/03 — Links

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, macos, modules, control,
testing, app, ui, docs

A link in a document opens a file of the folder in the viewer, with a way back, or asks to open a web address in the
browser. The design: [`../00-design.md`](../00-design.md), "Behaviour" ("Links"), "The two ports" (`open_address`), "The
engine" (the way back), "Dictionary keys" (`link.…`, `open-address`); agent's call 12.

**After this step** a click on `[the design](./00-design.md)` shows that file and `⌘[` goes back; a click on a web
address shows a question with the whole address, Cancel its default; any other link says that it is not opened.

**This is the only place of the app that hands an address to another program.**

## Consumes

- 06/01: `read_address`, `is_web_address`, `Address`. 06/02: the session's links, its root and `page`, `Inline::Link`,
  `kit.MarkdownPage`, `target`.
- 01/01: `ContentSource::{facts, resolve}`. 01/03: `Session`, `begin` and `spawn`, the one way to a new session,
  `CommandError::UnknownViewer`, `core.viewer.failed.gone`. 01/04: `ViewerAct`, `plays`, `End::Viewed`, the listing of
  the exposed viewer commands by `list_commands`.
- 03/04: the port `Desktop`, `DesktopError::Failed`, `FakeDesktop`, `MacDesktop`, `AppDesktop`, `Ports.desktop`,
  `ViewerView.said` and its emptying by the next request.
- As built: `Asker`, `Pending::own`, `QuestionQueue::{holds, purge}` (`crates/engine/src/questions.rs`), `answer_as`
  (`crates/engine/src/engine.rs`), `agent_may_answer` (`crates/core/src/agent.rs`), `quit_question`, `question_of`
  (`crates/control/src/tools/reads.rs`), `Workers::spawn`.

## Files

- `crates/core/src/{desktop,question,agent,texts,keymap,commands,lib}.rs`, `agent/tests.rs`, `viewer/{request,view}.rs`,
  `crates/core/locales/en.json`.
- `crates/engine/src/viewer/links.rs`, `links/tests.rs` (new), `viewer/{session,worker}.rs`, `questions.rs`,
  `engine.rs`; `crates/engine/tests/it/viewer_links.rs` (new), `main.rs`.
- `crates/macos/src/{desktop.rs,ffi/desktop.rs}`; `crates/testing/src/fake_desktop.rs`; `app/tauri/src/desktop.rs` with
  its tests.
- `modules/hotkeys/src/presets.rs`; `crates/control/src/{player/calls.rs,player/calls/tests.rs,tools/reads.rs}`, the
  tests of `tools/reads.rs`.
- `app/tauri/tests/bindings.rs`, `app/ui/src/ipc/bindings.generated.ts`; the goldens that hold the keymap.
- `app/ui/src/logic/{use-viewer.ts,use-viewer-keys.ts,use-document.ts,question-model.ts,models.ts}`, `kit/contract.ts`,
  `themes/modern/{markdown-blocks.tsx,markdown.css,viewer.tsx,question-body.tsx}`, `test/plain-kit/index.tsx`,
  `test/questions.ts`, their tests; `app/ui/e2e/viewer-links.spec.ts` (new).
- Docs, below.

## Produces

### The core

```rust
// viewer/request.rs
    Follow { viewer: ViewerId, link: u32 },
    Back { viewer: ViewerId },
// viewer/view.rs, ViewerView
    pub can_go_back: bool,
// desktop.rs, Desktop
    /// `http`, `https` and `mailto` alone, checked again here.
    fn open_address(&self, address: &str) -> Result<(), DesktopError>;
// desktop.rs, DesktopError
    /// Not an address of the web, or a sandbox or a dry run.
    #[error("it is not opened from here")] Refused,
// agent.rs, AskedBy
    /// The viewer: an address taken from the file shown. An agent may only cancel it.
    Viewer,
// question.rs, QuestionBody
    /// Before the browser is opened; the address is the message, which came from a file.
    Address,
/// Open or Cancel; Cancel is the default.
pub fn open_address_question(address: &str) -> Question;
```

`ViewerAct` gains `Back`: `viewer-back`, "Back in the Viewer", "Shows the file whose link led here.", `⌘[` in both
presets, played by an agent: it ends at `End::Viewed`, so it is not in `NOT_EXPOSED`.

| Key                                | English                                                      |
| ---------------------------------- | ------------------------------------------------------------ |
| `core.question.open-address.title` | Open in your browser?                                        |
| `core.question.open-address.text`  | {address}                                                    |
| `core.question.open-address.open`  | Open                                                         |
| `core.viewer.link.refused`         | This link is not opened: it leads outside the file's folder. |
| `core.viewer.link.failed`          | The browser could not be opened.                             |

The question: the title, the message `.text`, the body `Address`, the answers `Confirm` (`…open`, no letter) and Cancel,
`default` Cancel, no field, no "for all", `confirmation()` `None`, so no setting skips it. The body says only what
opens it: it is what tells `question_of` that the message is a file's own word.

**An agent never opens an address and never reads one**: `Asker::OpenAddress` is `AskedBy::Viewer`, for which
`agent_may_answer` allows Cancel alone, in a sandbox too; its arm for the body `Address` is `false` as well.
`question_of` leaves the `message` of such a body `null`, in every tool that words a question. `agent_may_answer` begins
with a list of who may be cancelled alone and matches the bodies after it: both get their arm here, and 09/01 finds them
made.

### The engine (`viewer/links.rs`)

```rust
/// The files to go back to, the oldest dropped.
pub(crate) const VIEWER_BACK: usize = 32;
/// `ViewerRequest::Follow`.
pub(crate) fn follow(inner: &Arc<Inner>, viewer: ViewerId, link: u32) -> Result<(), CommandError>;
/// `ViewerRequest::Back`; nothing when there is no way back.
pub(crate) fn back(inner: &Arc<Inner>, viewer: ViewerId) -> Result<(), CommandError>;
/// What an address leads to from the file shown; the worker calls it for a click in a page too (07/02 part B).
pub(crate) fn go(inner: &Arc<Inner>, viewer: ViewerId, address: Address) -> Result<(), CommandError>;
/// After Open on the question.
pub(crate) fn open_answered(inner: &Arc<Inner>, ask: &AddressAsk);
/// Who asks: the file shown and the address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AddressAsk { pub viewer: ViewerId, pub address: String }
```

`Asker` gains `OpenAddress(AddressAsk)`. Its `Debug` prints no address: it is written by hand.

`follow` refuses with `UnknownViewer` a `viewer` that is not shown and a `link` without a number in the session; then
`go`:

| `Address`             | What happens                                                                                                                                                                                                                                     |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `Here`                | nothing: the UI goes there by `here` itself                                                                                                                                                                                                      |
| `Inside { path, .. }` | the worker resolves the root joined with `path`. Not below the root: `said` is `link.refused`. Not there: `said` is `core.viewer.failed.gone`. Else the resolved path opens in a new session, a folder on its info. The fragment is not followed |
| `Web { address }`     | the question, unless one of `OpenAddress` is shown or waits: then nothing                                                                                                                                                                        |
| `Refused`             | `said` is `link.refused`                                                                                                                                                                                                                         |

- **The check is on what is opened**: `resolve` follows every link, also one in the middle of the path, and the result
  must begin with the session's resolved root; its `FileFacts` are taken from that path and its stamp holds every later
  read. A file changed between the two is `Changed`, as in every mode.
- **The new session** has a new `ViewerId` and a new token, the same `panel`, the same root, `page` the path below that
  root, and the way back with the file left on top: its path, its mode and its encoding. So `../readme.md` in
  `docs/a.md`, opened from `readme.md`, leads back into the root and is allowed.
- `Back` opens the last file of that way in its mode and does not add to it. A file that is gone is shown as
  `failed.gone`, and the way behind it stays. `can_go_back` is whether the way is not empty. `Browse` and a new `Open`
  empty it.
- **A file on a phone**: a phone has no links, so the joined path is opened as `Open` would, with `PHONE_LIMIT`. Its
  channel serves the file shown alone, so its pictures are not shown.
- `Web` is `Pending::own`: no thread waits. On Open `answer_as`, after the lock is released, calls `open_answered`,
  which runs `Desktop::open_address` on a worker `commander-viewer-open`; an error sets `said` to `link.failed` while
  that `viewer` is still the one shown. Closing the viewer, or another file in it, ends its question (`purge`).

### `MacDesktop`

`open_address`: `is_web_address` first, else `Refused`. Each byte outside ASCII is percent-encoded, so a host in
Cyrillic reaches the browser on macOS 13 too; `NSURL` of it, then `NSWorkspace`'s `openURL`; `false` is `Failed`. In a
sandbox and a dry run `AppDesktop` answers `Refused` and calls nothing. `FakeDesktop` records it, or refuses.

### The UI

- A link is a `<button type="button" role="link">` in the text: a press sends `Follow`, or for `here` goes to that
  heading. No `href` is ever written, so a middle click, a drag or a menu of the web view has no address, and
  the window's own page is never navigated: nothing but the hook would hold it, and the lint rules of 02/01 refuse it.
- `DocumentModel` gains `follow: ((link: number) => void) | null` (null in a view that follows nothing) and `goTo:
(anchor: string) => void`.
- Back is a button of the viewer's header while `canGoBack` is true, and `⌘[`.
- `kit.Question` draws the message of the body `address` in full, on as many lines as it needs, never cut, with
  `dir="ltr"`.
- `said` is shown in the viewer's live region of 03/04.

## Tests

`crates/core/src/question.rs`, negative: `open_address_has_cancel_as_its_default`, `no_setting_skips_open_address`.
`agent/tests.rs`, negative: `an_agent_never_opens_an_address` (in a sandbox and on the real disk); positive:
`an_agent_may_cancel_it`.

`crates/engine/tests/it/viewer_links.rs`, negative:

- `a_link_of_another_scheme_is_said_and_not_opened` (`javascript:`, `file:`, `//host`),
  `a_link_above_the_folder_is_said`
- `a_link_through_a_symbolic_link_that_leads_out_is_said`: as the file itself and as a folder in the middle of the path;
  `FakeContent::reads` shows no read of it
- `a_file_that_is_not_there_is_said_and_the_document_stays`
- `cancel_opens_nothing`, `closing_the_viewer_ends_its_question`, `a_second_press_asks_no_second_question`
- `a_browser_that_does_not_open_is_said`, `an_answer_after_the_close_says_nothing`
- `a_link_number_that_is_not_there_is_refused`, `follow_with_an_old_viewer_is_refused`
- `file_33_drops_the_first`, `back_without_a_way_does_nothing`, `back_to_a_file_that_is_gone_says_so`

Positive: `a_file_of_the_folder_opens_and_back_returns_in_its_mode`, `a_file_below_leads_back_above_it_within_the_root`,
`a_link_inside_the_folder_that_stays_in_it_is_followed`, `a_folder_opens_on_its_info`,
`open_gives_the_whole_address_once` (`FakeDesktop`), `a_new_file_has_a_new_token_and_the_old_one_is_dead`,
`a_phones_link_opens_its_file`.

`crates/macos/src/desktop.rs`, negative: `any_other_scheme_is_refused_before_the_system_is_asked`; positive:
`a_host_in_cyrillic_is_encoded` (on the pure function that makes the text for `NSURL`: no test opens a browser).
`app/tauri/src/desktop.rs`: `a_sandbox_opens_no_address`, `a_dry_run_opens_no_address`.

`crates/control`: `the_question_of_an_address_names_none` (the answer of `read_window` does not contain it),
`answer_with_open_needs_the_user`, `viewer_back_plays`. `crates/core`: `follow_and_back_are_tagged`.

UI, negative: a link has no `href`; a `Follow` is not sent twice while one is in flight; the address of the question is
drawn whole and as text. Positive: a press, Enter, a link `here`, Back by the button and by `⌘[`; both kits.
`e2e/viewer-links.spec.ts`: negative, a press on a web link sends `follow` and the page asks nothing outside; positive,
the question over the viewer, Enter cancels; Back.

## Checks

As in 06/02, with `-p commander-macos` and `viewer-links.spec.ts`.

## Docs

- `docs/restrictions/privacy.md`: an address of a shown file goes to the user's browser only by Open on a question that
  names it whole; an agent can neither give that answer nor read the address. Enforced by `agent_may_answer`,
  `is_web_address` in the adapter and the tests above.
- `docs/architecture/README.md`: `Follow`, the way back, `Asker::OpenAddress`, the thread `commander-viewer-open`.

For 09/02's `viewer.md` (a real window): Open starts the default browser with the address, one in Cyrillic too.

## Pre-flight

- One place hands an address to another program, after a question that shows it whole and whose default is Cancel; the
  adapter checks the scheme again; a sandbox and a dry run open nothing.
- `AskedBy::Viewer` and `QuestionBody::Address` are made here. An agent may only cancel, and `question_of` words no
  address.
- The check of the root is on the resolved path that is then opened, not on the text of the link.
- A new file has a new `ViewerId` and a new token; the old token is dead before the new view is published.
- `page_navigates` is 07/02's: a click in a page comes to `go` as an `Address`, one to the web from the list that
  `make_safe` gave (07/01), so its question is this one.

## Commit

`feat(engine): links in a shown document, with a way back and a question before the browser`

## Notes from the implementation

- **`links.rs` works on the state**, under its lock: `follow`, `go` and `back` take `&mut State` and start nothing that
  waits. A file of the folder is looked for by the session's own worker (`Work::Follow`), so no thread is added and a
  press never waits for a disk.
- **A followed file is shown in the same session** under a new `ViewerId` and with no channel, as a step through the
  pictures is, and not in a new one: the way back is the session's, and a worker that hangs is left behind by the same
  rule (`HUNG_VIEWERS`).
- **`Follow` counts only while the document is shown**: in another mode its numbers name nothing (`unknown-viewer`).
- **`ViewerView.origin`** is new: the window keeps the place in a document by it, so `Back` has it again. The place in
  a text or in bytes is not kept: it begins at its start, in its encoding.
- **The host in ASCII** is the question's `danger` (`core.question.open-address.host`), made by `ascii_hosts` with
  `idna`, which was in `Cargo.lock` through Tauri. A host without such a form is refused, as is an address with a
  character that is not seen.
- **One address is opened at a time**: while the browser is being asked, a press on another web link asks nothing.
- **A development build** has a desktop of its own (`desktop_for`): it copies, and answers `Refused` to an address.
- **A link is `<span role="link" tabindex="0">`, not a `<button>`**: the words of a button are a box, and the line did
  not go on from a link of two lines. Enter is its own (`isLinkKey` in `use-viewer-keys.ts`), and it has no address
  either.
- **A link `here`** goes to the block at the top that holds the heading, as the outline does.
- **For 07/02**: `go(state, viewer, address)` takes an `Address` for the file shown; `Inside` needs the root that is
  kept with the document (`Paged::root`), so a page of HTML has to keep one too.
- **After the review** (V86): a `mailto` asks "Write a mail?" (`.mail-title`) and fails with `link.mail-failed`; a file
  that is found to lie outside says `link.outside`, and `link.refused` has words for every address that is refused for
  what it is, `../` too, as `Address::Refused` has no reason. The hosts scroll with the address, each named once. Open
  takes no hasty press (`QuestionModel.guarded`, `useAnswerPress`). A press that selected words follows nothing, and one
  in a `summary` leaves the details as they are (`useLinkPress`).
- **After the second look** (V89, V90): the body is `Address { by }` (`browser`, `mail`), so that the window sets the
  one host of a page beside what scrolls and those of a mail in it. An address has `line-break: anywhere`, as WebKit
  breaks no line of Hebrew with slashes for `overflow-wrap`; a path in any question has it too, and a long name breaks
  in every question. `link.refused` is "its address is not allowed", true for each reason. After a host of a `mailto`
  only the next person, a closing sign or a space may stand.
- **After the third look** (V93): "The address goes on below." (`ui.question.address-below`) stands under what scrolls
  until the end is in view, and keeps its place then (`use-below.ts`). It is the description of the group and is not
  announced. A dialog is never wider than the window: its `max-width` counts its padding.
- **The same refusal twice** is not announced again: no region of the app does that yet.
