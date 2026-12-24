# 013/09/01 — The cases

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-22 · **Modules:** core, engine, control, sandbox, e2e,
ui, docs

What an agent reads of the viewer; the case file `viewer`, played by the runner and by an agent's session with one
golden; and a canary: a word that stands only inside a file is nowhere but in the window. The design:
[`../00-design.md`](../00-design.md), "The agent", "Tests by plan" 09, "Limits".

**After this step** an agent that shows a file knows that it is shown, in which mode and what the viewer says about it,
and not one word of what is in it.

## Consumes

- 01/03 to 08/02: `ViewerView`, `ViewerBody`, `ViewerMode`, `BrowseView`, `Snapshot.{viewer, quick_view}`,
  `ViewerChanged`, `QuickViewChanged`, the commands and what each step put in `plays` or `NOT_EXPOSED`; `event_line`'s
  arms.
- 06/03: `Asker::OpenAddress`, whose question holds an address **taken from the file**; `AskedBy::Viewer`,
  `QuestionBody::Address`, the arms of `agent_may_answer` and `question_of`. 01/04: `End::Viewed`, the listing of the
  exposed `Viewer` commands by `list_commands`. 08/01 part B: `End::QuickViewed`.
- As built: `Player`, `End` and `Player::next` (`crates/control/src/player.rs`, `player/end.rs`); `WindowRead`,
  `reads::{window, question_of, picker_of}`, `Words`; `agent_may_answer`, `AskedBy` (`crates/core/src/agent.rs`);
  `Step`, `Expect`, `case_checks.rs`, `checklist.rs` (`crates/sandbox/src`); `Recorder`, `step_side`, `play_step`,
  `GUARD` (`crates/e2e/tests/it/sandboxes/run.rs`), `tool_of` (`run/agent.rs`), `tool_steps_of` (`agent/parity.rs`);
  `Composed::{case, engine, session, journal}` (`agent/support.rs`); `CORE_ONLY_STEPS` (`app/ui/e2e/sandbox-cases.ts`).

## Files

- `crates/control/src/words.rs`, `tools/reads.rs`, `tools.rs`, their tests;
  `fixtures/control/tools.json`.
