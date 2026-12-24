# Privacy

A file manager sees every folder the user opens. These rules keep what it sees on the Mac.

## The network only for what the user set up

- **Rule:** the app never goes to the network on its own: no telemetry, no analytics, no crash upload, no update
  check, no remote configuration, fonts or images. It connects only to a place the user set up and opened — a server
  zone such as FTP (plan [028](../plans/028-servers/00-design.md)) — only while the user works with it, never in
  the background.
- **Why:** the user's decision of 2026-12-04: "the app does not go to the network by itself, only if the user set it
  up". A file manager sees every folder the user opens; nothing of it leaves the Mac unless the user sends it to a
  place of the user's own.
- **Enforced by:** until the first plan with a server zone, nothing connects at all: no HTTP, TLS, websocket or socket
  crate in the macOS dependency tree (`deny.toml` `[bans]`, by name). That plan replaces the bans with a narrower
  guard: the network crates allowed only in the crate of the remote sources, which connects only to a connection the
  user saved. The window's capability (`app/tauri/capabilities/default.json`) grants only the app's own commands and two permissions of Tauri's own,
  `core:window:allow-start-dragging` and `core:window:allow-internal-toggle-maximize`, for the drag region — no network, no shell, no file system plugin — and the Content Security Policy in `app/tauri/tauri.conf.json` allows no
  remote origin (`default-src 'self'`, `connect-src` only the IPC): the web view itself never connects, whatever the
  core does. The webview's own network is held by the CSP alone: no Rust check can see it. `clippy.toml`'s
  `disallowed-types` refuses `std::net`'s listener, stream and datagram socket (`TcpListener`, `TcpStream`,
  `UdpSocket`) in every crate of the workspace: the app's only listener, the one an agent connects to, is a Unix
  domain socket of this user (`app/tauri/src/control/`), never a port, not even the loopback one.
- **A shown page** asks for nothing on the web: its markup loses such addresses (`make_safe`), and the policy of the
  answer lets nothing but the channel's own load. What its CSS asks for (`url()`, `@import`, a font) is kept from the
  network by that policy alone ([`shown-files.md`](./shown-files.md), "A page runs nothing and loads nothing from the
  web"; `app/ui/e2e/barriers.spec.ts`).
- **The viewer** itself asks nothing of the network. An address in a document or a page goes to the user's own browser
  or mail program, only after a question that shows it whole and whose default is Cancel. A `mailto:` address loses the
  headers `attach` and `attachment`, by which a mail program may take a file of the user's, and one with nothing else is
  refused (`mailto_loses_the_headers_that_attach_a_file`, `crates/core/src/address/tests.rs`).
- **Letting an agent in** is a Unix domain socket of the Mac's own file system, `0600` in a `0700` folder of the
  user's temporary folder, made only while the user has turned it on in the Help menu ("Let an agent control this
  window") for this launch: no port, no address, no crate of the network, and nothing of it stored, so every start
  has it off. A socket of the Mac's own file system is no network, as USB is none. The folder is used only when its
  parent vouches for it (the folder has the parent's owner, and neither the group nor others may write the parent:
  `commander_control::place::vouched_by_parent`, one rule for the app and the bridge), so under a shared temporary
  folder such as `/tmp` the switch is refused and nothing listens.

## No telemetry

- **Rule:** the app counts nothing about its use and keeps no record of what the user opened, beyond what a feature
  the user sees needs (such as the folders shown in the panels when the app is next opened).
- **Why:** paths alone reveal a lot about a person; carried over from the reference project's setup (plan 001), to be
  confirmed by the user.
- **Enforced by:** review; the network rule above leaves nowhere to send it.

## Local data only

- **Rule:** the app's own data (settings, panel state, the masks the user typed in `recent.json`) is stored only in
  its own folder under `~/Library/Application Support/`, on the Mac only, never sent. Logs never contain file
  contents. A selection list file is read only on the user's command (load a selection) and never sent.
- **Why:** the user's data stays on the user's Mac, in one place the user can find and remove.
- **Enforced by:** review today; the `commander-store` crate is the only one that touches the app's data folder.
- **Lists the user loads:** a list that selects entries is read only on the user's command, from the file the user
  points at (at most 1 MiB, never through a link), and its content stays on the Mac: only the names it matches are
  used, nothing is stored or sent.
- **The session:** `session.json` in the same folder holds the panels' folders, their masks, which panel is active and,
  unless "Keep the history between launches" is off, back, forward and the recent folders, on this Mac only, never sent:
  paths and masks, each folder with the mount point of its volume and, when macOS tells it, the volume's UUID (it tells
  two disks of one name apart), never a file's content. Clear history empties them in memory and in the file. A damaged
  file is kept aside as `session.broken.json` (then `-2` … `-9`) as it was, the history in it too: neither Clear history
  nor the setting changes it, and the user may remove it by hand. A connected agent can read the lists the window shows,
  back, forward and the recent folders of earlier launches too. No navigation is written to the debug journal, which
  holds the operations alone.
