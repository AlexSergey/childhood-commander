# Testing

What every part is tested with, and the bars it must pass. Set up by plan
[001](./plans/001-repository-setup/readme.md), ported from the reference project's setup; this page grows with each
plan that adds tests.

Measured on 2026-12-21 at the end of plan [010](./plans/010-navigation/readme.md): 6134 Rust tests (298 of them in
`commander-e2e`), Rust line coverage 96.1 %; 1417 UI unit tests in 83 files, 98.0 % lines, 94.1 % branches, 97.9 %
functions, 98.1 % statements; 1134 Playwright tests in 2 browsers, 156 of them skipped (cases only the core plays); 139
tests of the repository scripts. At the last commit of plan [005](./plans/005-first-operations/readme.md): 1439 Rust
tests (40 of them in `commander-e2e`), Rust line coverage 96.1 %; 662 UI unit tests in 55 files, 99.2 % lines, 94.9 % branches,
100 % functions, 99.2 % statements; 344 Playwright tests (172 tests in each of 2 browsers); 93 tests of the repository
scripts. At the end of plan [006](./plans/006-dialogs/readme.md): 1035 Rust tests, 609 UI unit tests, 238 Playwright
tests, 85 tests of the scripts; at the end of plan [004](./plans/004-sandbox/readme.md): 817 Rust tests, 504 UI unit
tests, 158 Playwright tests, 85 tests of the scripts; at the end of plan
[008](./plans/008-depth-and-settings/readme.md): 625 Rust tests, 494 UI unit tests, 140 Playwright tests, 75 tests of
the scripts; at the end of plan [003](./plans/003-base-ui/readme.md): 603 Rust tests, 375 UI unit tests, 84 Playwright
tests, 75 tests of the scripts; at the end of plan [002](./plans/002-base-architecture/readme.md): 475 Rust tests, 178
UI unit tests, 24 Playwright tests, 74 tests of the scripts.

## Bars

- **Coverage ≥ 90 %**: lines in the Rust crates (`cargo llvm-cov`, `app/tauri/src/main.rs` and
  `crates/sandbox/src/main.rs` excluded); lines, branches, functions and statements in the UI (Vitest;
  `src/main.tsx`, `src/ipc/mock.ts`, `src/test/`, the tests and the generated files excluded). The pre-push hook and
  CI fail under it.
- **Negative cases first, then positive ones**, in separate blocks: what a function must refuse or leave alone (a path
  that climbs out of the root, a file before a folder, a core that does not answer) comes before what it must do.
- **Deterministic**: no wall clock, no network, no real home folder. Every test that touches files runs on a fixture
  tree in its own temporary folder; dates in UI tests are formatted in UTC (`TZ=UTC`); a failing seed proptest records
  (`*.proptest-regressions`) is committed with its test. When a clock, the Trash or an external command is needed, it
  is a port with a fake; the one exception is the sandbox cases, which run the case file's own `#!/bin/sh` scripts
  through `SystemPrograms`, inside the sandbox's `home` and behind `GuardedPrograms`.
- **Nothing is ever written or deleted outside a temporary folder** in a test. `clippy.toml` disallows the file
  system's delete functions and the home folder lookups everywhere, tests included.

## Kinds of tests

| Kind           | What it proves                                                | Rust core                               | UI                                         |
| -------------- | ------------------------------------------------------------- | --------------------------------------- | ------------------------------------------ |
| Unit           | one function or module                                        | `#[cfg(test)] mod tests`, cargo-nextest | Vitest + Testing Library + happy-dom       |
| Property-based | a rule holds for ANY valid input (the panel's order, for one); any bytes of a phone are read or refused (the fuzzing of `commander-mtp`) | proptest, inside the module's tests     | —                                          |
| Integration    | one crate through its public API, on fixture trees            | the crate's `tests/`                    | —                                          |
| Golden reports | a fixture tree gives exactly the expected report              | `crates/e2e` against `fixtures/golden/` | —                                          |
| IPC bindings   | the TypeScript types of the IPC match the Rust types          | `app/tauri/tests/bindings.rs` (ts-rs)   | —                                          |
| UI e2e         | the user flows of the interface, on a mocked core             | —                                       | Playwright on the Vite build, mocked IPC   |
| Visual         | the screens did not change unnoticed                          | —                                       | Playwright screenshots, ≤ 50 pixels differ |
| Sandbox cases  | every case of every case file holds on the real composition   | `crates/e2e/tests/it/sandboxes.rs`         | `app/ui/e2e/sandboxes.spec.ts`             |
| Parity         | an agent's session playing every case gives the same goldens  | `crates/e2e/tests/it/agent/parity.rs`      | —                                          |

The full app (WebView + Rust) cannot be driven by WebDriver on macOS (`tauri-driver` supports Linux and Windows only),
so the UI e2e run against the web build with the Tauri IPC mocked, and the core e2e cover the Rust side end to end.

## Where things live

- **Rust unit tests** sit next to the code: `#[cfg(test)] mod tests { mod negative {…} mod positive {…} }`.
  Integration tests go in each crate's `tests/`; their helpers in a `#[cfg(test)]` module, so Clippy treats them as
  test code (`unwrap`, `expect` and printing are allowed there).
  A crate's integration tests are one binary, `tests/it/main.rs`, with one module per file and the helpers in its
  `support` module: every file of `tests/` is otherwise its own binary, and linking each of them dominated the rebuild
  after an edit (about 7 s of 9 s for the engine). A new test file is a new module declared in `main.rs`. A crate with
  a single test file (`app/tauri`'s `bindings.rs` and `config.rs` are two with no shared helpers) gains nothing.
- **`crates/engine/tests/it/browsing.rs`** drives the engine through its public API on the fakes of the ports, and the
  shell's tests compose the app from a `Paths` of fixture folders: no test reaches the real home or data folder.
- **`app/ui/src/themes/modern/tokens/`** holds the modern kit's token-use test (`usage.test.ts`: no colour outside
  `primitive.css`, no component reading a primitive, no raw length but the 1 px hairline; every space a step of 4 px,
  `--space-N-5` read as the half step; the type scale and the durations pinned) and its contrast test
  (`contrast.test.ts`: every text pair at 4.5:1, every mark at 3:1, normal and under `prefers-contrast: more`); the
  colour arithmetic is `app/ui/src/test/contrast.ts`, which reads plain colours, angled, positioned and radial
  gradients and layered fills.
- **The CSS guard**, `app/ui/src/test/css-guard.test.ts`, reads every CSS file of `src/` and fails on what the Safari
  16 baseline lacks (`color-mix()`, nesting, `@property`, `@starting-style`, `linear()` easing, an unprefixed
  `backdrop-filter`) and on motion that lays the page out again or transitions `all`; its rules are
  `src/test/css-rules.ts`, the parsing `src/test/css.ts`. Container queries are allowed.
- **`fixtures/viewer/`** holds what the viewer is tested on, small files written by our own code or by hand:
  `pictures/` has one of each kind the window draws (the PNG with a clear quarter, the JPEG turned by its orientation).
  `encodings/` has a few lines in each encoding of `ENCODINGS`, `<name>.txt` in lower case, those of UTF-16 with their
  byte order mark; `each_fixture_is_read_in_its_encoding` (`crates/content/src/encodings.rs`) compares them with what
  the encoding writes, and `UPDATE_GOLDEN=1 cargo nextest run -p commander-content` writes them.
  `languages.json` is the golden of the names of the languages the core knows, written by hand: `the_list_is_the_golden`
  (`crates/content/src/language.rs`) compares it with `LANGUAGES`, and `highlighter.test.ts` that the UI has a parser
  for each name.
  `markdown/` has one file with every construct of a document and its golden, the document and its addresses as JSON:
  `every_construct_is_as_the_golden` (`crates/markdown/tests/it/golden.rs`), which also counts that each kind is there.
  `hostile.html`, `hostile-refresh.html` and `hostile-base.html` hold every way we know in which a page runs a script or
  asks for something, each line with its number (`s` a script, `n` a request by the markup, `l` a link, `w` a link that
  leaves its frame, `c` a request by CSS, `r` a refresh, `b` a base); `hostile.svg` is the file that four lines of
  `hostile.html` draw; `page.html` is an ordinary page. `<name>.safe.html` is what `make_safe` writes of each
  (`crates/html/tests/it/hostile.rs`). **A new way to run a script or to ask for something gets its number there
  first**, then its rule. `page-policy.txt` is the policy a page is sent with, byte for byte and without a line's end:
  `the_policy_of_a_page_is_the_fixture` (`app/tauri/src/view_channel/tests.rs`) holds it to the code, and the tests of
  the barriers read it.
  Neither the formatter nor a checkout rewrites their bytes (`.prettierignore`, `.gitattributes`).
- **The barriers of a page** (`app/ui/e2e/barriers.spec.ts`) are tested in both browsers over the hostile files, each
  with the other two taken out, and a control with none shows what the browser does then. The host page is the test's
  own; `http://view.test` stands for the channel and `http://outside.test` for the web, two hosts that exist nowhere:
  every request is answered by the test, and what no route sees would go to a proxy that is not there. Every element
  with a number as its id is pressed with the mouse, each in a fresh load. No wait is by the clock: after the presses
  the host page loads another frame twice, and what has not come by then is judged not to come. A new line of a hostile
  file is covered by itself; what it does in the control is added to the lists there.
- **`fixtures/sandboxes/`** holds the case files (`<feature>.toml`), their golden reports (`golden/<feature>.txt`)
  and the core's answers the UI plays (`golden/<feature>.json`), see "Sandboxes".
- **`fixtures/mtp/*.hex`** holds messages of the phones' file protocol as text: pairs of hexadecimal digits, `#` for a
  comment up to the line's end, the first line saying where the bytes come from (`# written from the specification` or
  `# recorded, cleaned`). `hex_fixture(name)` (`commander-testing`) reads one, `parse_hex(text)` any such text.
- **`fixtures/disks/*.toml`** holds what this system said of a disk, one file a disk, in the words of the reading probe
  of the disks ("Measurements"): the fields its kind is told by, and `kind`, the one expected. The label is written
  `DISK`, and no maker or model is in it. `every_recorded_description_has_its_kind` (`crates/macos/src/disks/probe.rs`)
  reads them.
- **No test a hook runs lists the Mac's disks**, nor mounts, unmounts or ejects one: `MacDisks::new` and the calls under
  it (`mounts`, `hear_disks` in `crates/macos/src/ffi/disks.rs`) are run by the probe and the app itself alone
  (`Host::system`, which only the setup calls); every other test has a `FakeDisks`, and the app's tests, the sandboxes'
  runner and the e2e cases compose `HostDisks::Simulated`. The acts of `MacDisks` (`crates/macos/src/disks/acts.rs`) are
  tested on what they would ask, never by asking. What is listed, the epochs and the joining of a mount with its
  description are pure rules with tests of their own (`disks/table.rs`); the thread, its watcher and its end are tested
  on a channel in place of the session (`MacDisks::hearing`, `disks/tests.rs`).
- **The connection an agent makes** is tested in `app/tauri/src/control/tests.rs`: each test binds its socket only in
  a `FixtureTree` of its own (a folder `c`, so the path stays under 103 bytes), never in the real temporary folder's
  `childhood-commander`; the owner's checks, which a test cannot meet without another user, are the pure
  `owner_check`, tested both ways. No test opens a port. The Help menu's switch (`AgentSwitch`) is tested there too,
  over an engine composed for a dry run in the same tree: off at every start, a refused place leaving the check off,
  a session served, Disconnect, the switch turned off and the quit. A folder in a parent others may write (a `1777`
  parent made in the tree) is refused and not made, and a run of `accept` errors ends the listening, the agent's
  connection shut before the check goes off; the errors are an iterator handed to `listen`, never the system's.