- `crates/sandbox/src/{case_file.rs,case_checks.rs,checklist.rs}`, their tests.
- `fixtures/sandboxes/viewer.toml` (new), `fixtures/sandboxes/golden/viewer.{txt,json}` (new, made by the run).
- `crates/e2e/tests/it/sandboxes.rs`, `sandboxes/run.rs`, `sandboxes/run/{agent.rs,viewer.rs (new)}`, `agent/parity.rs`,
  `agent/viewer.rs` (new), `agent.rs` (the module's line).
- `app/ui/e2e/sandbox-cases.ts` and its test.
- `docs/architecture/README.md`, `docs/testing.md`, `docs/restrictions/privacy.md`.

## Produces

### What an agent reads

```rust
// words.rs; WindowRead gains, after `picker`:
    /// The full viewer; `null` while no file is shown.
    pub(crate) viewer: Option<ViewerRead>,
    /// The quick view; `null` while it is off.
    pub(crate) quick_view: Option<ViewerRead>,

/// A viewer as an agent reads it: what is shown and how, never what is in it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ViewerRead {
    pub(crate) name: String,
    pub(crate) mode: ViewerMode,
    pub(crate) modes: Vec<ViewerMode>,
    /// The viewer's notes, worded.
    pub(crate) notes: Vec<String>,
    /// Why nothing is shown, worded; `null` when something is.
    pub(crate) failed: Option<String>,
    /// The place among the folder's pictures, from 1, and their number; `null` for what is not browsed.
    pub(crate) at: Option<u32>,
    pub(crate) of: Option<u32>,
}

// tools/reads.rs
fn viewer_of(words: &Words, view: &ViewerView) -> ViewerRead;
```

On the wire: `"viewer": { "name", "mode", "modes", "notes", "failed", "at", "of" }`, `"quickView": …` the same.

`viewer_of` **matches `ViewerBody` by its kinds and takes nothing of a body but `Failed`'s reason**; it names every
variant, with no `_`, so a new kind of body is decided here. It leaves out `facts` (a link's target is a path the panel
may not show), `said`, `find`, the rows, the addresses of the channel and the viewer's id.

**The question of a link** is the one place where the file's words would leave by another door. 06/03 closed it: an
agent may only cancel it, and `question_of` leaves its `message` `null`. This step proves both over every tool that
words a question.

`list_commands` lists the exposed `Viewer` commands since 01/04; while no file is shown each is refused as
`unknown-viewer`. `read_window`'s description gains one sentence: "A shown file is told by its name, its mode and the
viewer's notes, never by its content." The tools stay seventeen; `tools.json` changes by that description.

### What a played command waits for

Made by the steps before, held here by the cases: `End::Viewed`, for `View`,
`Viewer { Rendered | Text | Hex | Info | Reload | Next | Previous | Back }`; `End::QuickViewed`, for `QuickView` when it
turned it on. Neither can be told from one event, since the worker may answer before the command returns: `finish` looks
at `engine.peek()` and receives the next event while the viewer's body is `Opening`, as `look_ends` of the runner does.
A viewer that went (`None`) ends the wait, `Failed` too. A disk that does not answer ends it by the guard, as every
other wait. `viewer-close` and `viewer-mark` end with `End::Nothing`.

### The step and what a case expects

```rust
// case_file.rs, Step
    /// Put the cursor on `name` and show it in the viewer (F3).
    View { panel: Side, name: String },

// Expect
    /// What the full viewer shows at the end.
    pub viewer: Option<ViewerExpected>,
    /// What the quick view shows at the end.
    pub quick_view: Option<ViewerExpected>,

/// A viewer at the end of a case.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ViewerExpected {
    /// Not there; only `true` says something, and then nothing else is given.
    pub closed: Option<bool>,
    pub name: Option<String>,
    /// `image`, `markdown`, `html`, `table`, `tree`, `text`, `hex` or `info`.
    pub mode: Option<String>,
    pub modes: Option<Vec<String>>,
    /// The keys of the notes after `core.viewer.note.`, in order.
    pub notes: Option<Vec<String>>,
    /// The key of the reason, whole.
    pub failed: Option<String>,
    pub at: Option<u32>,
    pub of: Option<u32>,
}
```

`case_checks.rs` refuses: `closed` beside another key, an expectation that says nothing, a word that is no mode. Every
other act is a `command` step (`viewer-text`, `quick-view` …), as today. The checklist: "Put the cursor on `<name>` in
the left panel and press F3." and, for what is expected, "The viewer shows `<name>` as Text."

`run/viewer.rs`: after the last step, before the composition is dropped, the recorder receives events until the snapshot
holds what is expected, at most `GUARD`; then writes one line,
`  viewer a.md mode=markdown modes=markdown,text,hex,info notes=none: ok`, and in failure what it is instead. That is
how the quick view's rest is waited for: no step sleeps.

**`viewer-changed` and `quick-view-changed` are in no golden.** How many come depends on how fast an index is read, and
their bodies hold tokens and content. `Recorder::saw` keeps the last of each and answers `false` for them. The runner
refuses a case whose report or answers hold `view://`.

Both drivers play it: `tool_of(View)` is `put_cursor`, then `run_command` `view`, two calls and one step of the report;
`tool_steps_of` counts it so. A `viewer-…` command that is not exposed is played by the user in the agent's run, as
`toggle-folders-first` is (`is_never_the_agents`).

On the screen: `view` joins `CORE_ONLY_STEPS`, and so does a case with an expectation of a viewer: the mock has no
viewer of its own, and each mode's screen has its specs.

### `fixtures/sandboxes/viewer.toml`

Folders `n1` … and `p1` …, files of a few lines, bytes by `hex`. A viewer writes nothing, so **every case ends "tree
unchanged"**, but the one that copies.

Negative:

| Case                                                  | Steps                             | Expected                                 |
| ----------------------------------------------------- | --------------------------------- | ---------------------------------------- |
| the parent row shows nothing                          | `cursor` `..`, `command view`     | refused `nothing-to-view`; closed        |
| a file without permission says so                     | `view` `locked.txt` (mode 0)      | `failed` `core.viewer.failed.permission` |
| a mode the file does not have changes nothing         | `view` `a.bin`, `viewer-rendered` | done; mode `hex`                         |
| an act of the viewer with none open is refused        | `viewer-text`                     | refused `unknown-viewer`                 |
| a CSV with an open quote is shown as text             | `view` `bad.csv`                  | mode `text`, its note                    |
| a JSON that does not read is shown as text            | `view` `bad.json`                 | mode `text`, its note                    |
| a page's scripts are never run                        | `view` `page.html`                | mode `html`, `scripts`                   |
| a document's pictures on the web are not loaded       | `view` `web.md`                   | mode `markdown`, `remote-images`         |
| the quick view does not follow a link                 | `cursor` the link, `quick-view`   | `quick-link`; mode `info`                |
| the quick view of an empty folder has nothing to show | `open` `empty`, `quick-view`      | `failed` `core.error.nothing-to-view`    |
| the quick view ends with a switch of the panels       | `quick-view`, `key` Tab           | quick view closed                        |
| Escape ends the quick view                            | `quick-view`, `key` Escape        | quick view closed                        |

Positive:

| Case                                                    | Steps                                                        | Expected                                             |
| ------------------------------------------------------- | ------------------------------------------------------------ | ---------------------------------------------------- |
| a text is shown as text                                 | `view` `a.txt`                                               | `text`; `text, hex, info`                            |
| a text in an old encoding is shown                      | `view` `old.txt` (`hex`)                                     | `text`                                               |
| each kind in its own mode (one case each)               | `view` `a.md`, `a.html`, `a.csv`, `a.json`, `a.xml`, `a.svg` | `markdown`, `html`, `table`, `tree`, `tree`, `image` |
| text, hex and info of one file                          | `view` `a.md`, `viewer-text`, `viewer-hex`, `viewer-info`    | `info`                                               |
| unknown bytes are shown as hex, a folder shows its info | `view` `a.bin`; `view` `n1` (two cases)                      | `hex`; `info`                                        |
| a link shows what it points to                          | `view` the link                                              | the target's mode, note `link`                       |
| through the pictures of a folder                        | `view` `1.svg`, `viewer-next` twice, `viewer-previous`       | `2.svg`, `at` 2, `of` 3                              |
| a picture marked is selected                            | `view` `1.svg`, `viewer-mark`, `viewer-close`, copy          | the copy of `1.svg` alone; closed                    |
| the viewer closes and the cursor is on the last picture | `view`, `viewer-next`, `viewer-close`, copy                  | `2.svg` copied                                       |
| the quick view follows the cursor                       | `quick-view`, `cursor` `b.txt`, `cursor` `c.md`              | quick view `c.md`, `markdown`                        |
| a copy under the quick view goes to the folder below it | `quick-view`, copy, `confirm`                                | the file in that folder                              |

The two pictures' cases with a copy and the last one are the ones that change the tree. The exact modes and keys are
those of the steps that made them: where one differs from this table, the table is wrong if the design agrees with the
code.

`TESTED` becomes twelve and `CORE_FEATURES` gains `viewer`, with its test `the_viewer_cases_hold`;
`READ_A_LOCKED_FOLDER`'s rule holds for `locked.txt` too (root reads it).

## Tests

`crates/e2e/tests/it/agent/viewer.rs`, over `Composed`, with the debug journal **on**. The canary is one made-up word
that stands in the first line, a cell, a heading, a key, a title, a comment and an address of files of five kinds, and
in no name. Negative:

- `no_word_of_a_shown_file_reaches_an_agent`: each file is viewed in each of its modes, in full and in the quick view;
  the user finds the word, and copies it (a fake `Desktop`). After each, the whole answer of `read_window`,
  `read_report`, `read_log`, `read_trace`, `wait_until` and of the act itself, and every refusal, are searched for the
  word.
- `no_word_of_a_shown_file_is_in_the_journal`: every file of `Composed::journal()`, then of the whole data folder.
- `no_error_and_no_debug_text_holds_a_word_of_a_shown_file`: the `Debug` and `Display` of every refusal of the run.
- `the_address_of_a_links_question_is_not_read` (the user's `Follow`; `message` null in every tool that words it), and
  `an_agent_may_not_open_a_link` (`answer` `confirm` refused; `cancel` taken).
- `a_viewer_command_not_exposed_is_refused` (each), `a_viewer_command_with_no_viewer_is_refused`.

The test proves itself: `the_canary_is_found_where_it_must_be` reads the word in `Engine::snapshot`'s `viewer` first, so
a file that was never shown cannot pass.

Positive: `an_agent_reads_what_is_shown`, `an_agent_goes_through_the_pictures`,
`the_exposed_viewer_commands_are_listed`, `a_played_view_ends_when_the_file_is_shown` (the content held by a gate).

`crates/control`: `viewer_of_takes_nothing_of_a_body`, one per kind of body, over views built by hand whose every text
is the canary but the name and the notes.
`crates/sandbox`: each refusal of `case_checks`, `view_is_read`, the checklist's two lines. `sandbox-cases.test.ts`: a
`view` step is core-only.

## Checks

- `cargo nextest run -p commander-control -p commander-sandbox`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read line by line, then without the variable **three times**: a
  golden that depends on the speed of the machine shows here
- `npx vitest run` on the changed test in `app/ui`; `npm run test:e2e:ui -- sandboxes.spec.ts`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`, `npm run lint`
- `rg -n 'view://' fixtures/sandboxes/golden`: nothing

## Docs

- `docs/architecture/README.md`: what `read_window` gives of the viewer.
- `docs/testing.md`: the step `view`, `expect.viewer` and `expect.quick-view`, why the events are in no golden, the
  canary.
- `docs/restrictions/privacy.md`, "The debug journal" and the agent's part: no content of a shown file, with the
  canary's test.

## Pre-flight

- `viewer_of` names every kind of body without a `_`, so a new kind does not compile until it is decided here.
- The notes hold no word of a file: each is a key of ours with a count, a limit, a line's number, or, for `note.link`,
  the link's name, which the panel shows already.
- The events of the viewer are in no golden, as their number depends on the machine; what is expected is waited for on
  the snapshot, by the guard and never by a sleep.
- The canary is looked for in the snapshot first, so a file never shown cannot pass.
- The tools stay seventeen; `NOT_EXPOSED` stays at 32.

## Commit

`test(e2e): the viewer's cases, played by an agent too, and no word of a file told`