- **The viewer:** it reads the file shown and what its document or page names below its own folder, keeps no copy of
  either, and writes no list of what was seen. Its four settings (`core.viewer.wrap`, `keep-zoom`, `around` and
  `slideshow-seconds`) hold no path.
- **The favourites:** `favourites.json` in the same folder holds the user's own list of favourite folders: their names
  and letters, the groups, and each folder's path with its volume's mount point and UUID as in the session, on this Mac
  only, never sent; an agent reads its tabs and never changes them.

## The clipboard

- **Rule:** the clipboard is written by the user's own Copy in the viewer alone, with exactly what is selected there,
  and it is never read. The text copied is in no log, event, `Debug` text, journal or answer to an agent, and no agent
  can copy. In a sandbox and a dry run it works as in a release: no file is written.
- **Why:** what is on the clipboard is the user's, often a secret of another app, and what is copied is a part of a
  file.
- **Enforced by:** the general pasteboard is named in one function, `MacDesktop::copy_text`
  (`crates/macos/src/desktop.rs`), so no test reaches it; `viewer-copy` is in `NOT_EXPOSED`; the test
  `no_event_and_no_debug_text_holds_what_was_copied`. That nothing reads it is held by review.

## An address in a file

- **Rule:** an address of the web that a shown file holds goes to the user's browser, or mail program, only by the
  user's own Open on a question that shows the whole of it, with the host in ASCII too when it is written in other
  letters. Cancel is the default, no setting skips the question, and exactly what it showed is opened. An agent can
  neither give that answer nor read the address, and the address is in no log, journal, event's line, error or `Debug`
  text. Only `http`, `https` and `mailto` are opened, without a user's name, a control character or one that is not
  seen; the app itself connects to nothing. Of the characters that are not seen two kinds may be there, and neither in a
  host: the variation selector of an emoji, right after it, and the two joiners, which some scripts and emoji are
  written with. A `mailto` names a host after each `@`. A sandbox and a dry run open nothing. The window never holds an
  address: a link is drawn without one and followed by its number.
- **The question is seen before it is answered:** its title, the beginning of the address and both answers are in view
  whatever the address. The address scrolls, a stop of Tab when it is higher than its place, and breaks at any place
  in every script, so that no part of it is beside the view. While something of it is below the view, a line under it
  says so ("The address goes on below."), as a scroll bar may not be drawn. The ASCII form of a page's host stands
  outside of what scrolls, whole: one of more than 253 characters is refused. Those of a mail scroll after the address,
  each named once. Open takes a press that began on it half a second after the question was drawn or later, and no
  second press of a double one; a key held since before answers nothing. Letters written from right to left may be drawn
  in another order than they are read in, though the address is laid out from left to right: the host in ASCII is the
  one that tells where it leads.
- **Why:** an address may carry what the user did not mean to send, and lead to a place that only looks like the one
  they know; a file must not be able to reach out by being looked at.
