# 013/02/01b — The view channel, part B: the shell

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** app, docs

The scheme `view`, answered from the engine off the main thread with a policy on every answer; the hook that lets no
frame go anywhere; the app's policy; the key of the IPC. The design: [`../00-design.md`](../00-design.md), "The view
channel"; agent's calls 16 and 17; "Limits".

**The riskiest step of 013. After this step** the channel answers for an open picture, and nothing asks it yet: the
address comes to the window with 02/02. The frame of a page (07/02) finds its policy already there and pinned.

## Consumes

- 02/01 part A: `Engine::serve(&self, path: &str) -> Served`, `Served::{Found { bytes, media, page }, NotFound}`. `path`
  is the address's path with its escapes as they came: `/<token>/f/<name>`.
- 01/03: `HUNG_VIEWERS` (4), whose number the threads below follow.
- As built: `register_asynchronous_uri_scheme_protocol`, `plugin::Builder::on_navigation`, the feature `test` of `tauri`
  (a development dependency already), `GUARD` of `app/tauri/src/test_support.rs`.

## Files

- `app/tauri/src/{view_channel,links}.rs` (new), `app/tauri/src/lib.rs`, `app/tauri/tauri.conf.json`,
  `app/tauri/tests/config.rs`. `capabilities/default.json` is **not** changed.
- `docs/restrictions/shown-files.md` (new) and the docs below.

## Produces

```rust
// app/tauri/src/view_channel.rs
pub(crate) const SCHEME: &str = "view";
/// What is asked of the core; the engine in the app, a fake in the tests.
pub(crate) trait Serves: Send + Sync + 'static { fn serve(&self, path: &str) -> Served; }
pub(crate) struct ViewChannel { /* the waiting requests and who reads, behind one mutex */ }
impl ViewChannel {
    pub(crate) fn new(source: Arc<dyn Serves>) -> Self;
    /// Answers through `respond`, exactly once, always from another thread but for 503 and what is refused unread.
    pub(crate) fn ask(&self, request: &Request<Vec<u8>>, respond: Respond);
}
pub(crate) type Respond = Box<dyn FnOnce(Response<Vec<u8>>) + Send>;
/// Pure: the path to ask for, or `None` for a request the channel refuses unread.
pub(crate) fn asked_path(request: &Request<Vec<u8>>) -> Option<&str>;
/// Pure: the answer with its headers.
pub(crate) fn answer(served: Served) -> Response<Vec<u8>>;

// app/tauri/src/links.rs
/// The plugin `links`: no frame leaves the app.
pub(crate) fn links<R: Runtime>() -> TauriPlugin<R>;
/// Pure: whether a frame may go to `url`. `dev`: the address of the development server, in a development run alone.
pub(crate) fn may_open(url: &Url, dev: Option<&Url>) -> bool;
```

### Every answer

| `Served`                                   | Status | `Content-Type` | Body      |
| ------------------------------------------ | ------ | -------------- | --------- |
| `Found`                                    | 200    | `media`        | the bytes |
| `NotFound`, and whatever is refused unread | 404    | —              | empty     |
| a request over the queue                   | 503    | —              | empty     |

All of them, 404 and 503 too, have exactly these headers besides: `X-Content-Type-Options: nosniff`,
`Cache-Control: no-store`, `Referrer-Policy: no-referrer`, `Content-Security-Policy`. No `Access-Control-Allow-Origin`:
no script may read a body. The policy, with `page: true`:

```text
default-src 'none'; img-src view: data:; style-src view: 'unsafe-inline'; form-action 'none'; base-uri 'none'; sandbox
```

and for anything else, 404 and 503 too:

```text
default-src 'none'; style-src 'unsafe-inline'; sandbox
```

### What is refused unread, and its test

Each is 404 with an empty body, before the engine is asked. The engine's own refusals (5 to 27) are part A's.