- **The bridge an agent starts** (`crates/control/src/bin/bridge.rs`) is tested in two places: the pure choices (the
  arguments, the socket's path, the relay's chunks) beside it, and the built binary in `crates/control/tests/bridge.rs`
  on listeners the test binds in a `FixtureTree`, each wait for its end by a channel's `recv_timeout`, the child killed
  when it does not come; no test touches the real temporary folder's socket. `scripts/build-bridge.test.ts` tests the
  triple and the target's name. An agent's configuration is a tool server started as a program: for the installed app
  `/Applications/Childhood Commander.app/Contents/MacOS/commander-control-bridge`, no argument; for a development
  build `<repository>/target/debug/commander-control-bridge --development`. An agent started with another `TMPDIR`
  than the app's finds no socket (and refuses a folder that is not its user's `0700` one, or one its parent does not
  vouch for, by the app's own rule `vouched_by_parent`); `--socket <path>` is the way round.
- **A check reads the debug journal** against what an act must have done: the user's switch turns it on
  (`Engine::set_debug_journal(true)` in a test, never a tool), the act runs, and the check reads the run's lines, by
  the agent's `read_trace` (`{ on, runs, run, lines, next }`, `run`, `from` and `limit` for a page) or from the file
  `<data folder>/journal/NNNNNN.jsonl` itself: the first line `begin` with its operation, the steps (`call`, `way`,
  `look`, `sync` with their result), the last `end` with its outcome. A step that must not have been taken is a line
  that is not there. `crates/e2e/tests/it/agent/trace.rs` reads a copy's run this way, on the app composed in sandbox
  mode with its own data folder; the engine's own tests read a `RecordingTrace` (`crates/engine/tests/it/journal.rs`).
- **No test a hook runs opens a USB device**, nor lists them: `NusbBus` (`crates/mtp/src/usb.rs`) is called by the app
  itself (`Host::system`, which only the setup calls) and by the probe, which is `#[ignore]`d ("Measurements"). The
  app's tests, the sandbox cases and the phones' end-to-end tests (`crates/e2e/tests/it/phones/`) compose it over a
  `FakeUsbBus` (`Usb::Simulated`) with rules that never wait and take the local time for UTC. The rules
  it follows (which interface is a phone's, which texts are its hub's, what a finished transfer means, the limit of a
  blocking call, the thread of the hot plug) are functions beside it with tests of their own.
- **The phones as zones** are tested through the public API in `crates/mtp/tests/it/`: `PhoneZones` with its threads on
  a `FakeUsbBus`. `Watched` (`support.rs`) keeps every list its watcher saw and waits for one on a channel, with a guard
  of 10 s that is never a timing assumption; its rules never wait, so a locked phone costs no time. What needs a session
  or an epoch is in `crates/mtp/src/zones/keeper/tests.rs`, where the test itself hears the wakes one after another.
  `folders.rs` lists a phone's folders through the zones' sources. An event is heard on a thread of its own: a test that
  needs one heard puts a card in after it and waits for the card's zone, as events come in order.
- **`crates/e2e/tests/it/phones/`** drives the composed app with phones in memory: `mod.rs` their zones and states,
  `browsing.rs` what is listed, sized and compared, `copy_from.rs` a copy into the sandbox: what an unplug, a silence, a
  replug and a file cut meanwhile leave, and every request of one file in order, `copy_to.rs` a copy to a phone that
  renames and to one that cannot: what each stop leaves there, the requests of a Replace as a whole list, two phones,
  and that the app on the Mac's own bus sends a phone nothing that changes it, `in_place.rs` the delete, a rename, a new
  folder, a new file and a saved list: what is asked right before each `DeleteObject`, and what is never sent,
  `moves.rs` the moves between the Mac and a phone and between two phones, `moves/within.rs` those within one storage,
  `moves/by_a_copy.rs` what a phone copies within itself, a copy under a new name and a move into a new folder.
  `file_calls` (`support.rs`) gives what came without the questions about the storages, which the thread of the phones
  asks at any time. In `browsing.rs` the phone holds the very path of the sandbox's home, so a path taken for the Mac's
  would be seen.
- **The table of every request** (`at_every_request`, `phones/moves.rs`) is the last word on losing a file. One whole
  move is made and its requests counted by operation; then it is made anew, on fresh phones, for each of them and each
  of an unplug, a silence and a refusal there (a refused item skipped, and tried again), of the bytes also an unplug in
  their middle. After each the file's bytes are looked for on both sides: whole somewhere, under a name that the panel
  or the report shows, and the item counted only when it was moved. A cue that never happens fails the test. The
  requests about the storages are in it only up to the first change of the phone, as another thread asks them too from
  then on.
- **The second table of every request** (`phones/moves/replacement.rs`) is the same for a Replace within one phone: by a
  copy, by the phone's own move and by a move that is a copy, on a phone that renames and on one that deletes the old
  one first; then once more with the source, and with the old one, an entry without its file, as each kind of phone
  answers for it. The other file is the only copy then, and has to be whole after every run. Any file that is whole like
  neither has to be named in the report. Each fault has to happen, up to the last request that changes something or
  reads a file; after it come the last looks of the run and the lists of the panels, where one may wait in vain.
- **The table of every call** (`crates/operations/tests/it/zones/move_within/sweep.rs`) is the same for a move within a
  zone, on a zone in memory: each way to move and each answer to a conflict, on a zone that renames and on one that does
  not, also where it has to copy within itself, for such a copy, and for a move into a new folder, with each call
  refused, unanswered, unplugged, only said, or done in the list or on the disk alone.
- **Property tests**: `crates/core/src/entry.rs` holds that `sort_for_panel` gives the same order whatever the input
  order (proptest); `crates/core/src/order/tests.rs` holds that different names have different keys and that numbers
  sort as numbers; `crates/mtp/src/codec.rs` and `container.rs` hold that what is written is read back and that any
  bytes are read or refused; `crates/content/src/json/tests.rs` holds that a text is a tree exactly when the parser of
  our own data takes it, and that any value is read as that parser reads it. `crates/content/src/xml/tests.rs` puts any
  text of XML's marks through the second reader: a tree or a refusal, and every node of a tree can be read.
  `crates/mtp/src/fuzz.rs` puts any bytes, and every fixture of `fixtures/mtp/` and two bare values with bits flipped,
  ends cut, parts repeated or bytes raised, through every decoder of the crate: no panic, and no more memory kept than
  the bytes given allow; a decoder that refused every one of them unchanged would fail too.
- **A text of 2 GB is computed, never written**: `Computed` (`crates/content/src/bytes.rs`) gives each byte by its place
  and counts what is read, so the tests of the viewer's rows and index hold how little of a large file they read. The
  properties of the rows (`crates/content/src/rows/tests.rs`) run over texts of every encoding and over any bytes, and
  compare them with the whole file decoded at once.