- **Enforced by:** one function hands an address to another program, `MacDesktop::open_address`
  (`crates/macos/src/desktop.rs`), which asks `is_web_address` (`crates/core/src/address.rs`) again;
  `agent_may_answer` (`an_agent_never_opens_an_address`), `question_of` of `commander-control`
  (`the_question_of_an_address_names_none`, `answer_with_open_needs_the_user`); `desktop_for`
  (`app/tauri/src/desktop.rs`: `a_sandbox_opens_no_address`, `a_dry_run_opens_no_address`); the engine's
  `crates/engine/tests/it/viewer_links.rs`, and in the UI `a link has no address, whatever it is`, `useAnswerPress`
  (`app/ui/src/kit/answer-press.ts`, for a question whose model is `guarded`) and `app/ui/e2e/viewer-links.spec.ts`.

## The dry run's log

- **Rule:** a development build in a dry run writes one JSON line per operation or user command it was asked for to
  `NO_COMMIT/dev-runs/<run>.jsonl` at the repository's root: the operation (or the program, its arguments and its
  folder), the real paths it named and the reach's answer, never a file's contents. A release build writes no such log.
- **Why:** the log shows a developer what the build would have done; real paths are what it is for, so it stays on
  the developer's Mac.
- **Enforced by:** the log folder is given only by a debug build (`dev_runs_folder` in `app/tauri/src/lib.rs` is
  `None` in a release build, so no build machine's path is compiled into the release binary); `NO_COMMIT/` is
  git-ignored, so a log is never committed; the records (`DryRunRecord` and `ProgramRecord` in
  `commander-operations`) have no field for contents.

## A file's content and an agent

- **Rule:** no word of what a shown file holds reaches a connected agent or the debug journal. An agent is told the
  name, the mode, the viewer's notes, why nothing is shown and the place among the pictures; not the text, a cell, a
  key, a title, a property of the file, a preview, what was searched for or copied, or a link's address.
- **Why:** a file is opened for the user to read; an agent that drives the window has no need of its content, and a
  journal is kept on the disk.
- **Enforced by:** `viewer_of` of `commander-control` (`crates/control/src/tools/reads.rs`), which takes nothing of a
  body but why it failed (`viewer_of_takes_nothing_of_a_body`); the hand-written `Debug` of the bodies; the canary of
  `crates/e2e/tests/it/agent/viewer.rs` (`no_word_of_a_shown_file_reaches_an_agent`,
  `no_word_of_a_shown_file_is_in_the_journal`, `no_error_and_no_debug_text_holds_a_word_of_a_shown_file`).

## The debug journal

- **Rule:** the debug journal of the operations is off by default in every build. The user turns it on for one launch by
  "Write a debug journal of operations" in the Help menu (or the palette), checked while it is on; the switch is never
  stored, so it is off again at the next start. While it is on, each operation writes one file in
  `<data folder>/journal/` (`NNNNNN.jsonl`), `0600` in a `0700` folder, at most 20 files of at most 4 MiB, the oldest
  removed first. A line holds the operation's own paths as the user picked them, the system's answers (an `errno`, an
  error's kind), the ways chosen and the looks taken, and a counter, never a time; never a file's contents, a size,
  another name or a secret. The user reads it in any text editor; a connected agent reads it by `read_trace`, on or off
  (the files are the app's own, written only while the user had it on; a page says which by `on`), and can never turn it
  on. Nothing of it is sent. A path the system gives back of an open file (at a sync) is written only when it lies at or
  below a place of the run (its places resolved once, at the run's first sync written, so a run under `/tmp` keeps its
  paths); any other, such as a file another program moved away or the hidden temporary file beside a copy made under a
  new name, is written `elsewhere`, without its path. A run whose file cannot be made (the folder gone, the disk full, a
  rotation that failed) writes nothing.
- **Why:** the journal is for finding out why an operation did what it did; it names the user's own paths, so it
  exists only when the user asked for it, stays on the Mac and is bounded in size.
- **Enforced by:** `FileJournal` (`crates/store/src/journal.rs`: off when made, nothing on the disk before
  `set_on(true)`, the folder refused when it is a link or not a folder, the rotation that removes only its own files)
  and its tests (`crates/store/src/journal/tests.rs`: `nothing_is_written_while_off`,
  `a_journal_folder_that_is_a_link_is_refused`, `rotation_removes_nothing_but_journal_files`,
  `a_line_holds_a_counter_and_no_time`); `Engine::set_debug_journal`, called by the app's command
  `set_debug_journal` alone, and a new engine off (`crates/engine/tests/it/journal.rs`:
  `the_journal_is_off_at_every_start`); the agent's tools, none of which reaches the switch
  (`crates/e2e/tests/it/agent/trace.rs`: `no_tool_turns_the_journal_on`).

## Programs only the user set

- **Rule:** the app starts no program of its own. A user command runs only the program the user set, by its absolute
  path, with its arguments as a vector, never through a shell, so no argument is read as shell code and no program is
  looked up in `PATH`. Its first run, and its first after any change of the program, the arguments or the folder, asks
  first, naming the program, each argument and the folder (`program_question`). The list file of the selection
  (`selection.txt`) lives in the app's own data folder and is emptied after the run, whatever its end. A program never
  gets a path of a phone, in an argument, a variable, its folder or the list: it would take it for one of the Mac's.
- **Why:** a file manager that starts programs on its own, or lets a file's name turn into a command, could send the
  user's data anywhere or act on it unseen; a list of the user's paths left behind would keep them after the run.
- **Enforced by:** in the app, only `SystemPrograms` (`crates/system/src/programs.rs`) starts a program: `Command::new`
  of the absolute path it is handed, checked again before the start (the sandboxes' generator and the tests start fixed
  system tools by their absolute paths, and the sandbox cases run the case file's own `#!/bin/sh` scripts, written
  inside the sandbox's `home`, through `SystemPrograms` behind `GuardedPrograms`); the crate guard
  (`scripts/check-crate-deps.ts`) refuses `std::process` in a module and a program started by its bare name; the
  programs' port of every composition is `GuardedPrograms` (`commander-operations`), so a sandbox runs only a program
  inside its `home` and a dry run starts nothing; the engine asks unless the command's definition is in the trusted
  setting (`commands.trusted`), and empties the list through `SelectionList::clear` on every end of a run
  (`crates/engine/src/programs.rs`); only `FileSelectionList` (`commander-store`) writes the list. The engine refuses a
  command whose places are off the disk (`on_the_disk`, in the same file) before it asks or writes anything, and
  `invocation_of` leaves the other panel's folder out of the variables when only that one is off the disk.

## Phones

- **Rule:** a phone's serial number stays in memory. It is never logged, shown, stored, or put in an error, an event or
  a view. A zone's key, which a panel may store, holds a fingerprint of it: 16 digits of a hash of the vendor and the
  serial number, so the phone is found again. It is a fingerprint, not a secret: who has the phone can compute it. A
  phone without a serial number of its own gets a key for one plug alone, so what was kept for it never opens on another
  phone; a number of its hub's is not taken for its own.
- **What the fingerprint does not hide:** that two keys are of one phone, for as long as it has that serial number.
- **What is read unasked:** when a phone is plugged in the app opens it and reads its name, what it can do, and the
  names and the sizes of its storages, for its tabs; the storages again when the phone says that they changed. Nothing
  else is read by itself: no folder and no file before the user opens one. Nothing of it is written down.
- **What names a phone elsewhere:** the dry run's log has a phone's shown name before its paths, as it has the Mac's
  real paths ("The dry run's log"). The bytes recorded from the user's phone for the tests
  (`fixtures/mtp/recorded-*.hex`) have every text replaced by `x`s and every date by another one. The probes print
  numbers and fixed words, no text of a phone.
- **USB is no network:** the bytes go over the cable between the phone and the Mac, and nowhere else.
- **Why:** a serial number names one device, and so its owner, for good.
- **Enforced by:** `UsbPhone`'s `Debug`, which prints `[serial]`; the client reads the number past in the phone's own
  info and never keeps it; nothing of `nusb` is formatted with `Debug`; the canary tests
  (`the_key_never_holds_the_serial_number` in `crates/mtp/src/zones/keys.rs`,
  `no_zone_and_no_debug_text_holds_the_serial_number` in `crates/mtp/tests/it/zones.rs`,
  `no_event_or_snapshot_holds_the_serial_number` and `no_folder_of_a_phone_is_read_unasked` in
  `crates/e2e/tests/it/phones/mod.rs`).

## Disks

- **Rule:** the source of a network mount (`//user@server/share`) names a user and a server: it is dropped where the
  mount table is read, so it is never kept, logged, shown or put in an error or a `Debug` text. The id of a network
  volume is its mount point, and its `Debug` prints `[disk]`.
- **What is read unasked:** of every volume its name, what kind of disk it is on (with the model, to tell a disk image)
  and where and how it is mounted, from what the system keeps in memory, and its free and total space, which the system
  may ask the volume for. No folder or file on it is opened. It stays in memory; serial numbers are not read.
  The free space is what macOS calls available (`volumeAvailableCapacity` of the volume's root, what Finder shows),
  else `statfs`'s. Whether macOS asks the user for access because of it is not measured; plan 022,
  step 06/03 sees it on a real stick. If it does, the space of a removable or a network volume is read only after
  its first opening, and the design is changed first.
- **What stays in memory:** the names, sizes and dates of the folder of each network volume that was listed last, so
  that a volume that does not answer can show them (`State.last_listings`, plan 022). They are dropped when the volume
  goes and at the quit, and are never written to disk, logged or sent.
- **What macOS asks the user:** once each, before the app first reads a folder of a removable and of a network volume.
  The reason it shows is the app's, the same sentence for both (`app/tauri/Info.plist`,
  `NSRemovableVolumesUsageDescription` and `NSNetworkVolumesUsageDescription`): "To show and copy the files on this disk
  when you open it." Whether it asks, and when, is looked at on a real stick in plan 022, step 06/03.
- **No connection of its own:** a share is mounted by macOS, with macOS's connection; the app opens none to reach it,
  and reads its files as those of any other volume ("The network only for what the user set up").
- **What the probe prints:** fixed words and numbers alone; the descriptions recorded for the tests (`fixtures/disks/`)
  hold those words, the label written `DISK`.
- **Why:** a share's address names a person and a place of theirs, and a disk's label is the user's own text.
- **Enforced by:** `short_name` (`crates/macos/src/ffi/disks.rs`), which keeps the name of a `/dev/` source alone, and
  its test `the_source_of_a_network_mount_is_not_kept`; `DiskId`'s `Debug`
  (`a_mount_point_is_not_in_the_debug_text_of_an_id`, `crates/core/src/disks.rs`); the type of the probe's lines, which
  has no place for another text (`no_text_of_a_disk_is_in_its_line`, `crates/macos/src/disks/probe.rs`);
  `the_reasons_for_the_access_to_disks_are_not_empty` (`app/tauri/tests/config.rs`).

## Secrets typed in a dialog

- **Rule:** a value typed in a secret field (a password) is never logged, journaled, put in an event, a view, a
  refusal, a golden file or a panic message, and the app keeps it only while the asker uses it.
- **Why:** a password on disk or in a log outlives the moment it was typed for.
- **Enforced by:** `Secret` (`crates/core/src/secret.rs`: no `Serialize`, no `Display`, a `Debug` that hides it,
  `expose` the one reader), a secret field's view with no value, the canary tests of `secret.rs` and the engine's test
  `no_event_carries_a_secret` (`crates/engine/tests/it/questions.rs`: no event, refusal or snapshot carries the typed
  secret), the sandboxes' runner (`crates/e2e/tests/it/sandboxes.rs`: an `answer` step writes a secret `<secret>`, and a
  golden file or report that holds a value the case typed into a secret field fails the case:
  `a_secret_that_reaches_a_golden_fails_the_case`), the demo's form, whose result never shows the password nor its
  length, and the UI, which drops what was typed once its question closes and never writes a secret into a DOM
  attribute (`app/ui/src/themes/modern/question.test.tsx`). It is not zeroed in memory when dropped
  (no new dependency, design call 14).