| #   | Refused                                                   | Where                 | Test                                       |
| --- | --------------------------------------------------------- | --------------------- | ------------------------------------------ |
| 1   | a scheme other than `view`                                | shell, `asked_path`   | `another_scheme_is_refused`                |
| 2   | a host other than `localhost`; none; a port; a user in it | shell                 | `another_host_a_port_or_a_user_is_refused` |
| 3   | any method but `GET` (`HEAD`, `POST`, `OPTIONS`, …)       | shell                 | `every_method_but_get_is_refused`          |
| 4   | a query, an empty one (`?`) too                           | shell                 | `a_query_is_refused_an_empty_one_too`      |
| 28  | a panic below `serve`                                     | shell, `catch_unwind` | `a_panic_is_answered_as_not_found`         |
| 29  | the engine is not there yet, or is shut down              | shell                 | `before_the_engine_everything_is_refused`  |

One more table test pins that nothing says why: `every_refusal_is_the_same_answer` (rows 1 to 4, 28 and a `NotFound`,
compared as whole responses).

### The threads of the channel

- `ask` runs on the main thread: it reads the request, puts it in the queue and returns. It never waits.
- A request is of a **group**: the first part of its path (the token as it was asked). At most 4 requests of one group
  are read at a time, and at most 16 in all; at most 4 096 wait, at most 2 048 of them of one group; the next is
  answered 503 at once: a page may ask for hundreds of pictures at once, and an `<img>` does not ask again. So a session
  on a disk that does not answer holds its own 4 threads and never the next session's. Four such sessions hold all 16,
  and what a fifth asks for waits: `HUNG_VIEWERS` does not count the channel's reads.
- A thread, `commander-view`, is started when a request may be read and none is free, takes the first waiting one that
  may be, and ends when there is none. The responder stays outside `catch_unwind`, so a panic is answered too: a request
  without an answer would hang in the web view. A thread that cannot start: 503.
- **When a token ends**, what waits for it is answered 404 at once and leaves the queue, also while its reads hang. The
  engine publishes a `ViewerChanged` after every end of a token; the forwarder of the events gives each event to
  `view_channel::hear`, which asks `Engine::is_token_alive` of the tokens that wait or are read.
- WebKit may cancel a request; its answer is then dropped by the web view's library.

The app registers the scheme on the `Builder`, before `setup`: the source looks the `Engine` up in the app's state, and
answers `NotFound` while it is not there.

### The app's policy and the hook

`tauri.conf.json`, `csp` and `devCsp`: `img-src 'self' data: view:` and the new `frame-src view:`. Nothing else changes.

`may_open`: `true` for `tauri://localhost` with any path; for the origin (scheme, host, port) of `dev`, which is
`devUrl` when `tauri::is_dev()` and else `None`; for `about:blank` exactly. Everything else is `false`: `http`, `https`,
`file`, `data`, `blob`, `javascript`, `about:srcdoc`, `view`, `ipc`. The page shown and `Engine::page_navigates` come
with 07/02, which asks beside this table and does not change it.

### A page of the channel and the IPC

Tauri takes a registered scheme for a local origin, so the capability alone would not stop a script of a `view:` page.
What stands there is the key of the IPC, given to the main frame alone. A request without it is dropped by Tauri
**without any answer**: `get_ipc_response` of its test support would panic, so the test calls `webview.on_message`
itself with a responder that sends to a channel.

- `a_request_from_the_view_origin_without_the_key_runs_nothing`: the URL `view://localhost/<token>/f/a.html`, a key that
  is not `INVOKE_KEY`; the channel of the responder is disconnected without a message, and the command's counter is 0.
- `the_key_alone_stands_there` (the control): the same request with `INVOKE_KEY` runs the command. It shows that the
  first test does not pass for another reason, and why nothing may hand the key to a frame.

## Tests

`app/tauri/src/view_channel.rs`, over a fake `Serves` with a gate. `mod negative`: rows 1 to 4, 28, 29,
`every_refusal_is_the_same_answer`, `the_4097th_waiting_request_is_answered_busy`,
`the_2049th_waiting_request_of_a_group_is_answered_busy`,
`a_group_that_hangs_does_not_stop_another`, `a_fifth_request_of_a_group_waits`, `every_request_is_answered_once`.
`mod positive`:

- `the_policy_of_a_page_is_byte_for_byte`, `the_policy_of_anything_else_is_byte_for_byte`
- `every_answer_has_the_four_headers_and_no_other` (200, 404, 503)
- `a_request_is_answered_off_the_thread_that_asked`, `the_escapes_reach_the_core_as_they_came`

`app/tauri/src/links.rs`: negative `no_frame_leaves_the_app` (a table: each scheme above, `http://localhost:1420` in a
release, `http://localhost:1421`, `https://localhost:1420`, `tauri://evil`, `about:blank#x`, `view://localhost/…`);
positive `the_apps_own_page_and_a_blank_one_open`, `the_development_server_opens_in_a_development_run`.

`app/tauri/src/view_channel.rs` also holds the two tests of the IPC, on `mock_builder` with the scheme registered.

`app/tauri/tests/config.rs`: negative `no_capability_names_the_view_scheme`; positive `both_policies_are_pinned` (`csp`
and `devCsp`, whole, byte for byte).

## Checks

- `cargo nextest run -p commander-app --locked`; `npm run test:e2e:ui` (its server sends the app's `csp`; nothing
  changes)
- `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo fmt --all --check`
- `npm run check:crate-deps`; `npm run check:machete`; `npm run check:deny`

## Docs

- `docs/architecture/README.md`: the scheme, the threads (`commander-view` in their table), the hook.
- `docs/restrictions/shown-files.md` (new), "A shown file is untrusted", with what stands so far (what the channel
  serves, the refusals, the policies, the hook, the key), each with the name of its test, and its row in
  `docs/restrictions/README.md`. 07/02 and 09/02 go on with it.

For 09/02's `viewer.md` (a real window): the app starts and reloads in a development run with the hook in place, and
starts from a bundle; an `<img>` on a dead address shows nothing and the console names no file; a picture shown fast
many times over, and the viewer closed meanwhile, leaves no picture that never comes; `⌘Q` while a picture is read from
a share that does not answer quits; a `view:` answer in the web inspector has the headers above and no other but
`Content-Length`, which the web view's library adds.

## Pre-flight

- A request to the IPC from `view:` without the key gets no answer and its command does not run. The control
  with the key shows that the test sees a command that does run.
- A panic below `serve` is caught, and the responder is outside of it: every request is answered once.
- The main thread only queues: no lock of the engine, no read. The waits of the tests are on channels and gates.
- One dead disk holds the 4 threads of its own token; four of them hold all 16, and a fifth viewer's requests wait.
  The 16 are the bound: `serve` holds no `Held`, so `HUNG_VIEWERS` does not count these reads.
- `may_open` refuses every `view://` address here, so a frame can show nothing until 07/02.

## Commit

`feat(app): the view channel, its policies and the navigation hook`

## Notes from the implementation

- The tests of the channel are in `app/tauri/src/view_channel/tests.rs`, as those of `control.rs` are in a file of their
  own.
- A thread is started for each request that may be read at once and is handed its request only once it runs: a thread
  that cannot start would drop the responder with it. A place given back goes to the first waiting request that may have
  it under the same lock, so no thread is ever idle and none is needed to wake another.
- A responder that panics is caught too, so its group gets its place back. The start of a thread is injected, so that
  the 503 of a thread that cannot start has its test.
- `AppEngine`, the source of the app, is made at the first request, which brings the handle of the app: the scheme is
  registered before there is one.
- The host is compared as it is written: `LOCALHOST` is refused.
- After the review: the channel is in the app's state (`channel_of`, managed in `setup`), so that `hear` reaches it; the
  16 threads are `HUNG_VIEWERS` times 4, by the constant; the queue took 64 and 48 before.
- What holds a frame is `frame-src view:`, before the hook is asked (measured in WebKit on 2026-12-22); the hook alone
  holds the window's own page. So lint rules refuse whatever navigates it (`navigationConfig` in `eslint.config.ts`).
- Read in Tauri 2.12.5: an address that its `Url` cannot parse never reaches the hook and is let through; nor is the
  hook asked while the webview is not registered yet, at its own first load. An address its `http` cannot parse is
  answered 404 by the web view's library, without our headers and without a body.