- **Measurements** are `#[ignore]`d tests, run by hand in release and never by a hook; they print times on 100 000
  generated entries and assert none: `measures_the_order_of_100_000_names` (`crates/core/src/order/tests.rs`, sorting by
  name) and `measures_the_lock_of_a_100_000_row_sort` (`crates/engine/src/panels/sort_tests.rs`, `Panel::listed` and
  `arrange`, which run under the engine's lock). `cargo nextest run --release -p commander-engine --run-ignored only
  --no-capture measures`; the numbers are in plan [007/01](./plans/007-sorting-tabs/01-the-order/readme.md)'s
  conclusions. The cost of the debug journal while it is off is `measures_a_copy_of_1000_files_with_the_journal_off`
  (`crates/operations/tests/it/measure.rs`): 1 000 files of 4 KiB copied within one temporary APFS folder by the
  executor with `NullTrace`, three rounds, printed and asserted nothing: `cargo nextest run --release -p
  commander-operations --run-ignored only --no-capture measures_a_copy_of_1000_files`; its numbers before and after the
  journal's steps are in plan [029/05](./plans/029-agent-control/05-the-debug-journal/readme.md)'s conclusions. They
  were taken on a loaded Mac; a run on a quiet one waits in [`deferred/`](./deferred/journal-cost-on-a-quiet-mac.md).
- **The slow kinds of a page**, `crates/html/tests/it/measured.rs`, are `#[ignore]`d and run by hand, in release, when
  `html5ever` is updated: `cargo nextest run --release -p commander-html --run-ignored only --no-capture`. Each kind is
  a page of up to 16 MiB and a test of its own, which fails when `make_safe` takes over 2 s, as nothing can stop it; the
  names made to stand in one list of the parser's table have 4 s.
- **The long fuzzing** of the phones' decoders, `ten_million_cases_end_without_a_panic` (`crates/mtp/src/fuzz.rs`), is
  `#[ignore]`d too and run by hand, in release; it opens no device and takes about 12 s: `cargo nextest run --release -p
  commander-mtp --run-ignored only ten_million`. The session has its own, `a_million_cases_end_the_turn_without_a_panic`
  (`crates/mtp/src/session/fuzz.rs`): any answers on a scripted link, and every turn ends. Both at once: `cargo nextest
  run --release -p commander-mtp --run-ignored only -E 'test(fuzz)'`, whose filter never matches a probe.
- **The listing of a phone**, `measures_the_listing_of_10_000_objects` (`crates/mtp/tests/it/folders.rs`), is a
  measurement of our own cost per object on the fake phone, without the cable: `cargo nextest run --release -p
  commander-mtp --run-ignored only --no-capture measures`; the numbers are in plan
  [023/03](./plans/023-android-devices/03-phones-as-zones/readme.md)'s conclusions.
- **The reading probe** is a measurement too, on the one phone plugged in: `reads_the_phone`
  (`crates/mtp/src/probe.rs`). It sends only operations that read, and prints numbers and fixed words, no text of the
  phone. Without its word `COMMANDER_PROBE=read` and a moment it stops and opens nothing: `COMMANDER_PROBE=read
  COMMANDER_PROBE_MOMENT=unlocked cargo nextest run --release -p commander-mtp --run-ignored only --no-capture -E
  'test(=probe::reads_the_phone)'`. The moments, and what the person does before each: plan
  [023/01/02](./plans/023-android-devices/01-on-the-phones/02-the-reading-probe.md); the numbers are in plan
  [023/01](./plans/023-android-devices/01-on-the-phones/readme.md)'s conclusions, the first phone's alone. With
  `COMMANDER_PROBE_FOLDER` it lists a folder by its path from the storage's root, else the one with the most entries.
- **The writing probe** writes to the phone plugged in: `writes_in_its_own_folder` (`crates/mtp/src/probe.rs`, the runs
  in `probe/writing.rs`). It needs the user's go-ahead **each time**, an empty folder the user made at the root of the
  phone's storage, and exists only in a release build. It makes one folder of its own in it, changes and deletes only
  what it made there (`probe/fence.rs`, tested in every build), and says at the end what is left. Without its three
  words `COMMANDER_PROBE=write`, `COMMANDER_PROBE_FOLDER` and `COMMANDER_PROBE_PART` it stops and opens nothing:
  `COMMANDER_PROBE=write COMMANDER_PROBE_FOLDER=<name> COMMANDER_PROBE_PART=basics cargo nextest run --release -p
  commander-mtp --run-ignored only --no-capture -E 'test(=probe::writes_in_its_own_folder)'`. The parts, and what the
  person does in each: plan
  [023/01/03](./plans/023-android-devices/01-on-the-phones/03-the-writing-probe.md); every part ran on the first phone,
  over USB 2.0, and the numbers are in plan
  [023/01](./plans/023-android-devices/01-on-the-phones/readme.md)'s conclusions, that phone's alone. `basics` may leave
  its folder where another case of a name replaced a file: the last line says so, and the person deletes it on the
  phone. Its own tests, on an invented phone, run by hand too: `cargo nextest run --release -p commander-mtp`. What the
  phone said of the probe's objects is kept as `fixtures/mtp/recorded-*.hex`, its dates replaced.
- **The reading probe of the disks**, `reads_the_disks` (`crates/macos/src/disks/probe.rs`), prints what macOS says of
  this Mac's disks and changes nothing: for each mount and each disk not mounted one line of fixed words and numbers,
  never a name, a server, a maker or a model. Without its word it stops and reads nothing. `COMMANDER_DISKS_PROBE=now`
  reads once; `COMMANDER_DISKS_PROBE=watch` then says what comes and goes, until the list changed four times or 60 s
  passed in silence: `COMMANDER_DISKS_PROBE=now cargo nextest run -p commander-macos --run-ignored only --no-capture -E
  'test(=disks::probe::reads_the_disks)'`. The answers are in the design of plan
  [022](./plans/022-volumes/00-design.md), "Measured first".
- **The writing probe of the disks**, `asks_a_disk` (`crates/operations/src/volume_probe.rs`, a release build's), asks
  the file system of a folder what it does with the renames, the inodes, the marks, the `._` files and the syncs, one
  line an answer of fixed words and numbers, then times the syncs of 1000 small files. It asserts no answer. Without
  its word `COMMANDER_VOLUME_PROBE=<folder>` it stops and touches nothing. The folder has to be absolute, no link,
  empty and on another disk than `/`, the temporary folder and the repository (`volume_probe/fence.rs`, tested in every
  build). It makes one folder of its own in it, removes only what it made, through the single deletion point, and its
  last line says what is left: anything but `left: 0` fails. It runs on images made for it; **on a real disk only with
  the user's word each time**. An image is attached out of sight at a folder of one's own, so `/Volumes` is not touched
  (`-fs` is `MS-DOS FAT32`, `ExFAT`, `Journaled HFS+` or `APFS`; `I` an absolute path without a link on the way, so
  `/private/tmp`, not `/tmp`), and detached by name, never by force:

  ```sh
  hdiutil create -size 200m -fs ExFAT -volname PROBE "$I/disk.dmg"
  mkdir "$I/disk" && hdiutil attach -nobrowse -mountpoint "$I/disk" "$I/disk.dmg" && mkdir "$I/disk/ours"
  COMMANDER_VOLUME_PROBE="$I/disk/ours" cargo nextest run --release -p commander-operations --run-ignored only \
    --no-capture -E 'test(=volume_probe::asks_a_disk)'
  hdiutil detach "$I/disk"
  ```

  A run that is broken off says no `left:` and leaves `commander-probe-<number>` in the folder, and the next one refuses
  it: delete that folder by hand, or throw the image away. The line before the last counts the questions that an error
  cut short; look at it, as it fails nothing.

  It asks FAT for no swap (`may_swap`, `volume_probe/fence.rs`) and says so: there a refused one makes the next one of
  the same name hang in the kernel, and no signal ends such a process.

  The answers are in the design of plan [022](./plans/022-volumes/00-design.md), "Measured first". The tests of its own
  folder run by hand too: `cargo nextest run --release -p commander-operations volume_probe`.
- **Disk images by hand**: whole runs of both executors on images of FAT32, exFAT and HFS+ (a Replace, a group, a move
  within the volume, a lone `._x`), an eject, an unmount and a mount through `MacDisks` on an image of FAT32, were run
  by hand during plan 022, one at a time, each image new, attached with `-mountpoint` at a folder of the run's own and
  detached and removed at its end; their results are in that plan's conclusions. No test of the repository attaches an
  image, and none is run by a hook.
- **What no hook and no CI run starts**, all `#[ignore]`d, by hand: the reading probe of the disks, which alone lists
  them; and in release the two probes, which alone open a real phone; the two long runs of the fuzzing; the three
  measurements (the order of names, the lock of a sort, the listing of a phone); and the writing probe of the disks,
  which alone writes outside the temporary folder. The two writing probes and the tests of their own ground are
  compiled only in a release build, so no hook builds them either: after a change run `cargo clippy --release -p
  commander-operations --all-targets --locked -- -D warnings`, or the same for `commander-mtp`.
- **`crates/testing`** (`commander-testing`) — shared test helpers, a dev dependency only:
  - `FixtureTree::build(&[Node::Folder("a"), Node::File("a/b.bin", size)])` builds a tree in a new temporary folder,
    removed when dropped. A file is written sparse, so a large size costs no disk. A path must be relative and made of
    plain names; one that is absolute, empty or climbs out of the root is refused.
  - `TreeSnapshot::take(root)` — a tree as it is on disk (each entry's kind, size, mode, modification time, link
    target and, up to 64 KiB, its bytes), never following a link, an unreadable folder recorded as such; `diff` names
    each path that differs, `+`, `-` or `~` first.
  - `tree_report(root)` — a deterministic plain-text listing of a tree, one line per entry (`folder <path>/`,
    `file <path> <size>`, `link <path>`), each folder's entries in the panel's order; links are listed, never
    followed.
  - `FakeClock::at(secs)` — a `Clock` that moves only on `set` and `advance`; `Gate` — opens a held fake, which
    also wakes on a cancel; `wait_until_reached()` waits for the fake to come to it, `wait_until_left()` for it
    to stop waiting (behind a closed gate only a cancel does that).
  - `FakeDesktop` — a `Desktop` that records each text it was given (`copied()`); `failing()` refuses, `held()` waits at
    a `Gate`. The user's clipboard is touched by no test: the one test over `NSPasteboard`
    (`crates/macos/src/desktop.rs`) has a pasteboard of its own with a unique name, released at its end, and in the
    browser tests `mockCore`, which opens every page, keeps the browser from acting on `⌘C`, `⌘X` and `⌘V`
    (`app/ui/e2e/clipboard-guard.ts`); the page is not told, so `defaultPrevented` says what the page did.
  - `FakeFolderSource::new(root, &nodes)` — an in-memory `FolderSource` built from the same `Node`s (pages, links,
    capabilities, `held()`, `disappear()`, `remove(path)`, a count of listings); `is_folder` answers from its tree, a
    link as no folder, nothing there as `NotFound`.
  - `FakeZones` and `startup_disk(root, name)` — an in-memory `Zones` that calls its watcher on `add`, `remove` and
    `set_state(key, state)`, which makes a volume stop answering for the engine's tests, with no limit in play;
    `looks()` are the zones whose space was asked for (`look_again`), in order; `with_files(key, files)` and `set_files`
    give a zone its `ZoneFiles`, without a call. Its acts do what macOS would and call the watcher (an eject takes every
    zone of the volume's `device`, an unmount its zone alone); `refuse_acts(key, error)`, `hold_acts()` (a gate, or the
    act's token: `Cancelled`) and `acts()` drive and record them.
  - `FakeDisks`, `disk(root, label, kind)` and `startup_volume(root, label)` — a `Disks` in memory: `with(disk)` without
    a call, `plug`, `unplug` and `remount(id)` (the same path, another epoch) call the watcher, with no lock held. An
    act that succeeds does to the list what macOS would and calls the watcher before it returns: an eject takes every
    volume of the device, an unmount sets `root` to `None`, a mount gives back the path it had with the next epoch (one
    that never had a path is `Unsupported`, an id not listed `Gone`). `refusing(act, error)` answers the next such act
    with `error` once and changes nothing; `held(act)` gives a `Gate` at which every such act waits, or until its token
    is set (`Cancelled`); `acts()` are the acts asked, in order, the refused ones too; `assert_kept` fails a test whose
    refusal was never asked for. `disk` makes the id and the device from the label, so a test with two volumes of one
    label gives them ids of their own. Its `uuid` is `None` until the test sets one, as a volume's in `FakeZones` is.
  - `FakeSpace` — a `SpaceProbe` by prefix: `with(prefix, space)`, the longest prefix wins, no space outside every one.
    `set(prefix, space)` changes it later (`None`: it cannot be read); `held(prefix)` gives a `Gate` at which every
    answer under the prefix waits, for a volume that hangs.
  - `MemoryZoneFiles::new(&[(path, bytes)])` — a `ZoneFiles` in memory, by absolute paths in the zone, for the tests of
    the operations. It stands in for a phone, so what it lists and what lies on its disk (`files()`) are two things, and
    it refuses what a zone must refuse (`Changed`, `Exists`, `NotEmpty`).
    - The zone: `with_facts` (at first it places by `Rename`, neither moves nor copies within), `with_node`,
      `ignoring_case`, `dropping_dates`, `held()` (every `open` waits on a gate or its token), and what phones show:
      `with_second_entry`, `with_twin`, `with_leftover` and `with_leftover_acts` (an entry without its file).
    - Failures on cue, by the kind of the call and its number from 1: `failing` (the next one), `losing_the_answer` (the
      act is done and nobody knows), `unplugged_at`, `changing_the_list_alone` (the file stays at its old path, listed
      nowhere, and what lands there replaces it in silence), `stopping_after` (a write, and what it leaves),
      `adding_before` (an app on the phone), `watching` (a closure of the test, with no lock held). Inside a closure:
      `add_second_entry`, `add_twin`, `lose_file`, `replug`.
    - What a test reads: `calls()`, `acts()` (only those that change something, refused ones too), `reads()`, `files()`.
    - **Every test with a cue ends with `assert_kept()`**: it fails for a cue that never happened or changed nothing,
      and for what can not be on a zone. `forget_cues()` says that it is meant; the drop of the zone is a net alone.
  - `remove_item`, `rename_item`, `move_item`, `swap_items` (`zone_acts.rs`) — the tests' own way to the four calls of a
    `ZoneFiles` that Clippy bans outside the single deletion point.
  - **The two sides of a run keep one contract**: the table of `crates/operations/src/zones/contract.rs` runs the same
    acts, through the deletion point and the port, on `DiskFiles` over a test sandbox and on `MemoryZoneFiles`, and
    compares what each call answered (never an id) and the two trees at the end. A rule of `ZoneFiles` that both sides
    keep gets its row there.
  - **The operations between zones have three layers**, as `commander-operations` may not depend on `commander-mtp`:
    over `MemoryZoneFiles` and a sandbox on the disk, the executor's order of acts, every failure, cancel and unplug
    (the reach and the deletion point in `crates/operations/src`, the runs in its `tests/it/zones/`); over `FakePhone`
    alone, the requests of one act and the check right before it (`crates/mtp`); and the executor on `FakePhone`s, the
    whole order on the wire (`crates/e2e`). Why there are three: plan
    [023/04](./plans/023-android-devices/04-files-between-zones/readme.md), "Where each thing is tested".
  - **`crates/operations/tests/it/zones/`**: `plan.rs` what is refused or asked before anything is written, `copy.rs`
    the acts of a file and what each stop leaves, `conflict.rs` a name that is taken, `to_phone.rs`, `replace.rs` and
    `delete_first.rs` a zone in memory as the destination, which renames or cannot, `names_in_doubt.rs` and
    `doubled_folder.rs` the names and the folders that nothing is written to, `move_across.rs` the moves between two
    devices, `move_within.rs` and `copy_within.rs` those that stay in one, two storages of one phone (`storages.rs`)
    among them, `delete.rs`, `make.rs`, `rename.rs`, `copy_as.rs`, `to_new_folder.rs`, `write_text.rs`, `dry_run.rs`,
    and **`parity.rs`**:
    a table of copies on the disk, each run by the disk's executor and by the one of the zones. A row states how the
    disk's ends it, with its report, and gives as many answers as there are questions; one that is refused or left over
    fails the row. The ends, the last progress, the questions and the trees (bytes, dates, permissions, locks) are then
    compared fact by fact (`parity/facts.rs`) and have to be the same. What differs by design is the list at the head of
    the file, and the row of each that can be shown states every fact that is not the same: a change of either executor
    that moves them further apart, or together, fails there. A new answer or a new line gets its row.
  - `FakeTrash` — a `Trash` that touches no file: it records each item it takes (`trashed()`, in order) and answers
    `/fake-trash/<file name>`; `unavailable_for(items, detail)` makes those items answer `Unavailable` unrecorded.
  - `FakeVolumes`, `apfs_volume(device)`, `fat_volume(device)` and `exfat_volume(device)` — a `Volumes` that answers the
    `VolumeFacts` a test names for a path prefix (`with(prefix, facts)`, the longest prefix wins, `Unreadable` outside
    every prefix), and another volume mounted only at the folders `mounted(folder)` names, whatever the devices it is
    given; `now_on(prefix, device)`, during a run, puts every path under `prefix` on `device` from then on (its disk
    went, or another one came), by the same longest-prefix rule; `apfs_volume` is an ordinary APFS folder (writable,
    clones, a Trash, 1 TiB free, 255 bytes, 56 file size bits as a real disk reports, keeps everything to the second, no
    `._` files); `fat_volume` and `exfat_volume` are FAT32 and exFAT as they were measured: no clone, no Trash, no
    permissions, `._` files, 255 UTF-16 units, FAT 32 file size bits and dates to two seconds. The executor's whole runs
    on a disk (`executor/test_disk.rs`) take the facts of `dst` from one of them (`Disk::far`), and their copier keeps
    what those facts say: without permissions every copy is `0700`, a file's date is rounded down to the step;
    `Disk::mounted` names the folders below `home` at which another volume is mounted, and `Disk::volumes` hands the
    volumes over to a test that changes them during the run (`Disk::run_on`).
  - `FakeCopier::new(inner)` — a `Copier` that wraps another (tests pass `Arc::new(DiskCopier)`) and records every
    call (`calls()`, `CopierCall` by its first path); `losing(metadata)` drops a kind from `copy_metadata`'s `keep`
    (`Flags`: `copy_flags` does nothing), `corrupting_byte(offset)` inverts a byte of the copied data,
    `failing_at(bytes, error)` writes the first bytes itself and answers the error, `no_clones()` refuses to clone,
    `owned_by(path, uid)` answers a foreign owner for that path.
  - `FakePrograms` — a `Programs` that starts nothing: it records each invocation (`invocations()`) and answers
    code 0, or the end or error given to `answering(end)`; `held()` makes each run wait on a `Gate`, `panicking()`
    makes it panic after it is recorded (a broken adapter).
  - `FixedKeyboard::new(keys)` — a `KeyboardSettings` that answers the function keys the test set (`set(keys)`).
  - `MemorySelectionList` — a `SelectionList` in memory: it keeps the paths of each write (`writes()`, `current()`,
    empty after a `clear`) and answers `MEMORY_SELECTION_LIST`; `failing(error)` refuses every write.
  - `MemoryNavigation` — a `NavigationStore` in memory, the session and the favourites apart: `with_session(session)`
    and `with_favourites(list)` answer the load until the first save, `answering(error)` and
    `answering_favourites(error)` fail it, `failing(error)` and `failing_favourites(error)` refuse every save;
    `sessions()` and `favourites_saves()` are what was saved, in order.
  - `MemorySettingsStore` — a `SettingsStore` in memory: `new()`, `with(settings)`, `failing_load(error)`,
    `failing_save(error)`, and `saved()` for every successful save.
  - `RecordingTrace::new(on)` — a `Trace` and a `Journal` in memory (`crates/testing/src/recording_trace.rs`): off, it
    begins no run; on, it keeps every run begun (`runs()`: its kind, its items and its end) and every step (`steps()`,
    in order, with its run). The executor's whole runs on a disk write to it by `Disk::tracing`
    (`crates/operations/src/executor/traced.rs`); every other test of the executors has `NullTrace`.
  - `FakeUsbBus` and `FakePhone` — phones in memory that answer the phones' file protocol on the wire, behind the core's
    `UsbBus`, `UsbLink` and `UsbEvents`. They have an encoder and a rule of equal names of their own, never the
    client's, so a mistake of ours is not repeated in the double.
    - The bus: `with(&phone)`, `plug`, `unplug`, `replug` (every handle moves on by one at each plug after the first,
      so an old one means another file), `unlock`, `allow_access`, `hold` and `let_go` (busy), `watch`, `opened`.
    - The phone: `FakePhone::new(name).with_storage(name, free, total, &nodes)` keeps what the specification promises; a
      test makes it harder with `without(Ability)`, `dropping_dates`, `ignoring_case` (another case of a name replaces
      the file there in silence), `with_leftover` and `with_leftover_acts` (an entry without its file),
      `with_second_entry`, `with_twin`, `with_raw_name`, `in_time_zone`, `splitting_headers`, `without_empty_packets`,
      `with_packet`, `with_serial`, `with_zeros` (a file past 4 GiB), `without_change_events`, `locked`, `charging`,
      `showing_storages_late`, `leaving_as_failed`, `with_read_only`, `giving_at_most` (a block in smaller parts),
      `joining_events`, `staying_in_the_middle` (after a link dropped in a transaction it takes no command until a
      cancel or an unplug); `like_the_first` is all that the first phone was seen to do. A file a `Node` made costs no
      memory: its byte at `offset` is `phone_byte(phone, handle, offset)`, another one for another file, phone or
      offset, so a copy of the wrong file or block is seen.
    - The harder answer where nobody measured: the announced size binds a send, an announcement without its send
      leaves an entry without a file, and every plug after the first moves the handles on.
    - Failures on cue: `fail(Fault)` and `fail_at(nth, Fault)` with `UnplugAfter`, `Silent`, `Refuse`, `Malformed`,
      `Ends`, `TrailingBytes`, `PutsElsewhere`, `KeepsPartial` and `NoCancel`. In the middle of a run:
      `when(operation, nth, act)` (the act is given the phone), `hold_at` (a `Gate`), `cancel_at`, `slow_at`, and an
      app on the phone by `add_on_phone`, `remove_on_phone`, `rename_on_phone`, `move_on_phone`, `rewrite_on_phone`, a
      card by `put_card_in` and `take_card_out`, its events late, never or failing by `hold_events`, `without_events`
      and `fail_events`.
    - **No time passes**: a `receive` with nothing to give is `TimedOut` at once, whatever its limit. Only
      `UsbEvents::next` and a held `Gate` wait; an unplug ends both, the drop of the link the first, and the test's
      letting go of its gate the second.
    - **Every test on the fake ends with `assert_kept()`**, in its own thread. It fails the test and names the reason:
      a cue that never happened or changed nothing (`unused_cues()`; such a test would prove nothing), and what a client
      did that the protocol forbids or a test asked for that can not be (`broken_rules()`). `forget_cues()` and
      `forget_broken_rules()` say that it is meant. The drop of the phone's last clone asks for the cues too, as a net
      alone: it may come in a worker whose panic is caught, or never.
    - `calls()`, `objects(storage)`, `content(path)` (all the bytes) and `holds(path, length, byte)` (a file of any
      size) are what else a test reads.
  - `RecordingOperations` — an `Operations` and a `ZoneOperations` that records what it runs (`places()`: the zones of
    each run it got as the latter) and answers by script (a result, progress steps, `held()`); `asking(questions)` asks
    them through the port after its progress steps and before its gate (the first one unanswered ends the run
    `Cancelled`), and `replies()` returns what they got.
  - `ScriptedQuestions` — a `Questions` that answers by script, each answer checked as the engine checks it, and
    records what was asked (`questions()`, `refused()`).
  - `ModuleHarness::new(&module, source, folder)` — runs a module's action on a fake folder (`cursor`, `select`,
    `setting`, `clock`, `answering(replies)`, then `run(name)`); `HarnessRun::report()` is a stable text of the
    outcomes for golden tests. The action's questions get the `ScriptedReply`s given to `answering`, in order (without
    them every question is `Cancelled`), and `HarnessRun.questions` holds every question it asked.
    `check_module(&module)` asserts the module contract (it calls the core's `ModuleDescriptor::check_texts`, the one
    the registry calls, and adds unused English keys and no actions); `run` itself refuses outcomes the engine would
    refuse (a text outside the module's namespace, a panel sent outside the source's root), by the core's
    `foreign_texts` and `is_inside`, the same functions the engine calls; `run_unchecked` skips that. A listing that
    fails (`.listing_fails(error)`) or a cancelled run (`.cancelled()`) comes back as an `Ok` run whose `result` is
    the module's error.
- **A disk that renames otherwise** (`Renames::Plain`, `crates/operations/src/deletion/plain.rs`, in the tests alone):
  the system's calls on a temporary folder, each done by the functions of the deletion point. `Plain::another_inode()`
  gives an empty file that was renamed another inode, as FAT and exFAT do; `Plain::as_the_mac()` passes each call on.
  `Plain::fat()` does that too and has neither the exclusive rename (`ENOTSUP`, but `EEXIST` when the name is taken) nor
  the swap, and calls itself `msdos`; `Plain::named(file_system)` is another one without the two, `Plain::hfs()` one
  without the swap alone, `Plain::ntfs()` NTFS through a driver that writes as it was measured: without the two, every
  inode kept, a change of case answered done and not taken, and the lock set and not kept; `refusing(errno)` one that
  answers another error, `refusing_swap(errno)` one that refuses the swap alone so, and `untold(errno)` one whose file
  system nobody can tell. `before(nth, act)` and `after(nth, act)` act right beside the nth call of a run, as another
  program would: the exclusive rename, the swap, the change of case, the empty file that takes a name and the plain
  rename onto it count as one each.
  `denying(nth)` does that call and answers an error; `failing(nth, errno)` and `failing_once_done(nth, errno)` are for
  the nth rename onto a free name, by whichever way it goes, not done and done; `gone_from(nth)` answers nothing from
  the nth call on, no look of the deletion point either, and `gone_once_done(nth)` does that call still; `no_removal()`
  refuses the clean-up of our empty file, and `removing_once_done()` does it and answers an error. `calls()` lists
  what was asked, in order, refused or not, as an act for a call that never came proves nothing. `executor/test_disk.rs`
  has the disk of the executor's whole runs (`Disk`, `Ran`): a sandbox of two volumes, each sync seen and answered, and
  `renaming(renames)`. `executor/copy/settle/tests.rs` and `executor/other_disks.rs` use it: the second holds what a run
  does on such a disk and what may come between a look and a rename, its `fat.rs` whole runs without the two calls, its
  `ntfs.rs` those on NTFS through a driver that writes, its `existing.rs` the item that was there, renamed by a call
  that answers an error, and its `replace.rs` those of a Replace by three renames on FAT, on HFS+ and on NTFS.
  `deletion/tests/by_case.rs` has the change of case a disk did not take. `deletion/tests/by_renames.rs` has a test for
  each line of the table of
  that Replace ("Overwrite is asked, never assumed" in `restrictions/deletion-safety.md`); after each stop it reads the
  whole tree. The other executor has the same double by `ZoneExecutor::renaming` and `DiskFiles::renaming`.
- **`crates/operations/tests/it/`** — the executor's integration tests on the crate's public API: `make.rs`,
  `delete.rs`, `copy_plan.rs`, `copy.rs`, `conflict.rs`, `transfer.rs` and `rename.rs`, each on a sandbox in a fixture
  tree (`support/mod.rs`: `sandbox`, the executor composed with `FakeTrash`, `FakeCopier` over `DiskCopier` and
  `FakeVolumes` by `fakes`, `run` with a recording sink, `run_cancelling` that cancels at the first progress a test
  names, and `Meanwhile`, a `Questions` that changes the tree when a given question is asked, then answers by
  script; `copying/mod.rs` for the copy's tests). They prove what a case file cannot make: a cancel inside a file or
  the verify, an item added between the confirmation and the act, a source changed meanwhile, a foreign owner; every
  copy and cross-volume move ends by checking that no `.ccpart-` name is left.
- **A test that runs only in a release build**: `the_release_composition_uses_the_mac_trash`
  (`app/tauri/src/compose/trash.rs`, `#[cfg(not(debug_assertions))]`) checks that the release mode composes
  `MacTrash`; it calls no Trash. `npm test` and `npm run pre-push` build in debug and skip it; it runs with
  `cargo nextest run -p commander-app --release`.
- **`crates/e2e`** (`commander-e2e`) — the core's end-to-end and golden tests, a crate with tests only.
  `tests/it/smoke.rs` proves the harness: a fixture tree is built and its report matches `fixtures/golden/smoke.txt`.
  `tests/it/selection.rs` sizes folders and opens the breakdown on real trees: a hard link counted twice, a link never
  followed, an unreadable folder making the size partial, the breakdown's lines largest first, in and back.
  `tests/it/demo.rs` runs the engine with the demo module on the real local folder source over a fixture tree: the
  events from the user's first command on (the cursor, `demo.peek`, `close_view`) are written one per line, entries by
  name, and compared with `fixtures/golden/demo-peek.txt` and `demo-peek-file.txt`. `tests/it/settings.rs` runs the real
  settings file in a temporary data folder: it survives a restart, a newer file stays byte for byte.
  `tests/it/browse.rs` browses real folders: the engine on the real local folder source and the real `LocalZones` over
  disks in memory (`FakeDisks`, `FakeSpace`); going down and up, the path's ancestors, paging a folder of 1 001 rows, a
  folder of mode `000` refused while the panel stays, the zones listed; compared with
  `fixtures/golden/browse-down-up.txt`, `browse-ancestor.txt`, `browse-window.txt` and `browse-open-failed.txt`; the
  engine starts, lists and quits while no volume says its space. **`settle_with_space`** (`tests/it/support/mod.rs`) is
  `settle` for a test over `LocalZones`, whose space comes a moment after the zones: it waits until every zone on the
  disk has it. Run with `--no-capture`, it prints the size of one `PanelChanged` (8 605 bytes of JSON for 64 rows of 1
  001).
- **The two limits of a slow volume** (`SlowLimits`, `Host.slow`): `Duration::ZERO` only where a source is held, so that
  it is late for sure (the tests of `slow_source.rs` and `local_zones.rs`), and `Duration::MAX` in every host of a test
  (`NO_LIMIT`), as with zero a network disk that does answer might be called silent. No test waits for a limit to pass.
  The engine's tests (`crates/engine/tests/it/slow_volumes.rs`) have no limit: a source gives what the test says, one
  answer a listing, and `FakeZones::set_state` turns the share silent and ready. That nothing is listed by itself is
  seen between two looks at the zones the test asks for (`lists_nothing_by_itself`), never by a wait.
- **Key checks** (localization): the core's check of its catalog and dictionaries lives in `commander-core`; the
  UI's is `app/ui/src/i18n/keys.test.ts` — every key of `locales/en.json` is used in the source and every `'ui.…'`
  literal is in it, and each other `locales/*.json` passes `checkTranslation` (`src/test/translations.ts`): known
  keys only, English's placeholders.
- **`fixtures/golden/`** — the expected reports.
- **`app/tauri/tests/bindings.rs`** — every type the IPC carries is rendered by ts-rs and compared byte for byte with
  `app/ui/src/ipc/bindings.generated.ts`.
- **The shell's menu tests** (`app/tauri/src/menu/tests.rs`): the native bar planned without Tauri: the accelerator
  of every preset chord holding ⌘ or ⌃ or on F1–F20, none for a plain, Shift-only or Option chord on a typing key or
  for a key Tauri cannot name, every `SystemItem` planned as a predefined item, a toggle as a check item, Window and
  Help marked, a popup planned as the bar without them, and a change of only `enabled` or `checked` keeping the
  bar's shape.
- **UI unit tests**: `*.test.ts(x)` next to the component (`src/app.test.tsx`), set up by `src/test/setup.ts`, which
  clears the DOM and the Tauri mocks after each test. The core is mocked with `mockCore` from `src/ipc/mock.ts`, by
  the command keys of `src/ipc/index.ts` (the only place the Rust command names are spelled, and the only module that
  calls `invoke`); a command without an answer fails, as an unknown command would.
- **The plain kit and the swap proof**: `app/ui/src/test/plain-kit/index.tsx` is a test-only kit of unstyled elements
  and another layout (never registered as a theme); `app/ui/src/app/kit-swap.test.tsx` mounts the same state with
  each kit of its list and compares the commands they send for the same keys and clicks. A new kit is added to that
  list.
- **UI e2e and visual tests**: `app/ui/e2e/`, configured by `app/ui/playwright.config.ts`. The suite builds the app and
  serves it with `vite preview` under the app's production content security policy, so a breach fails a test. The core
  is mocked by `e2e/core-mock.ts`, which injects `window.__TAURI_INTERNALS__` before the page loads, streams the events
  a scripted answer carries (`answering(answer, events)`) through the subscribed channel, and records the commands in
  `window.__coreCalls`. Two projects:
  `webkit` (the reference engine: the app runs in WebKit on macOS) and `chromium`, both at 1200 × 760, in the time
  zone `UTC` and the locale `en-US`, so the date column is the same on every Mac. The specs: `smoke`, `demo`,
  `navigation` (keys, paging, going up), `mouse` (clicks, a double click whose rows moved between its
  clicks, the path, the tabs, the divider), `settings` (the settings
  screen: opened by the gear and `⌘,`, closed by Back and `Escape`, `Escape` clearing a query first, the focus given
  back, the panels as they were, the keys and `show_rows` held while it is open; the search, its marks and `Enter`; a
  read-only and a broken settings file; the 900 × 600 window) and `screens` (every screen in the new look: the main
  window, its selection, its notice line, every question in each state (`question-*.png`, `question-program` among them)
  and a running operation,
  empty, failed, loading, a folder of 100 000 entries the mock builds from the asked window, long names, the
  narrowest window; and, by computed styles, nothing glowing under increased contrast with the focus ring still
  visible and nothing moving under reduced motion);
  `operations` (on the mocked core, negative cases first: Escape on the transfer question and Enter on the no-Trash
  question send Cancel, a refused outcome shows its reason in a dialog, not the strip, with no key reaching the core;
  then F5's question, progress and outcome, F7's name, the outcome's Close and the dialog closed by OK, Enter and
  Escape);
  `questions` (the dialog by the keyboard alone, negative cases first: Enter on a permanent delete cancels, a letter in
  a field types, ⌘ with a letter answers nothing, a second Enter sends nothing, Tab stays inside, no panel key reaches
  the core; then Enter, Escape, each letter, "for all" and a refused field);
  `keys` (the key editor by the keyboard alone, negative cases first: a taken chord refused under its row, Escape
  stops recording, a modifier alone keeps recording; then a recorded chord bound, remove, reset, the search, the
  function-key notice and `show-keys`);
  `palette` (negative cases first: ⇧⌘P under a question, Enter on a greyed line, Escape, a query that matches
  nothing; then ⇧⌘P, typing that narrows and marks, ↓ and Enter, a core command, Commands › Find a command…);
  `button-bar` (negative cases first: hidden, a greyed button, a button under a question; then View › Show the button
  bar, a click, Enter, a user command's button, arranging with ⇧→);
  `quit` (F10's question: Escape cancels, Quit is the default, Enter answers Quit);
  `context-menu` (negative cases first: a right-click keeps the selection, a disabled item sent disabled, no choice
  runs nothing; then a row's menu at the pointer, a chosen item, ⇧F10 under the cursor's row, the background's menu);
  `user-commands` (the user menu and the commands' editor by the keyboard alone, negative cases first: Escape and
  Enter at the program question run nothing, a command that cannot run here is said in the core's words; then a command
  made on the commands' section, F2's popup, the first run's question and a second run that asks nothing);
  `menu` (F9's popup, an activation of a popup item, the bar set after `hello`, an activation under a question that runs
  nothing, the Mac preset that moves New folder's key in the bar and leaves F7 unbound) and `one-keymap` (F7, the menu
  item, the button and the palette's line send the same `run_action`; a greyed button and a greyed line send nothing);
  `selection.spec.ts` (the selection's keys, ⌘A in the mask field and outside it, the status line's size, the compare
  form), `breakdown.spec.ts` (the breakdown's keys wherever the focus is, its clicks, a menu's command that closes it
  first, and the focus it gives back) and `sorting.spec.ts` (negative cases first: a refused sort leaves the header, no
  sort under a question; then a click and a second click on a header, Enter after a click, Enter and Space on a header
  reached by the keyboard, a held Enter that sorts once, the other panel's header, a column's key, the cursor's row kept
  in view); they share `e2e/open-browse.ts`, the settings fixtures of
  `e2e/fixtures/browse.ts` and the questions of `e2e/fixtures/questions.ts` (`holding()` in `e2e/core-mock.ts` is an
  answer that never comes, so a test sees a question in flight). The WebKit screenshots of
  `screens`, `settings` and `demo` are the release's mockups ([`mockups/`](./mockups/README.md)). Screenshots live in
  `e2e/screenshots/<spec>/<theme>/<name>-<project>.png` (`demo.spec.ts/modern/`); the smoke spec, which draws no theme
  of its own, omits the theme's folder. The agent's mark and list are in `agent.spec.ts/modern/` (`agent-mark*`,
  `agent-log*`). The navigation has six specs, negative cases first, on the snapshot of `e2e/fixtures/navigation.ts`:
  `filters` (the quick filter's bar, the mask's dialog and chip, the quick search over the status line), `history` (`⌘[`
  and `⌘]`, nothing behind, every folder gone), `both-panels` (swap, mirror, open in the other, the link's mark and the
  reason it went), `go-to-folder` (a refused path, a late completion, Tab), `pickers` (the history, the places, a
  letter, a missing item, a favourite dragged onto a group) and `favourites` (the tabs by the pointer and the keyboard:
  a click, the menu, a drag, the name's dialog, one greyed, a list that cannot be changed, a crowded row at both ends,
  in a narrow panel and under increased contrast). `pressTab` (`e2e/open-browse.ts`) reaches a button with ⌥Tab in
  WebKit, whose Tab stops at buttons only when the Mac's "Keyboard navigation" is on. At most 50
  pixels may differ, which absorbs anti-aliasing, not a changed word.

## Sandboxes

A sandbox is a folder of real files made for trying a feature by hand, with a checklist of what to try and what to see.
Development only; the app never depends on it.

- **Case files**: `fixtures/sandboxes/<feature>.toml`, one per feature. Negative cases come first, then positive ones.
  Every path is under `home/`. A case file is read and checked before anything is written: no unknown key, no path that
  climbs out, no link that points out of the sandbox, no feature name that is not kebab-case. The test
  `every_case_file_of_the_repository_is_valid` reads each of them. A file's content is `text`, `size` (written
  sparse) or `hex` (byte pairs such as `ff fe 61 0a`, for bytes that need not be text), one of them at most; with none,
  the file is empty.
- **The sandbox folder**: `sandbox/<feature>/` at the repository's root (git-ignored) holds the marker
  `.commander-sandbox`, `home/` (the folder the app is pointed at), `home/.Trash/`, `EXPECTED.md` (the checklist made
  from the case file) and `.commander-data/`.
- **The generator**: `npm run sandbox -- <feature|all>`, run at the repository's root. It tops up and never removes or
  overwrites: what is already there is kept and listed as `kept`. A fresh start is `rm -rf sandbox/<feature>`, after
  `chmod -R u+rwx sandbox/<feature>` when a case made a `0o000` folder and `chflags -R nouchg sandbox/<feature>` when
  a case locked a file (`EXPECTED.md` ends with the line to run). Its tests run on temporary folders only.
- **Trying a feature by hand**: `npm run dev:sandbox -- <feature>` tops the sandbox up and starts the app inside it;
  follow the sandbox's `EXPECTED.md`. A folder path works too when it holds the marker.
- **Every case, run**: `crates/e2e/tests/it/sandboxes.rs` runs every case of every case file, each in its own temporary
  folder holding the sandbox and an outside canary (`outside/canary.txt`). The case file is generated into it, the app
  is composed by `commander_app::compose` in sandbox mode on the fixed `Probe` of the e2e tests and a `FakeClock`, the
  engine hears the window's first call (`hello`, for which the notice of the favourites removed waits), and
  the steps are played through the engine's commands by `commander_control::Player`, the player an agent's session uses
  too, each entry found by its name in the panel's whole listing; the runner writes its lines as the player's `Witness`.
  After each step the player waits for the step's end, then for a barrier (the active panel activated again,
  `Engine::activate_panel_again`, which tells the panel active under the engine's lock and changes nothing): every event
  before it is a line of the report. `TreeSnapshot` (`commander-testing`) records the tree before and after, never
  following a link: a negative case leaves the sandbox byte for byte unchanged, every `after` must hold and nothing
  outside the sandbox may change. A folder of mode `0o000` is given `0o700` back by a guard before the temporary folder
  goes (a mode change, never a removal); run as root, which reads such a folder, the `panels` test is skipped. The
  report is compared with `fixtures/sandboxes/golden/<feature>.txt`, rewritten by `UPDATE_GOLDEN=1 npm run
  test:e2e:core`, and `every_case_file_has_its_test` fails for a case file the runner does not run. Every case is played
  a second time by an agent's session in the sandbox (`Driver::Agent`, `crates/e2e/tests/it/agent/parity.rs`; one test
  for each case file, and `no_case_file_is_left_out_by_the_tests_below` fails for a file without one): each step
  with a tool is sent as the protocol's message through `Session::answer_with`, the others are played on the session's
  own player, and an answer only the user may give (`Engine::agent_may`, and every question of a user command's program)
  and a command an agent never runs (`NOT_EXPOSED`) are played as the user's; the test checks that every other step with
  a tool was played by it. The agent's own events are no line; each `answered-by-agent` line of a report is checked
  against the agent's accepted answers of that operation, in order, and taken out; so is the Help menu's agent switch,
  which the session turns on, shown off in `KeymapChanged` and `MenuChanged` as in the direct run. The report and the
  JSON are the same goldens, and the agent's run never writes one. Under `UPDATE_GOLDEN` it is skipped, as the other
  tests rewrite the goldens it reads: the second run, without the variable, checks it. The parity leaves to the user
  what `agent_may` says, so it cannot catch a rule too permissive: that is the core's table test and the per-kind
  refusals of `crates/e2e/tests/it/agent/acts.rs`.
- **The UI plays the same cases**: the same run writes `fixtures/sandboxes/golden/<feature>.json` (compared like the
  report, left alone by Prettier through `.prettierignore`): once for the feature its actions, its keymap and the rows
  of each folder every case listed the same (`home`), then per case the rows of every other folder a panel showed (no
  entry id, no selection) and per step the panel's folder after it, its events but `panel-changed`, and its refusal;
  `sandbox-cases.ts` gives each case the feature's part back. A golden holding a path of the machine outside the
  sandbox fails the case (a path inside it is written `/sandbox`, below). `app/ui/e2e/sandbox-cases.ts`
  reads these files and turns each case into the answers of the mocked core (`inSequence` in `core-mock.ts` answers a
  command by each answer in turn); `app/ui/e2e/sandboxes.spec.ts` plays every case as a person would (a click, a
  double click, `Backspace`, `Space`, the action bar's button) and checks that what the core answered is on the screen.
  One set of cases for the core and the screen, with no TOML reader in Node. A key whose command has no step of its own
  (back, forward, a place, swap, mirror, open in the other, the link, a new favourite: `KEY_CALLS`) is answered by its
  own step, and the replay looks for its call and for its rows, question, link mark or notice. Each replayed case ends
  by checking that no call went unanswered (`unansweredCalls` in `core-mock.ts`): the app takes the mock's refusal
  quietly, so the case would else pass on a core that never answered.
- **A volume, locked files and FIFOs**: `[case.volume]` simulates a volume for every path of the case; each key is
  optional and a key left out takes the sandbox's own volume: `file-system` (`msdos`, `exfat`, `ntfs`, `apfs`, a
  driver's name), `case-sensitive`, `name-max` (1 to 1024), `file-size-bits` (32 to 64), `read-only` and `trash`. The
  runner composes such a case with a `FakeVolumes` answering, for every path under the sandbox, the sandbox's own
  `LocalVolumes` facts with the case's keys laid over them (`volumes_of`; the others run on `LocalVolumes`), and the
  sandbox's own Trash reads the same volumes; a case with a volume is marked in `EXPECTED.md` as proved by the runner
  only, because trying it by hand needs a disk of that kind, and with `trash = false` it asks for the by-hand check
  that the system's Trash refuses the item and the no-Trash question is asked (no test reaches a real volume without a
  Trash). A link is marked there too: check by hand that the Trash takes the link itself, never its target.
  `locked = true` on a `[[case.file]]` sets `uchg` after the file is written, and `EXPECTED.md` says to run
  `chflags nouchg <path>` before removing it; `[[case.fifo]]` makes a FIFO (with `/usr/bin/mkfifo`, never opened). An
  expectation may also say `mode` (the permission bits, up to `0o777`, a link not followed) or `locked` (whether `uchg`
  is set); the runner's guard clears the locked flag of every file the case file locks before the folder modes are
  given back and the temporary folder goes.
- **The `hotkeys` and `commands` cases**: `hotkeys.toml` proves the keys (a key that does nothing, a refused binding, an
  unbound key, a reserved chord, the presets, `reset-keys`); `commands.toml` proves the user commands. A fixture script
  of `commands.toml` is a `[[case.file]]` with `mode = 493` inside the case's `home`, given to `save-command` as
  `{sandbox}/home/<id>/bin/<script>`; it writes only the last component of each path (`write-names.sh`,
  `read-list.sh`), so no temporary path reaches a golden. The UI's replay plays only the `hotkeys` cases made of
  `open`, `cursor`, `key` and `answer` steps; every other `hotkeys` case and every `commands` case is skipped as "a
  step only the core's runner plays" (`save-command`, `run-command`, `bind`, `unbind`, `reset-keys` are core-only; the
  flow on screen is `user-commands.spec.ts`).
- **The `answer` step**: a step may answer the question the previous steps brought up: `do = "answer"`, `answer` (an
  `AnswerKey`'s kebab name, `confirm`, `cancel`, `replace`, ...; any other name is refused when the file is read),
  `for-all` (the "for all" check box) and `values` by field id. The runner types each value by the kind of the field
  the shown question has (a string for a text, a choice or a secret, a bool for a check box; any other shape or an
  unknown field fails the case) and sends it through `Engine::answer_question`. The step ends at the question's
  `question-closed` for Cancel; otherwise at what follows it: the next question, a module's view, an action's failure
  or an operation's end. A refused answer ends at once. The report holds the lines `question-asked` (id, kind, title,
  the fields as `<id>:<kind>`, the answers with the default marked `*`), `question-closed` and a refusal with a line
  per refused field (`refused invalid-fields name=core.field.problem.taken(name=Photos)`). A secret is written
  `<secret>` in the report line (built from the shown question's field kinds, never from the raw map) and in the JSON
  (every secret value of the step is replaced); a golden or report holding a value the case gave a secret field fails
  the case. In the UI the answer is played by the keyboard: each field found by its label, a text typed after its text
  was selected, a choice's option and a switch chosen with `Space`, then `Escape` for Cancel or `Enter` on the default
  answer's button; a refusal leaves the dialog with `aria-invalid` and the problem under each refused field. A dialog of
  the engine's own is answered the same way: Go to folder's by `values = { folder = "~/x" }` after the `key` step that
  asks it (`g` with `shift` and `command`); its answer ends at the panel listed, its `open-failed` or the dialog asked
  again. The UI's replay skips a case with that key (its flow on screen is `go-to-folder.spec.ts`).
- **The key and setting steps**: `do = "key"` (`panel`, `key` as `KeyboardEvent.key` names it, `modifiers`) presses a
  chord on a panel, made active first: the runner looks the chord up in the snapshot's keymap and calls what the UI
  would (`move_cursor`, `open_entry`, `open_parent`, `activate_panel`, `select`, `select_by_mask`, `size_folders`,
  `cancel_sizing`, `count_entries`, `compare_panels`, `save_selection`, `load_selection`, `run_action`); a command that
  is the UI's own calls nothing. A sizing's or a count's step (Space included) ends at `End::Settled`: a `Ready`
  `panel-changed` with no `counting` row and a status that is neither `core.panel.counting` nor
  `core.panel.list.reading`; its throttled `panel-changed` lines, but the first, are left out of the report. The report
  line is `key left ⇧F6`, with ` unbound` when no binding has the chord and ` ui-only` for a command the UI handles
  itself. `do = "setting"` (`key`, `value`) sets a setting as the settings screen does (`update_setting`). The runner's
  before and after snapshots of the tree leave the app's data folder out, so a setting a case writes is not a change of
  the tree. The UI does not replay a case holding a step only the core's runner plays (`setting`, `bind`, `unbind`,
  `reset-keys`, `save-command` and `run-command`, whose keymap or settings change under the replay's fixed snapshot, and
  `command`, which has no key to press), and `sandboxes.spec.ts` reports it skipped. `hotkeys.toml` proves the presets
  by their keys.
- **The viewer's cases**: `viewer.toml`, 12 negative and 17 positive cases, each in its own folder. `do = "view"`
  (`panel`, `name`) puts the cursor on an entry and runs `view`, as F3 does; an agent's run does it with `put_cursor`
  and `run_command`. `[case.expect]` may hold `viewer` and `quick-view`: `{ closed = true }`, or any of `name`, `mode`,
  `modes`, `notes` (the last part of each note's key), `failed` (the reason's key), `at` and `of` (the place among the
  pictures). The events of the viewers are no line of a golden: how many come depends on how fast a file is read, and
  their bodies hold what is in it. Instead, after the last step the runner receives events until the snapshot is as the
  case expects, at most the player's guard, then writes one line such as
  `viewer a.md mode=markdown modes=markdown,text,hex,info notes=none: ok`, or fails with what is shown. The quick
  view's rest is waited for the same way; no step sleeps. A golden holding an address of the view channel (`view://`)
  fails the case, and the UI replays none of these cases (`view` is the core's, as is a case with such an expectation).
  `closed = true` alone does not say that a viewer was open before: a `command quick-view` step is followed by the line
  `quick-view on` or `quick-view off`. Under root the whole feature is skipped, as it reads the locked file of n2.
- **What no agent reads of a shown file**: `crates/e2e/tests/it/agent/viewer.rs` writes one made-up word into files of
  every kind (a first line, a cell, a heading, a key, a title, a comment, an address) and into no name, shows each in
  each of its modes, in full and in the quick view, and searches for the word in every whole answer of the tools, the
  refusals, the errors and `Debug` texts, the events, the journal (turned on) and the whole data folder.
  `the_canary_is_found_where_it_must_be` finds it in the window in each mode first, so a file that was never shown
  cannot pass.
- **The key editor's steps**: `do = "bind"` (`chord` as `{ key = "F5", modifiers = [] }`, `command` a core command's id
  such as `open` or an action's id such as `file-operations.make-folder`), `do = "unbind"` (`chord`) and
  `do = "reset-keys"` (no field) call `edit_keymap` as the key editor does (context `panels`). A refusal is a line as
  any step's (`refused key-taken`); after a bind that succeeded, a chord the module lists as reserved adds the line
  `warning <the English of the warning>`. The changes land in the data folder, which the tree snapshots leave out, and
  the UI does not replay these steps (core only). `hotkeys.toml` binds, frees and resets keys with them.
- **The command step**: `do = "command"` (`panel`, `command`: a core command's id such as `compare-panels`) plays what
  the menu would on that panel, made active first: the runner maps the id through `command_named` and `core_call` and
  calls the core as a key does (an id with a dot is an action: use `run`; an id that is no core command is refused
  when the file is read). The report line is `command left compare-panels`, the checklist says
  `In the left panel, choose “Compare the panels…” from the menu.`, and the UI's replay skips a case that holds one,
  as for `bind` or `setting`: the menu is native.
- **The user command steps**: `do = "save-command"` (`name`, `program`, `args`, `folder`, `output`, `group`) saves a
  user command through `Engine::edit_user_commands` (a second save of a name changes that command; a refusal is a line,
  `refused invalid-fields program=...`) and `do = "run-command"` (`panel`, `name`) runs it through
  `Engine::run_user_command`; it ends in the program question (the next `answer` step answers it) or, with none, in both
  panels listed again, the `program-failed` and `module-shows` events written before them. `{sandbox}/` at the start of
  `program` or a path `folder` stands for the sandbox's root; an argument written `{cursor-path}`, `{cursor-name}`,
  `{selected-paths}`, `{selected-list-file}`, `{active-folder}`, `{other-folder}`, `{other-cursor-path}` or
  `{asked:<prompt>}` is that placeholder, any other text a literal. The report writes the program question's body
  (`program="..." args=<a> | <b> folder="..."`, the sandbox's root as `/sandbox`, a line break as `\n`). The UI does not
  replay these steps (core only). `commands.toml` proves it with the fixture script `write-args.sh`, which writes each
  argument and a `--` line to `args.txt` beside it and prints no path.
- **The filter steps**: `do = "filter"` (`panel`, `text`; an empty text clears) types in the quick filter and plays
  `Call::Filter` (an agent's run sends the tool `filter`), `do = "quick-search"` (`panel`, `text`, the whole text at
  once) makes the panel active, calls `Engine::quick_search` and writes the line `quick-search found=<true|false>` after
  the panel's event (an agent's run plays it on the session's player: no tool does it). The checklist says
  `In the left panel, type `rep` in the quick filter.` and `In the left panel, type `re` (quick search).` The UI does
  not replay them (core only; their screen flow is `filters.spec.ts`).
- **The pick step**: `do = "pick"` (`label`, `other`, false unless given) picks the item `label` of the open picker, in
  the words the window shows it in, for the other panel when `other`; it has no panel, as the open picker names its own,
  and plays `Player::pick_call` (an agent's run sends the tool `pick`, `{ "item": label, "other": other }`). The
  runner's words are `pick <label>` and ` other`, the checklist says `Pick “Home”.` or
  `Pick “Home” (in the other panel).`, and every change of a picker is the line `picker-changed list=<kind>
  panel=<Left|Right> typed="<typed>" items=[..]`, an item written `<name>[(<letter>)][:missing|:zone-absent][*]` (or
  `picker-changed closed`). A step that shows the history or the recent folders ends once the folders that are gone are
  marked (`Recorder::look_ends`): the look is a worker's, and its line would else fall into this step or a later one.
  The UI does not replay the step (core only; the screen flow is `pickers.spec.ts`).
- **The navigation**: `navigation.toml`, 13 negative and 24 positive cases, each in its own folder. The filters, by the
  `filter=<quick>|<mask>|<left out>` part and the `core.panel.summary.filtered` status of the `panel-changed` lines: a
  broken mask keeps only the parent row, hidden files off stay out of the count and the selection, a copy of a filtered
  panel takes only the shown files (positive, as it changes the tree), the quick text clears on leaving, the mask stays
  and keeps every folder; a quick search finds a start, then a part, or leaves the cursor. History: back with nothing
  behind and after Clear history, back and forward, a folder gone said or skipped and forgotten. The places, one missing
  and each opened. Both panels: a file refused by "Open in the other panel", swap, mirror, open in the other, the link
  walking and turning itself off. Go to folder: every refusal in the dialog, a missing path asked again, a path, a
  file's path and a relative one. The pickers: a pick with no list open, a place that is missing, the places with a
  disk, the history with a gone folder shown missing and refused, the recent folders with one picked for the other
  panel. The favourites: one on a volume taken away greyed until it is back, one added and picked, one of both panels,
  one removed with its folder and a notice, one carried by a rename, and a move of two folders by the real executor with
  one answered Keep both, which carries the favourite of the other alone. A favourite's name is the user's to answer, so
  the agent's run leaves it to the user. The UI replays nine of them (back with nothing behind, back and forward, back
  over a gone folder and past one, swap, mirror, open in the other, the link, the favourite removed); the others hold a
  step or a key only the core's runner plays. For swap, mirror and open in the other the replay checks the call, not the
  other panel's rows, which the golden's JSON does not hold.
- **The mask steps**: `do = "select-by-mask"` and `do = "unselect-by-mask"` (`panel`) ask for a mask. The runner calls
  `Engine::select_by_mask` (add or remove) and the UI presses `+` or `-`. The dialog's answer is an `answer` step that
  ends when its command returns (the selection is published before it does), a Cancel too; a refused answer keeps the
  dialog, so the next `answer` is still the mask dialog's. `select-by-mask.toml`, 5 negative and 6 positive cases,
  each in its own folder and leaving the tree unchanged, proves the selection by the `panel-changed` after the answer
  (`selected=<n>`, `core.panel.mask.matched` or `core.panel.mask.none`); `file-operations.toml`'s case p5 selects by
  mask, then copies: the copy takes only the selected.
- **The selection**: `selection.toml`, 7 negative and 7 positive cases, each in its own folder and proving the keys
  (Space, ⌘A, ⇧⌘A, ⇧⌘I, `*`, ⌃⌘=, ⌃⌘R), the count, the sizing, the compare form and the saved list by the
  `panel-changed` lines (`selected=<n>`, the `core.panel.summary.*`, `core.panel.counted*`, `core.panel.compared*` and
  `core.panel.list.*` statuses). A `command` step on `save-selection` ends, once its form is answered with Save, in the
  operation's question or end, or, when the answer starts no operation (the panel left the folder, nothing is left to
  save, no operation id is left), as soon as the events the answer sent are written; a Cancel ends in the question's
  close (n7 cancels once, then saves). n3 lays out a folder of mode `0o000` and is skipped, as the panels' cases are,
  where root reads it. The UI replays n1, p1, p2, p3 and p4; the others hold a `command` step and are skipped.
- **The sorting**: `sorting.toml`, 6 negative and 8 positive cases, each in its own folder and proving the four sorts,
  their reversing (`..` first, folders before files, equal keys by name, a missing value last), the folders' setting and
  the keys ⌃⌥⌘1, 2, 5 and 6 of both layouts. A `sort-by-*` command or key ends at `End::Sorted`, the next
  `panel-changed` of its panel; the folders' setting (the command `toggle-folders-first`, or an accepted `setting` step
  of `core.panels.folders-first`) ends at the right panel's, the last of the two sorted. After the step's events the
  report holds the order line `    order left .., docs, a.txt`, the names of the panel's rows from the snapshot: for the
  panel of a sort, for both panels (left first) of the folders' setting, and for the panel of a sizing or a count when
  its sort is not the default, so no other feature's golden holds one. A `panel-changed` line ends ` selected=<n>` with
  ` sort=<key>-<direction>` (`Sort::stored`) only when the sort is not the default. Every case holds a `command` or
  a `setting` step, so the UI replays none of them and reports them skipped; `sorting.spec.ts` is the flow on screen.
  The sort is written to the data folder, which the runner leaves out of the tree it compares.
  `crates/e2e/tests/it/sorting.rs` runs the real settings file: a damaged stored sort starts by name and is kept, each
  panel's sort and the mixed folders survive a restart.
- **The operations**: `file-operations.toml` proves every operation of the module `file-operations` on real files, 17
  negative and 20 positive cases, each in its own folder (`home/n<k>/`, `home/p<k>/`), the right panel being the
  destination. A `run` step whose events bring an `operation-started`, and an `answer` step while an operation runs,
  wait for the operation's `operation-finished` (a Cancel on its question ends it too) and then, unless the operation
  changed nothing (refused, or cancelled before its acting phase, as the engine lists nothing again then), for a `Ready`
  `panel-changed` of each panel whose folder the operation touched (both for a copy or a move into the other panel; else
  the acting panel and the other one when it shows the same folder), so the re-listing never races the barrier; the two
  listings race each other, so their lines are written the left panel's first. The operation lines are
  `operation-started id kind title`, `operation-progress id phase items=<done>/<total or ?>` and `operation-finished id
  outcome display summary lines=[<kind>:<text> ..]` with ` reason=<text>` for a failed or refused one: the bytes and the
  time left are left out, so a golden does not depend on the disk's speed, and the throttle runs on the runner's
  `FakeClock`, which never moves, so a run's progress lines are its first, each change of phase and its last. In the
  JSON a step that ended an operation holds `listed`: the folder and rows of each panel listed again, which the UI's
  mocked core sends after the step's events; a destination field holds an absolute path, so the sandbox's path is
  written `/sandbox`; a date an operation wrote by the machine's clock (later than the sandbox's "now") is written as
  that "now". `sandboxes.spec.ts` then checks the outcome's summary in the frame's status, its reason and its lines
  behind Details (or, for an outcome the core shows in a dialog, the dialog titled by the summary with its lines, closed
  by Enter), each question's dialog with the core's fields, its message, its notes and the two names of a conflict, and
  each re-listed panel's rows; an answer the shown question does not offer (Resume on a file that is not a prefix) has
  no button and is not played, the core's refusal being the golden's. The spec's viewport is tall enough for every row
  of `home`.
- **The phones of a case**: `[[case.phone]]` is a phone the runner simulates (`CasePhones` in
  `crates/e2e/tests/it/sandboxes/phones.rs`, on `FakePhone` and a `FakeUsbBus` of its own; the app is composed with
  `Usb::Simulated`, so no real phone is reached). Its keys: `name`, `without` (`rename`, `move`, `partial-reads`,
  `edits`, `property-values`, `property-list`, `send`, `delete`), `state` (`locked`, `charging`, `busy`; ready when left
  out), `drops-dates`, `ignores-case` and one `fail` that happens once, `{ unplug = { on = "send", after = 4096 } }` or
  `{ malformed = { on = "list" } }` (`on`: `list`, `read`, `send`, `delete`, `rename`, `move`). A
  `[[case.phone.storage]]` has `name`, `free` (1 000 000 000 bytes when left out), `folders`, `files` (`{ path, size }`,
  the bytes made up; one path twice is two objects of one name) and `second-entries` (`{ path, name }`, another case of
  a file's name, an entry of that same file). `[case.expect]` may hold `phone`, a list of `{ zone, path }` with one of
  `size`, `text`, `folder = true` and `absent = true`. `npm run sandbox -- android` lays out the Mac's files alone;
  `EXPECTED.md` says that such a case is proved by the runner and what it needs by hand.
- **The steps of phones**: `do = "open-zone"` (`panel`, `zone`) opens a tab by its name, `<phone> — <storage>` or
  `<phone>` for one that is not ready; it ends at the panel `Ready` in that zone or at its `open-failed`. `unplug`,
  `plug`, `unlock` and `allow-access` (`phone`) are done to the phone: pull the cable, put it back, allow the access in
  the same session, allow it and leave USB for it. They end once the zones say so, no operation or question is left and
  both panels are `Ready`. The runner waits for the case's zones before the first step. After `plug`, `unlock` and
  `allow-access` a line `phone <phone> opened=<times>` says how many times the app opened the phone in the case so far:
  the zones look the same after a phone that stayed on USB and one that left it.
- **One order of lines**: the bus, the phone and the operation have threads of their own. The lines of a step in which a
  phone goes, comes or fails are written in one order whichever was first: the question's close, the operation's,
  `zones-changed` (the last one), the left panel's, the right one's; what a panel still said of the place that is gone
  before it went home is left out. How much is free in a phone is asked after a write at no certain time, so an event
  that says nothing else is no line and ends no wait.
- **Zones in the goldens**: `zones-changed [<name>[:<notice's key>], ..]`, and a `panel-changed` off the startup disk
  says `zone=<name>` after `panel=`. After the tree's line come `phones unchanged`, or `phones changed` with a line `-`
  or `+` for each object (its path, size and date, never its handle), then `phone <zone> <path> size 3: ok` for each
  expectation; a negative case leaves every phone as it was. The tree and the phones are looked at once the app and its
  threads are gone. In the JSON a case with phones holds its `zones` at the start, each `id` its place in the list; a
  step off the startup disk has `folderZone`, a listing `zone`, and a folder's key is `<zone>:<folder>`.
  A golden that would hold a serial number or the key of a phone's zone fails the case, as do a broken rule of the
  protocol and a `fail` that never happened (`FakePhone::assert_kept`).
- **The phones' cases**: `android.toml`, 19 negative and 20 positive cases. The UI replays 33 of them, all but those
  with a step of the core alone: n6 (`save-command`), n15, p2 and p20 (a cable or an access), p18 and p19 (`command`).
  An `open-zone` is a click on the tab: `open_zone` is sent with the zone's id, then the rows, or the reason, and the
  tabs the core sent last are on the screen. `phones.spec.ts` is the flow by the keyboard: a locked phone's tab, the
  delete-first question, two phones in two panels, a phone that goes away.
- **The disks of a case**: `[[case.disk]]` is a volume the runner simulates (`CaseDisks` in
  `crates/e2e/tests/it/sandboxes/disks.rs`, on `FakeDisks` and `FakeSpace`; the app is composed with
  `HostDisks::Simulated`, so no disk of the Mac is listed, mounted or ejected). Its keys: `name` (the label, no `/`; two
  may have one), `kind` (`internal`, `external`, `removable`, `network`, `disk-image`), `root` (a folder of the case
  below `home`, in no other disk's root; left out for a disk that is not mounted at the start, which then has no
  `read-only` and no `space`), `device` (the same for the volumes of one disk, which an eject takes together; a disk of
  its own when left out), `read-only`, `space` (`{ free, total }`, 1 000 000 000 free of 2 000 000 000 when left out)
  and `refuses`, what the system answers to an act, each once: `{ eject = "in-use" }`, with `in-use-by` (the program
  `Preview`), `refused` and `no-answer`; `unmount` and `mount` too. Two disks of one label are both mounted and their
  roots end in different names, which their zones are called by (`CARD`, `CARD 1`). Every root is a folder of the one
  disk the sandbox is on, so a move between two "volumes" is a rename: the copy and the check between two devices are
  proved by `crates/operations` and by the by-hand plan of the disks, never by a case. `EXPECTED.md` says that such a
  case is proved by the runner on a simulated disk and that a development build ejects disk images only. A case fails
  when a refusal was never asked for (`FakeDisks::assert_kept`) and when a golden would hold the id or the device of the
  fake or the key of a zone not mounted (`unmounted:`).
- **The steps of disks**: `do = "zone-act"` (`panel`, `zone`, `act`: `eject`, `unmount`, `mount`) does to the zone named
  `zone` what its tab's button or menu does (`Engine::act_on_zone`); `open-zone` and `zone-act` name a zone of the case,
  a phone's or a disk's, else the file is refused (`nothing has the zone`). `unplug-disk` and `plug-disk` (`disk`, a
  label only one disk has) pull the disk out, every volume of its device with it, and put it back; a disk without a root
  is never mounted or plugged by a step. The end of a `zone-act`: refused at once, it is a line; accepted, it is the
  first of its `zone-act-failed` and the disk's change in `FakeDisks::acts`, then the zones say so (each disk with its
  space, none leaving), no operation runs and both panels are `Ready`, then the barrier. A question left open by an
  earlier step stays: a refused act keeps it. `unplug-disk` and `plug-disk` end in the same way. The runner waits by
  `are_told_by`, not by `settle_with_space`: a disk that is not mounted never has a space. Their events go through the
  one order of `in_order` (the question's close, the operation's lines and `zone-act-failed`, the last `zones-changed`,
  the left panel's, the right one's), so "leaving", which may or may not be seen before the disk is gone, is never in a
  golden; the engine's own tests hold it. The lines are `zone-act left CARD eject`, `unplug-disk CARD`,
  `plug-disk CARD`, `zone-act-failed zone=CARD reason=<text>` and `zones-changed [CARD, SCANS:core.source.not-mounted]`.
- **The disks' cases**: `volumes.toml`, 11 negative and 8 positive cases, each in its own folder with a disk `CARD` of
  its own: read-only (n1 to n3: copy, trash and delete, move, each refused before a question as
  `core.operation.refused.read-only-zone`), an eject while a copy only asks its question, which closes it (n4), also of
  the other volume of its disk (n5), what the system answers (n6 in use, n7 the program that holds it, n8 no answer), a
  partition of the Mac's own disk (n9), a disk that is not mounted (n10), a disk pulled out under an open question
  (n11); two disks of one name (p1), an eject of both volumes (p2), an unmount and a mount (p3), a file there and back
  (p4), a copy from a read-only disk (p5), a disk pulled out and back (p6), a disk image ejected (p7) and a network
  disk, which is never only unmounted (p8). The UI replays all but n8, n11, p3, p6 and p8: an unmount and a mount are in
  the native menu of a tab alone (their flow is `eject.spec.ts`), and a cable is not on the screen. An eject is played
  by `⌘E` when the left panel shows the zone, else by the tab's button "Eject CARD", and sends `act_on_zone` with the
  zone's id; a zone act while a question is shown is passed over, its dialog being modal (n4, n5).
- **The rule**: every module the app registers (`commander_app::module_ids()`) and every feature of the core with
  behaviour a person can try (`CORE_FEATURES` in `sandboxes.rs`, now `android`, `navigation`, `panels`,
  `select-by-mask`, `selection`, `sorting`, `viewer` and `volumes`) has its case file. `missing_case_files` lists the
  registered modules without one, `unknown_case_files` the case files of a feature that is neither a module nor in
  `CORE_FEATURES`; the test `every_registered_module_has_a_case_file` fails for either.

## Checks by hand

A check by hand is a table of acts, kept with the release checks in [`test-cases/`](./test-cases/README.md); an agent
runs it through the tools with the user at the Mac. Each row:

| Column          | What it holds                                                                                                                                                         |
| --------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| #               | the case's id (`VO-12`), and a letter for each act of it                                                                                                              |
| Stop            | the stop that must have the user's yes in the chat before it (S1…), or none                                                                                           |
| Who             | `agent`, `user` or `both` (below)                                                                                                                                     |
| Do              | the tools and their arguments: commands by id, entries and tabs by name; a `user` act in words                                                                        |
| Read and expect | what `read_window`, `read_report` or `read_trace` must show, in the window's words and the journal's                                                                  |
| The user looks  | what only eyes can tell (an icon, the hover, macOS's own words), or none                                                                                              |

- **Who**: `agent` is the tools, and the controller's own commands in the Terminal, written `shell:`; `user` is a
  cable, a macOS prompt, Finder, System Settings or a destructive answer in the window; `both` is the agent acting and
  the user looking or answering.
- **The stops are the controller's, in the chat**: the agent asks and waits for the user's own words; a yes to one stop
  is not a yes to the next, nor to another disk. The interface knows no stop; the check does.
- **A destructive answer is written as such**: the agent runs the act up to its question, says so in the chat, and the
  user clicks the answer in the window; the agent then waits (`wait_until`) and reads the report. The agent never tries
  an answer whose `agentMay` is false.
- **The field of a question** is named by its `id` as `read_window` gives it, never guessed.
- **A long run** answers `running`, or a wait ends by its limit (60 s): the agent waits again, as often as needed.
- **Disconnect from the keyboard**: Tab switches the panels and never reaches the mark; the Help menu's or the
  palette's "Let an agent control this window" (`toggle-agent-control`) turns the switch off and ends the session.
- **Something else seen stops the list**: the agent writes what it read beside what was expected, and the controller
  decides with the user before the next act. A file found not whole stops the whole check.
- **Before a check**: a release build, the agent's configuration (the line above) read by a new session of the agent,
  and the user's two switches in the Help menu, "Let an agent control this window" and "Write a debug journal of
  operations"; the agent checks both by `read_window` (`agent`) and `read_trace` (`on`).
- What no tool reaches (a cable, Finder, macOS's prompts, the clock of a speed) is the user's or the shell's, said so in
  its row.

## Golden files and generated bindings

A golden file or a generated file is never edited by hand. Its test compares it byte for byte; the environment
variable rewrites it, and the diff is reviewed before it is committed, like code.

| What                         | Rewritten by                                                           |
| ---------------------------- | ---------------------------------------------------------------------- |
| `fixtures/golden/`           | `UPDATE_GOLDEN=1 npm run test:e2e:core`                                |
| `fixtures/sandboxes/golden/` | `UPDATE_GOLDEN=1 npm run test:e2e:core`                                |
| `fixtures/viewer/markdown/`  | `UPDATE_GOLDEN=1 cargo nextest run -p commander-markdown`              |
| `fixtures/viewer/*.safe.html` | `UPDATE_GOLDEN=1 cargo nextest run -p commander-html`                 |
| IPC bindings                 | `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` |
| Screenshots                  | `npm run test:e2e:update --workspace app/ui`; look at every new image  |

`fixtures/golden/menu-bar-classic.json` and `menu-bar-mac.json` are the menu bar of the release build's modules
with each keymap preset (`crates/e2e/tests/it/menu.rs`), which also holds the one-keymap check: the keymap's chord,
File's item, the button's command and the palette's line of one command agree, with a freed chord and a greyed entry
action.

Prettier and ESLint skip `*.generated.ts`, so the file stays exactly what ts-rs writes. CI runs the UI e2e with
`--ignore-snapshots`: the runner's macOS draws text a few pixels differently from the Mac the baselines were taken on,
so screenshots are compared only on the developer's Mac.

## Runners and reports

- Rust tests run with cargo-nextest (`.config/nextest.toml`): a test slower than 10 s is reported, and one that still
  runs after two minutes is ended and fails, so a hang is a failure. The probes of a real phone and the tests that count
  millions of cases, all run by hand, have no such limit. The `ci` profile runs every test, never retries, and writes a
  JUnit report.
- Coverage reports go to `coverage/rust/lcov.info` and `coverage/ui/`; CI keeps them, with the JUnit report, as an
  artifact.
- The Playwright report goes to `playwright-report/`, its traces to `test-results/ui/`; CI keeps them when a run fails.

## Commands

| Command                                  | Runs                                                                         |
| ---------------------------------------- | ---------------------------------------------------------------------------- |
| `npm test`                               | Rust tests, UI unit tests, the repository scripts' tests                     |
| `npm run test:rust`                      | `cargo nextest run --workspace --locked`                                     |
| `npm run test:ui`                        | `vitest run` in `app/ui`                                                     |
| `npm run test:scripts`                   | `node --test scripts/*.test.ts`                                              |
| `npm run test:cov`                       | Rust and UI tests with coverage and the 90 % floors (reports in `coverage/`) |
| `npm run test:e2e`                       | `crates/e2e` and the Playwright suite                                        |
| `npm run test:e2e:core`                  | `cargo nextest run -p commander-e2e --locked`                                |
| `npm run test:e2e:ui`                    | Playwright (needs `npx playwright install webkit chromium` once)             |
| `npm run sandbox -- <feature\|all>`      | writes `sandbox/<feature>` from its case file                                |
| `npm run dev:sandbox -- <feature\|path>` | the app inside a sandbox                                                     |
| `cargo nextest run -p <crate>`           | one crate                                                                    |

Not set up yet: benches, performance specs, accessibility specs and the UI gallery
([`deferred/`](./deferred/)).
