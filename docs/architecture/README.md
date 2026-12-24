# Architecture

The crates, the layers and the data, as built by plan [002](../plans/002-base-architecture/readme.md) on the
skeleton of plan [001](../plans/001-repository-setup/readme.md): a core with no IO, everything outside it behind
ports, adapters injected by a thin shell, a typed IPC to an interface that only draws. The design and its decisions:
[`../plans/002-base-architecture/00-design.md`](../plans/002-base-architecture/00-design.md). Plan
[003](../plans/003-base-ui/readme.md) added the volumes and their space, the row window, going up and the modern
kit's window and settings screen ([`../plans/003-base-ui/00-design.md`](../plans/003-base-ui/00-design.md)). Plan
[004](../plans/004-sandbox/readme.md) added the reach of the file operations, the dry run and the sandboxes
("Development builds and sandboxes"). Plan [006](../plans/006-dialogs/readme.md) added the questions. Plan
[005](../plans/005-first-operations/readme.md) added the first file operations: the executor on its three ports (the
Trash, the copier, the volumes), the single deletion point, `commander-macos` and the module `file-operations`
([`../plans/005-first-operations/00-design.md`](../plans/005-first-operations/00-design.md)). Plan
[023](../plans/023-android-devices/readme.md) added the phones: `commander-mtp`, the joined zones and the second
executor ("Phones", "Modules and operations";
[`../plans/023-android-devices/00-design.md`](../plans/023-android-devices/00-design.md)).

## Layers

```
app/ui (React): ipc → state → logic → kit ← themes/<name>; app/ composes them
      │  ▲
      │  └──────── events (one channel, one `Event` union) ─────────┐
      ▼  typed commands (generated types), `Result<_, Refusal>`     │
app/tauri (commander-app): sixty-three one-line commands, the composition root, the event forwarder, the native bar,
      │    the scheme `view` (the bytes of the file shown) and the navigation hook,
      │    the listener an agent connects to (agent ─ stdio ─ commander-control-bridge ─ socket ─ the app)
      │                                       └─ commander-control: a session's tools, played by its `Player`
      ▼
commander-engine: the module registry, the event bus, the zones and the panels' model, settings in memory,
                  the merged dictionary, one operation at a time
      │  ports (traits of commander-core), injected as `Ports`
      ├────────────────────┬──────────────────┬─────────────────────┬──────────────────────┐
      ▼                    ▼                  ▼                     ▼                      ▼
  Zones, FolderSource    Clock              SettingsStore         Operations             modules/*
  commander-system       commander-system   commander-store       GuardedOperations      one crate each,
  (the startup disk,     (SystemClock)      (settings.json in     (the reach) in front   behind `Module`
  the volumes,                              the data folder)      of the Executor
  local folders)                                                  (commander-operations)
                                                                        │  DiskPorts (traits of commander-core)
                                                                        ├── Trash: MacTrash | SandboxTrash
                                                                        │          | RefusingTrash
                                                                        ├── Copier: DiskCopier
                                                                        └── Volumes: LocalVolumes

                                                                  ZoneOperations: the ZoneExecutor
                                                                  (commander-operations), beside the two
                                                                        ├── ZoneReach: the same reach and a ZoneRule
                                                                        ├── DiskPorts, for a side on the disk
                                                                        └── Zones::files, for a side off it

commander-engine ──► commander-content ──► commander-core, its one edge
                     (what a file is by its bytes; pure, no IO)

commander-engine ──► commander-markdown ──► commander-core, its one edge
                     (a Markdown text as a typed document; pure, no IO)

commander-engine ──► commander-html ──► commander-core, its one edge
                     (an HTML text without what runs, sends or loads; pure, no IO)
```

- **The engine depends on the core and, for the viewer, on `commander-content`** (what a file is, by its bytes)**,
  `commander-markdown`** (a document of its text) **and `commander-html`** (a page made safe), which are pure:
  everything it needs from outside is a port (a trait)
  in `commander-core`, implemented in another crate and injected by the app: `Engine::new(registry, Ports { zones,
  clock, operations, zone_operations, settings, programs, selection_list, keyboard, recent, navigation, content, journal
  }, EngineConfig { home, applications })`;
  `clock` gives whole seconds and, for throttling, milliseconds (`Clock::millis`);
  `zone_operations` is `ZoneOperations`, the operations that touch a zone off the disk ("Zones"; `ZoneExecutor` in
  `commander-operations`, `NoZoneOperations`, which refuses every run, in tests without such a zone); `programs` is
  `Programs`, the user's programs (`SystemPrograms` in `commander-system` behind `GuardedPrograms`, the reach in front
  of every program, in `commander-operations`); `selection_list` is `SelectionList`, the list file of a user command's
  selection (`FileSelectionList` in `commander-store`); `keyboard` is `KeyboardSettings`, the system's function-key
  preference (`MacKeyboard` in `commander-macos`); `recent` is `RecentStore`, the remembered lists (`FileRecentStore` in
  `commander-store`, `MemoryRecent` in the tests); `navigation` is `NavigationStore`, the session kept between launches
  and the user's favourites (`FileNavigationStore` in `commander-store`, `MemoryNavigation` in the tests); `content` is
  `ContentSource`, the reads of a file on the disk (`crates/core/src/content.rs`; `LocalContent` in `commander-system`,
  one adapter for the zones on the disk, `FakeContent` in the tests), each opened to read alone, never through a link
  (`O_NOFOLLOW`), never waiting on a pipe, and closed before it answers: `read_head`, the start of a file; `facts`, what
  the system says of a file, a folder or a link without reading it (anything else is `NotAFile`), with the `FileStamp`
  that tells it from another; `resolve`, the path behind every link (`NotFound` for a link to nothing and for a loop);
  `read_at`, a part of the file a stamp was taken of (`Changed` for another file, a shorter one or one written over; one
  that grew is read and says so); `read_below`, a whole file below a resolved folder, each part opened from the one
  above it (`Outside` for an absolute path, `..`, an empty part or a link anywhere, also above the folder,
  `TooLarge` above its limit, `Failed` once its token is cancelled; with `InTheCloud::Refused` each part is looked at
  before it is opened, and one that is not on this Mac is `NotFound`); `previews` is `Previews`
  (`crates/core/src/previews.rs`), the pictures the system makes: `picture`, the bytes in, a PNG out, upright and no
  longer than the side asked for, with the sides of the original; `thumbnail`, the system's picture of a file by its
  path, waited for at most `PREVIEW_WAIT` (5 s) and given up at a cancel, then `Silent` (`MacPreviews` in
  `commander-macos`, `FakePreviews` in the tests); `desktop` is `Desktop` (`crates/core/src/desktop.rs`), what the user
  asks of the Mac, today the clipboard, the browser and the Quick Look panel (`show_quick_look`, `close_quick_look`),
  and `default_app`, the name of the app that opens a file, `None` when macOS knows none: `AppDesktop` of the app over
  `MacDesktop` in `commander-macos` (in a development build behind `desktop_for`, which opens no address), `FakeDesktop`
  in the tests; `journal` is `Journal` (`crates/core/src/trace.rs`), the debug journal's switch and reader: the app's
  `FileJournal` (`commander-store`), off at every start, `NullTrace` (never on) or `RecordingTrace` in the tests. Tests
  inject the fakes of `commander-testing`.
- **Events, not polling**: the engine streams typed events to the UI through one channel; a command returns at once.
- **The UI's way to a phone is the disk's**: the same commands, the same events, the same questions. It draws a zone's
  notice and shortens the halves of its name; it has no other rule for a phone.
- **No async runtime in the core**: `std::thread` and `std::sync::mpsc`; Tauri's runtime stays in the shell.
- **The app composes from injected paths**: `compose(Paths { data_folder, home, applications }, Host { disks, space,
  slow, clock, volumes, keyboard, programs, previews, desktop, usb, phone_rules }, Mode)`. The binary builds the real
  places once in its setup (`Places`); the shell's tests pass fixture folders, a fake clock, a fixed keyboard, fake
  programs, disks in memory (`HostDisks::Simulated`) and a USB bus in memory only (`Usb::Simulated`), so no test reaches
  the real home, the real data folder, the Mac's disks or a phone, and none starts a program. `HostDisks::Real` and
  `Usb::Real` are made by `Host::system` alone, which only the setup calls; disks that cannot be read stop the start.
- **The disks behind the zones**: `LocalZones` (`commander-system`) lists what the port `Disks` (`commander-core`,
  `crates/core/src/disks.rs`) knows, and reads each volume's space through the port `SpaceProbe` (`Host.space`,
  `SystemSpace` in the app). `Host.disks` is `HostDisks::Real` (`MacDisks`, `commander-macos`) or
  `HostDisks::Simulated` (disks in memory, `FakeDisks` in the tests); `compose` puts `GuardedDisks`
  (`commander-operations`) in front of it, so every eject, unmount and mount passes the build's `DiskRule` ("Development
  builds and sandboxes"), and `LocalZones` gets the guarded one. `Paths` names no volumes folder and no startup disk:
  the startup disk is the one `Disks` lists as such, and nothing reads `/Volumes`. `Host.slow` (`SlowLimits`) is the
  limit of a network volume's listing.
- **The executor behind the guard in every mode**: `compose` puts `GuardedOperations` in front of the `Executor` on
  the same reach (`GuardedOperations::new(reach.clone(), Arc::new(Executor::new(reach, ports)))`), so every path is
  checked by the reach before the executor runs and each act's path is admitted again right before it; the ports are
  the Trash of the mode (`app/tauri/src/compose/trash.rs`), `DiskCopier` and `Host.volumes`. A dry run is answered by
  the guard itself and never reaches the executor. The programs' port is `GuardedPrograms` on the same reach in
  front of `Host.programs` (`SystemPrograms` in the app).
- **A second executor beside the guarded one**: an operation with a side off the disk goes to the `ZoneExecutor`
  (`crates/operations/src/zones.rs`), on the same reach and the same ports for its side on the disk. It has no guard in
  front: it answers the dry run itself, and admits each path through `ZoneReach` right before its act. A path of a zone
  off the disk never reaches the disk's executor.

## Crates

How to add a module (a feature crate): [`modules.md`](./modules.md).

| Crate                   | Folder              | Status        | Responsibility and API                                                                                                                                                                                                                                                                                                                                                                                                    | May depend on |
| ----------------------- | ------------------- | ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------- |
| `commander-core`        | `crates/core`       | built         | types, ports and contracts, no IO: ids, `Text` and the core's text catalog, `Locale`, `Dictionary`, zones (`JoinedZones`), `FolderSource`, `Trash` (with `TrashError`), `Copier` (with `CopyError`, `Metadata`, `MetadataFacts` and the pure `Kept::of` comparison of what a copy kept), `Volumes` (a folder's device now, never through a link, whether its volume has `._` files, whether it is read only, whether another volume is mounted at a folder, with `VolumeFacts`, what a volume keeps of a file, `VolumeKeeps`, and the pure `DestinationLimits` check), `PanelView`, the navigation (`PanelFilter`, `History`, `Place`, the path of Go to folder and its completion, `PickerView`, `Favourites`, `KeptSession` and the port `NavigationStore`), `Module`, `Operation`, settings, `Event`, `Refusal`, the files of a zone off the disk and what they say (`ZoneFiles`, `ZoneFacts`, `ZoneItem`, `ZoneError`), the port of the operations on them (`ZoneOperations`, `ZonePlaces`), the sandbox marker, the USB ports (`UsbBus`, `UsbLink`, `UsbEvents`; `UsbPhone`, whose `Debug` hides the serial number), the ports of the disks (`crates/core/src/disks.rs`: `Disks`, `DiskInfo`, `VolumeKind`, `ZoneAct`, `DiskError`, the pure rule of a volume's kind, `DiskDescription::kind`, and `SpaceProbe`, the space of a volume), who answers a question (`agent.rs`: `Answerer`, `AgentPlace`, the pure `agent_may_answer`, the session's view `AgentView`), the port of the pictures the system decodes (`Previews`), the port of what the user asks of the Mac, the clipboard, the browser, the Quick Look panel and the app of a file (`Desktop`), the port of the reads of a file (`ContentSource`), the types of a shown document (`Document`), `read_address`, the one reader of what an address written in a shown file means                                                                                                                                                                        | —             |
| `commander-content` | `crates/content` | built | what a file is by its bytes; pure, no IO: the trait `Bytes` (a file's bytes by place, a `Vec<u8>` among them) and `detect` (`FileKind`, `PictureKind`, `HEAD_BYTES`): the magic bytes first, then text or not, then, among the kinds of text alone, the name; `picture_size`, the sides a picture's header says, without decoding it, and `picture_quarter_turned`, whether its EXIF orientation swaps them; for a text `guess_encoding` and `TextEncoding` (the encodings of `ENCODINGS`), `rows_from`, `rows_before` and `row_start`, its rows from any place of a file of any size, a long line cut by the bytes near the cut alone, `text_of_xml`, an XML text as a browser decodes it, `Blocks`, which makes their small reads few large ones, and `LineIndex`, the line ends before each MiB, which numbers the lines; `language_of`, the language a source text is written in (`LANGUAGES`), by its name or its `#!` line | core |
| `commander-html` | `crates/html` | built | an HTML text written again without anything that runs, embeds, sends or loads from the web; pure, no IO: `make_safe` gives a `SafePage`, the page, the addresses of its links to the web, each written in the page as a number, and the counts of what was left out; the page is written anew from the tokens of `html5ever` and no piece of the text is copied, so what is written is read in one way, whatever a browser makes of the text; what CSS asks for stays, as the policy of the answer is the barrier there; a call of the tokenizer cannot be stopped, so the attributes of a tag are counted before it reads them (`PAGE_ATTRIBUTES`), and a page deeper than `PAGE_DEPTH` is refused; `check_svg` says whether a browser may be given an SVG file, by what its `use` elements copy, its markers and the files inside it, read by the events of `quick-xml`, and `check_style` the same of a style sheet with an SVG in an address | core |
| `commander-macos`       | `crates/macos`      | built         | the only crate with `unsafe` (in its private `ffi`, one operation per block): the macOS calls `rustix` lacks, behind safe functions: `available`, the capacity macOS calls available, what Finder and `df` show (`None` when it fails or says 0), `path_limits` (`PathLimits`: a volume's name length, case sensitivity, file size bits, and whether it keeps permissions and extended attributes, from its capabilities by `fgetattrlist`, `None` when it does not say), `keeps_extended_attributes` (that one capability alone, of an open folder) and `keeps_extended_attributes_at` (by the path, `getattrlist`, for a folder that can be entered but not read), `copy_acl`, `acl_text`, `acl_text_of`, `set_created`, `set_flags`, `is_locked`, `UF_IMMUTABLE`, `effective_uid`, `MacTrash`, the system's Trash with Put Back (`NSFileManager`, through `objc2-foundation`, on the path's exact bytes), composed by the app in a release build only, `MacKeyboard`, the function-key preference (`NSUserDefaults`), `local_time_to_utc`, a local time as a moment by this Mac's time zone (`None` for an hour the clocks skip), `composed`, a name in its composed form (NFC), `owner_names`, the names of a user and a group by their numbers (the number itself for one the system does not know), `is_dataless`, whether a file's flags say that its content is not on this Mac, and `MacDisks`, the core's `Disks`: the mount table, each volume with its UUID once its description is in, kept true by the notices of DiskArbitration on the thread `commander-disks`, a list in memory that never waits for a disk; its `act` ejects and unmounts through `NSFileManager` and mounts through DiskArbitration (`ffi/acts.rs`, the only file that may), never by force and never one of the Mac's own disks, an unmount only while the mount at the root is still the one listed, waited for at most 60 s with the token looked at every 250 ms, and makes the list anew before it returns; its `ffi` reads the mount table (`getfsstat`, never waiting for a volume), hears DiskArbitration (`DASession`, `DADisk`), unmounts through `NSFileManager`, mounts through `DADisk`, and names a process's program (`proc_name`); and `MacPreviews`, the core's `Previews`: the pictures `ImageIO` decodes, each call in its own autorelease pool, and the thumbnails of `QLThumbnailGenerator`, whose answer comes on a thread of the system's into a channel with room for one, so a late or a second one is dropped; and `MacDesktop`, the core's `Desktop`: the clipboard, written and never read (`NSPasteboard`), and the browser (`NSWorkspace`, the one place that hands an address to another program) and the Quick Look panel (`ffi/quick_look.rs`), on the main thread, and the app that opens a file (`NSWorkspace`, `NSFileManager`), asked on the caller's | core          |
| `commander-markdown` | `crates/markdown` | built | a Markdown text read into the core's typed `Document`; pure, no IO: `read_markdown` gives a `Read`, the document and the addresses of its links and images, which stay as they are written, by their number (`read_address` of the core tells what each means); `pulldown-cmark`'s events go through one loop with a stack of our own, so nothing is deeper than `MARKDOWN_DEPTH`; of raw HTML seven tags become nodes, any other is text; the front matter is read by our own code; a call of the parser cannot be stopped, so what would make it slow is cut off before it runs (`MARKDOWN_NESTING`), and a document with more than `MARKDOWN_BLOCKS` or `MARKDOWN_INLINES` is cut | core |
| `commander-mtp`         | `crates/mtp`        | built | the client of the phones' file protocol (MTP) and the only crate that reaches USB: `NusbBus`, the core's `UsbBus` through `nusb` (it lists the phones without opening them, claims one interface and never takes it from its holder, every wait limited) and `PhoneZones`, the core's `Zones` of the phones plugged in, composed by the app, each storage's folders found by the phone's handles, which every listing asks anew, and its files read, written, removed, renamed, moved and copied within the phone for the operations (`PhoneFiles`, its requests in `acts.rs`); inside, the protocol's codes, values, containers, datasets and property lists, where no length or count of a phone is trusted, and the rules of a phone's names and dates; what it needs of the Mac is injected (`HostRules`) | core          |
| `commander-operations`  | `crates/operations` | built         | how far the operations may reach: `SandboxRoot`, `Reach` (strictly inside a sandbox's `home`), `Admitted`, the dry run (`DryRun`, its JSON-lines log), `SandboxTrash` and `RefusingTrash`, two adapters of the core's `Trash` port (the sandbox's admits the item and its place through `Reach` and renames through the single deletion point, exclusively, numbering with the core's `free_name`; a FIFO, socket or device is refused), the single deletion point (`deletion.rs`, the only code that removes, replaces or renames onto a name, on `Admitted` paths: the exclusive rename, the atomic swap of a Replace, the plain rename onto an empty file of ours where the exclusive one is missing (FAT, exFAT) and a Replace by three renames where the swap is (FAT, exFAT, HFS+), the removal of a file, a link or an empty folder, the one call of the Trash; and four functions on the files of a zone off the disk, on `ZoneAdmitted` tokens), `ZoneReach` (the disk's `Reach` joined with a `ZoneRule` for the zones off the disk; hands out `ZoneAdmitted`, the token of one zone and one item or new path), the `ZoneExecutor` (`zones.rs`, `zones/`: the operations with a side off the disk, each side through its `ZoneFiles`, with the questions and the lines of the disk's: every operation but a delete to the Trash, which is refused, and the dry run of each), `DiskFiles` (`zones/`, the Mac's disk as one more `ZoneFiles`, for a run whose other side is a zone off the disk: each path admitted by `Reach` right before its act, built on the executor's own `walk::look`, `protection_of`, `clear_lock` and `restore_flags` and on the deletion point; an item's id holds its last status change, and a written file is on the disk for good before it is called written), `GuardedOperations` (the operations port that puts every path through the reach before the executor), `GuardedPrograms` (the programs port: the reach in front of every program, its folder and its path arguments; a dry run logs a `program` line and starts nothing), `GuardedDisks` (the disks' acts behind the build's `DiskRule`: none in a dry run, disk images alone in a sandbox on the Mac's disks, every one of a test's disks or of a release build), `DiskCopier` (the core's `Copier` through `rustix` and `commander-macos`: the APFS clone, the data in cancellable 1 MiB blocks created exclusively, each kind of metadata on its own, the flags, the read-back and a reader past the cache, never following a link), the executor's frame (`Executor` on `DiskPorts`: the Trash, the copier and the volumes; the phases told in the progress; each act's path admitted again right before it): a new folder and a new file (the name asked with the start name proposed, checked against the volume's limits, created exclusively and never replacing, asked again when taken meanwhile) and the delete (to the Trash without a walk, each item checked again before its act; a Trash that cannot take an item asks the no-Trash question, default Cancel, for it and every item left before any permanent delete; permanently, the walk (`walk.rs`, never following a link, a FIFO never opened, a folder at which another volume is mounted listed as `Mounted` and never entered nor removed) removed post-order, a folder only when nothing is left in it, not even a `._` file, a locked item never unlocked, a permission error asked) and the copy (planned and confirmed, then each item written under a hidden temporary name, checked by size or by its BLAKE3 hash read back, renamed into place exclusively, its metadata read back; a link as a link; a folder made `0700` while filled; the conflicts asked, a protected item first, and Replace, Keep both, Rename the existing and Resume applied), the move (within a volume by an exclusive rename, across volumes as a copy whose source is removed only after its copy is checked), the rename and the copy under a new name; the `._` files of FAT and exFAT (`sidecar.rs`: the marks of `x` in `._x` go with `x` and are left out of a walk, a `._x` that lies alone is looked for before `x` is made and never lost, one without marks is an item of its own); the app composes the executor behind the guard in every mode | core, macos   |
| `commander-system`      | `crates/system`     | built         | the safe adapters of the system: `LocalZones` (the zones of the core's `Disks`, each volume's space read on a thread `commander-space` (`spaces.rs`); no folder is watched), `LimitedSource` (a network volume's listings, each on a thread `commander-slow-listing`, refused after a limit), `SystemSpace` (a volume's space: the capacity macOS calls available, else `statfs`; one rule, `free_on`, for the tab and the copy's question), `LocalFolderSource` (on a volume with `._` files, a `._x` that holds the marks of its `x` beside it is never listed, also with hidden files shown; a lone one is; the names' rule is the core's `sidecar_names`, which the operations use too), `LocalContent` (the reads of a file: its start, a part of it, one below a folder, and its facts; never through a link, and nothing stays open between two), `LocalFolderSource::is_folder` (by `symlink_metadata`: a link is no folder; nothing there, or a file in the path, `NotFound`, but `Failed` right below a link; only `NotFound` marks a picker's folder missing or removes a favourite) and `real_path` (by `realpath`: the names as the disk has them, the links resolved; a link to a file stays that link), `LocalVolumes` (a folder's device by `lstat`; whether a volume is read only by one `fstatfs`; a volume's file system, free space, limits, what it keeps and whether it has `._` files; whether another volume is mounted at a folder, by `statfs` of the folder and the item it names, asked only when the folder's device is not that of the folder it is in), `SystemClock`, `SystemPrograms` (a user command's program run with `std::process` by its absolute path, the argument vector as given, never through a shell; the shown output cut at 64 KiB a stream)                                                                                                                                                                                                                                                                               | core, macos   |
| `commander-store`       | `crates/store`      | built         | the only crate that touches the app's data folder: `DataFolder`, `FileSettingsStore`, `FileSelectionList` (`selection.txt`, the list file of a user command's selection), `FileRecentStore` (`recent.json`, the remembered masks), `FileNavigationStore` (`session.json`, the navigation kept between launches, and `favourites.json`, the user's favourites), `FileJournal` (`journal/`, the debug journal)                                                                                                                                                                                                                                                                                       | core          |
| `commander-engine`      | `crates/engine`     | built         | `Engine` (one method per command, `subscribe`, `shutdown`), `Registry`, `EventBus`, `Ports`; its workers: the zones' reader `commander-zones` (`zone_worker.rs`), the acts on a zone `commander-zone-act` (`zone_acts.rs`, with `Readers`, `readers.rs`), the listings, sizings, counts and list reads, the completions of a typed path `commander-completion` (`navigation/go_to.rs`), the look of an open history or recent picker `commander-picker` (`navigation/pickers.rs`: never under the lock, never on a phone or a network volume), the writer of the session kept between launches `commander-session` (`navigation/saver.rs`: the latest session alone, after every landing and once more at the shutdown, which waits for it at most 5 s; never under the engine's lock, whose holder only replaces the session waiting), the look at the favourites' folders `commander-favourites` (`navigation/favourites.rs`: at the start and when a zone comes, `is_folder` of each folder of a ready disk zone surely its volume, never under the lock, never on a phone); the viewer of a file `commander-viewer` (`viewer.rs`, `viewer/`), the count of a text's lines `commander-viewer-index` (`viewer/lines.rs`) and the search in a text `commander-viewer-find` (`viewer/find.rs`), and what follows the cursor for the quick view `commander-quick-view` (`viewer/quick.rs`); an agent's session (`agent.rs`: the switch, the session's lines, the agent's answers checked and kept for the report, `Engine::agent_may`, the rule asked of the shown question; `Engine::answer_as`, the one path of every answer, the user's (`answer_question`) and the agent's) and the reads of every reader but the UI (`Engine::peek`, the snapshot without recording the menus sent, `Engine::agent_session`, `Engine::rows`, rows read without moving the panel's window), and `Engine::activate_panel_again`, the player's barrier | core, content |
| `commander-control`     | `crates/control`    | built         | the control of the running app by an agent: `Player`, which plays the engine's commands as a person would and waits for their end (the sandbox runner of the e2e tests plays its cases through it, writing its lines as its `Witness`); the Model Context Protocol (MCP)'s messages, JSON-RPC 2.0 one per line (`protocol.rs`), the tools and their schemas (`tools.rs`), each call a line of the session in the window (`agent_note`); the reads in the window's words (`words.rs`, `tools/reads.rs`); the acts (`tools/acts.rs`, `answer.rs`, `wait.rs`) played through `Player`, each closed by its end and the barrier and answered with the acted result (`done`, or `running` when its end did not come within the session's guard, nothing undone; the question shown after it, the report of an operation that ended during it), a name refused before the engine when no row shows it (`tools/refused.rs`); a call on a session the engine already ended refused `disconnected` before anything is read or played; every text an agent gives (a detail of its line, the name or command in a refusal) kept to its first 200 characters and `…` (`AGENT_TEXT_CHARS`, `agent_text` in the core); its reads through `Engine::peek`, which leaves the menus last sent to the UI as they are; `Session` and `serve` on a stream it is given; the bridge (`src/bin/bridge.rs`); only the app and the e2e tests depend on it | core, engine  |
| `commander-module-<id>` | `modules/<id>`      | built         | one feature behind `Module`; never knows another module (`demo`: development only, registered in a debug build; `file-operations`: registered in every build; `hotkeys`: owns the keymap, no action, registered first in every build; `commands`: owns the user commands, no action, registered in every build after `file-operations`)                                                                                                                                                                                                                                                                                                                                        | core          |
| `commander-testing`     | `crates/testing`    | built         | fixture trees, `TreeSnapshot`, the fakes of every port (the disks, `FakeDisks`, and their space, `FakeSpace`, phones that answer on the wire, `FakePhone` and `FakeUsbBus`, a zone's files in memory, `MemoryZoneFiles`, and the navigation kept in memory, `MemoryNavigation`, among them), `ModuleHarness` and `check_module` (dev only)                                                                                                                                                                                                                                                                                                                     | core          |
| `commander-sandbox`     | `crates/sandbox`    | built         | development only: the case files, their checks and the generator (the locked flag of a case's file comes from `commander-macos`); a dev-dependency of `commander-e2e` alone                                                                                                                                                                                                                                                                                                               | core, macos |
| `commander-e2e`         | `crates/e2e`        | built         | end-to-end and golden tests of the core (tests only)                                                                                                                                                                                                                                                                                                                                                                      | anything      |
| `commander-app`         | `app/tauri`         | built         | the composition root: `compose` (`Paths`, `Host`, `HostDisks`, `Usb`, `Mode`, `Composition`), the phones among the zones, the modes, the Trash of each mode, the modules, the commands, the event forwarder, the listener an agent connects to and the Help menu's switch (`control.rs`, `control/`: `SocketPlace`, `AgentControl`, `AgentSwitch`, `serve_on`), the scheme `view` (`view_channel.rs`: `ViewChannel`), the navigation hook (`links.rs`)                                                                                                                                                                                                                                                                         | anything      |

The "May depend on" column lists normal dependencies; `commander-testing` is allowed as a dev-dependency of any crate,
and a module never depends on another module. The column is the constant `TABLE` (and `MODULE_ALLOWED`) of
[`scripts/check-crate-deps.ts`](../../scripts/check-crate-deps.ts), which reads `cargo metadata` and fails on any edge
outside it and on a crate that is not in it (`npm run check:crate-deps`, in the pre-push hook and CI). The guard also
fails on a crate root without `#![forbid(unsafe_code)]` (every crate but `commander-macos`), on a module that reaches
`std::process` or `std::env` or has a build script, on code of `crates/` or `modules/` that starts a program by its
bare name, and on a crate other than `commander-app` and `commander-e2e` that depends on `commander-control` (a normal,
dev or build dependency): only the app and the e2e tests depend on it.

Rules of the layout:

- The core crates know nothing about Tauri; the shell knows nothing about the core's internals.
- Only one place deletes a file: the single deletion point of the file operations, enforced by Clippy's
  `disallowed-methods` (`clippy.toml`) and the allowlist guard of `scripts/check-crate-deps.ts`
  ([`../restrictions/deletion-safety.md`](../restrictions/deletion-safety.md)): `crates/operations/src/deletion.rs`.
- Only `commander-mtp` reaches USB: `deny.toml` refuses `nusb` under any other crate.
- The home folder is looked up once, in the app's setup (`clippy.toml`); everything else gets its roots injected, so a
  test never reaches the real home.
- **A part of a feature gets a crate of its own when it brings a heavy dependency of its own or a large suite of tests
  of its own** (a Markdown parser, an HTML sanitiser, an archive format), so a change to it builds and tests only it and
  the crates that depend on it (the pre-push hook runs only those, `scripts/test-affected.ts`). A part without either
  stays a module of its crate: every crate costs a test binary to link, a row in the table above and in
  [`../dependencies.md`](../dependencies.md). A change to `commander-core` runs every crate, whatever the split (the
  user, 2026-12-11).

## The core's model

### Zones

A zone is a place the user's files live in, shown as a tab at the top of each panel: the startup disk first, then the
mounted volumes, then the phones' storages, later servers. The `Zones` port lists them (`ZoneInfo`), gives the
`FolderSource` of each and calls a watcher when the list may have changed; the engine numbers them (`ZoneId`, for the
session) and sends `ZonesChanged` with a `ZoneView` per zone (its kind, its name, its free and total space when it can
say, the `parts` of the name of a phone's storage, the `notice` that says why it cannot be used now, and what a
`volume` is). Opening a
zone is a command (`open_zone { panel, zone }`), never a path from the UI: it opens the other panel's folder when the
other panel is in that zone (the folder it shows, or the one it is going to while it loads, even a folder that failed:
then the open fails as any other), also when the clicked panel is already in the zone; otherwise the home folder on
the startup disk and the root on another zone (the user, 2026-12-09). A zone that disappears moves the panels
that show it to the startup disk's home, with the core's text saying why. A panel that only waits for an open of a zone
that disappears keeps its folder: the open runs on and ends in its source's own words, or as "gone" when it listed all
the same or was not answered (`end_listing`).

The app joins two parts by `JoinedZones` (`crates/core/src/joined_zones.rs`): their lists one after the other, a key
belonging to the first part that lists it, and files given only by the part that gives the key's source, so a key of the
disk never gets a phone's files. `PhoneZones` is the second ("Phones"): a phone is browsed through its `FolderSource`
(`PhoneFolders`), one listing per folder, as a disk is. The first, `LocalZones` (`commander-system`), reports what
the port `Disks` lists: the startup disk, then every mounted volume, wherever it is mounted, then the volumes that are
not mounted. Servers are a plan of their own.

- **Who reads the zones**: one worker of the engine, `commander-zones` (`crates/engine/src/zone_worker.rs`), from the
  engine's start to its shutdown. The adapters' watcher and the end of each listing only wake it (`ZoneWakes`) and
  return at once, so a watcher may be called on any thread, also under a lock of the engine's, and no thread of an
  adapter ever holds the engine. A wake is taken before the look: many wakes before it are one look, one that comes
  during it is one more. A look that panics ends alone. `Workers::wait` waits for the looks asked for and under way,
  never for the thread that sleeps; a quit waits for a look that hangs inside the engine's 5 s and leaves it then.
- **The order of the events**: a listing's panel first, then, only when a zone's view differs, `ZonesChanged` and the
  panels that went home or whose zone's space changed. So a volume pulled out during its own listing is told in two: the
  panel as its listing ended, a moment later the panel at home.
- **The disks** are `MacDisks` (`commander-macos`) in the app: a list in memory, so which volumes there are and whether
  one has a source is told without reading a path. No folder is watched and nothing polls: `MacDisks` hears the system
  on its thread `commander-disks` and calls the engine's watcher there, with no lock held. When it cannot hear, the
  volumes stay listed as they were at the start, and one line on stderr says so.
- **The space** of each volume is read beside the list (`crates/system/src/spaces.rs`), through a `SpaceProbe`
  (`SystemSpace` in the app), on a thread `commander-space` of its own that ends with its answer. Nobody waits for it,
  not at the start nor at the quit, so it has no limit: the list gives the last space known, or none for a volume not
  seen before, and the watcher is called when another one came, however late. One that could not be read keeps the last.
  There is at most one thread a mount, so a volume that never answers costs one; an answer for an earlier mount at the
  same path (another epoch) is dropped.
- **A network volume is read within a limit** (`LimitedSource`, `crates/system/src/slow_source.rs`): each listing runs
  on a thread `commander-slow-listing` of its own, in pages of 32, and 5 s (`Host.slow`) without an entry read or an end
  refuse it with `SourceError::NotAnswering`; the zone's state is `NotAnswering` then and its watcher is called. The 5 s
  count from the last entry (`ListingSink::entry_read`), not the last page, so a slow link that moves is never called
  silent, however long its page takes. Its waiter looks at the cancel every 50 ms, so a panel on the volume's own tab
  and a quit never wait for the server; the thread is left to itself. While one is over the limit and has not come back,
  also one of a cancelled listing, every other listing of the mount is refused at once and starts no thread. An entry
  read, an end, "not found", "not a folder" and "not allowed" are answers, however late: the volume is `Ready` again,
  and the entries of a listing given up are dropped. A failure and a cancelled listing that came back are no answers:
  the volume stays `NotAnswering` and the next listing asks anew. Nothing polls. What is known is the mount's (its key
  and its epoch), so a late answer of an earlier mount changes nothing. A disk on a cable has no limit, as it may need
  ten seconds to wake. Nor has a share reached by a path of the startup disk (`/Volumes/SHARE`, a link): [a known
  issue](../known-issues/system-dead-share-through-the-startup-disk.md). A panel that shows a folder keeps it and says
  why, as for any open that failed.
- **A panel that is not current.** A panel keeps its rows when its zone falls silent, by its own listing or by
  another's, and `PanelView.stale` says that they may be out of date; a panel without a listing in is `Failed`, not
  stale. When a look at the zones finds the zone `Ready` again, the folder shown is listed again by itself
  (`prepare_answered`, `Arrival::AnswersAgain`), the cursor and the whole selection kept by name; not while the panel is
  being listed, so a folder the user is opening is never dropped. This is asked of the panel's state (`Missed`), not of
  a change seen: the volume may answer before the listing it refused has reached its panel. It is done **once**:
  whatever that listing fails with, the panel stays marked and waits for the user (`Missed::GaveUp`), so a volume that
  always answers a little late, or turns silent and ready with each late page, makes no endless turn. An open of the
  user's on that zone gives one new try when it fails; a listing that succeeds takes the mark away. The user lists a
  stale panel again in place by the last part of its path (`open_ancestor` at the folder's own depth, which does nothing
  on a current panel; `Arrival::AskedAgain`): that neither uses nor gives back the try. Both keep the counted sizes of
  the folders, by name.
- **Acts on a zone** (`Engine::act_on_zone`, `crates/engine/src/zone_acts.rs`): an eject takes every zone of the
  volume's `device`, an unmount and a mount their own zone alone (`ZoneTable::taken_by`). It is refused at once for an
  unknown zone, an act the zone does not offer (`ZoneActNotOffered`) and a zone of it that the running operation uses
  (`ZoneInUse`, with its title), but for one that only asks its question and has not told the acting phase: an eject
  or an unmount cancels that one and closes its question without a word, as a zone that goes does
  (`operations::let_go_of`); an act on a zone something is being done to already
  does nothing more if it is the same act or an unmount during an eject, and else, as one that would take another zone
  of the disk that something is being done to, is refused with the busy zone's name (`DiskBusy`), never dropped without
  a word. Accepted, an eject or an unmount makes its zones **leaving** under the same lock (`ZoneTable::closed`,
  `SourceError::Leaving`): their notice says so, and nothing begins there any more (an open, a listing the engine asks
  for itself, an action, a user command, a breakdown, a sizing, a count, a list read, an operation). All of ours there
  is let go of: the listings' tokens are set and replaced, so a panel that was opening a folder there shows its old one
  and says why; the sizings and counts of a panel that shows one end as a cancel ends them; the breakdown ends; a list
  read is dropped and says that the list was not read; the viewer of a file there closes. A module's action and a user's
  program go on: what they hold open, macOS refuses for. The worker `commander-zone-act` then waits at most 2 s
  (`Limits.readers`) until none of the engine's **readers** is left in those zones (`Readers`,
  `crates/engine/src/readers.rs`: a count a zone, which each listing, walk, list read and read of the viewer enters
  before it looks at its token and leaves before it takes the engine's lock), and asks `Zones::act` (`JoinedZones` the
  part that lists the key, `LocalZones` the disk of the zone) under `catch_unwind`, whatever the readers did. Just
  before, under the lock, the act's token and the zone are looked at again: after shutdown nothing is asked, and a zone
  that is not the one accepted any more (gone, or another mount at its key: another id and epoch) ends as `Gone`. The
  engine's table may lag the disks' own, so `Zones::act` gets the epoch the act was accepted on, and `LocalZones` judges
  it on the very list `MacDisks` acts by (`act_if`): another epoch at the key, a remount the engine has not seen yet, is
  `Gone` too, and no other volume is acted on but in one window: a disk put at the same path before macOS's notice of
  the first reached the disks' table keeps its epoch for those few milliseconds. A success needs no event: the zones
  tell it, and the tab keeps its notice until they are read again. A failure, or a panic, opens the zones again, sends
  `ZoneActFailed` and lists again each panel that shows one of them, its cursor and selection kept. A mount closes
  nothing. Shutdown sets the token of an act that waits, which ends without a word. The engine's lock is never held
  while the readers are waited for or the system answers.
- **The last listing of a network volume** (`State.last_listings`, `crates/engine/src/last_listing.rs`). The engine
  keeps in memory what each network volume held when it last answered: one folder a zone, the newest listing whatever
  its panel. The listing's thread copies the entries with no lock held, and the copy is kept in the moment the panel
  shows the listing, so a cancelled or a failed one never is. When a listing ends `NotAnswering` and the panel showed
  another zone, or has no listing in, it shows that folder instead (`show_last`), which may be another than the one
  asked for: its path says which. Its rows are put in the panel's own order with the lock released and get ids of their
  own, the cursor is on the first row and nothing is selected; the panel is stale from then on, with all that holds for
  one above, and the notice line says why. A panel that shows a folder of that volume, also an empty one, keeps it, and
  a panel without a listing that is listed again by itself or after a run stays without one. Where the folder shown
  stands in for another one that was asked for (`Panel::asked_for`), the one try by itself lists the folder asked for
  (`Arrival::AnswersAsked`), so the panel ends where the user wanted to go. When that is refused the notice line says
  why and the panel keeps the rows it shows, still marked. It is the folder of the user's newest open: one that is not
  answered either takes the place of the one before, also the last part of the path, which asks for the folder shown.
  Only an open that succeeds, or one of another zone, forgets it: from then on the folder shown is the one asked for;
  an open refused for another reason and a moved cursor do not. Nor does a run's end: the folder shown is then listed
  again only if the one asked for is refused, but at once when the user was listing the folder shown already. The last
  listing is dropped when its zone goes, so also when the volume is mounted anew (another epoch), and at the quit. A
  disk on a cable and a phone keep none.
- **A folder listed again keeps the window of rows the core sends**, also after a run: it stays at its first row, or at
  the last full page when there are fewer, and follows the cursor only when the cursor was in it or the run lands on an
  item. So a scrolled list stays as it is while the number of rows and the cursor's row stay the same; the modern kit
  scrolls to the cursor when one of them changes.
- **A folder read in part is never shown as the whole**: an error of the folder's own read ends the listing, on every
  disk, and when an entry was gone the folder itself is looked at once more at the end: one that is gone, or another at
  its path, fails the listing. An entry that is gone meanwhile, or that the user may not look at, is left out. Any other
  entry that cannot be looked at is left out on a disk on a cable and ends the listing of a network volume (`Pages`,
  `crates/system/src/local_source.rs`).
- **When the space is asked**: for a volume seen for the first time; after each listing of the zone that ended; with
  each progress of an acting operation that is sent, at most one a second, for the destination's zone; at the end of a
  run for every zone it named, unless it changed nothing. The engine calls `Zones::look_again`, which comes back at
  once; what is asked during a reading is one reading more after it. A look at the zones never asks, so a changed space
  makes no endless turn. A phone's storage is read by its listings ("Phones").
- **The key** of a volume is its mount point, **its name** the label. Volumes of one name show the last part of their
  mount points, which macOS keeps apart (`CARD`, `CARD 1`), and where names are equal then too, the whole mount point;
  the startup disk keeps its label (`local_zones/names.rs`).
- **A volume that is not mounted**: a partition of a connected disk that macOS calls mountable, on a disk that is not
  internal, but EFI partitions and the system's own APFS volumes, is a zone too, after the mounted ones. Its key is
  `unmounted:<DiskId>`, its name the label, or the label and the system's short name (`CARD (disk4s1)`) where another
  listed volume has that label; the mounted ones keep their names, counted among the mounted alone. Its root is the
  empty path and its state `NotMounted`: no source, no files, its space never asked for, Mount its one act. An empty
  root joined with a name would be a path beside the app's own folder, so the engine never gets that far:
  `ZoneTable::closed` answers `SourceError::NotMounted` for it, and all that a leaving zone refuses is refused with
  `core.source.not-mounted`, an open first (`prepare_listing`, before a listing begins, so a press on its tab says the
  notice and the panel stays); `zone_at` leaves it out. A mount leaves the zone as it is while macOS works, a second one
  asks nothing more; a success makes another zone at its mount point, with a new `ZoneId`, and no panel moves. A refusal
  is said as any act's. A mount goes by the system's short name, the epoch of the volume not mounted judged on the list
  it acts by: only another disk that takes that name between that look and the system's call is mounted, which destroys
  nothing. `MacDisks` lists such a volume only
  once it stayed so for 1 s (`SETTLE`; zero in the tests): a volume just plugged in is so for a moment before its mount,
  and its tab would come and go. Its run loop then waits no longer than that (`hear_disks`), and after a mount table it
  could not read no shorter, so it never reads again in a spin; only a notice says that a volume has no path, and the
  run loop's own look after it sets the wait. An unmount asked here lists its volume at once, which is what was asked,
  even before macOS's notice clears its path. While an eject of a disk is under way, from the call to the act's end,
  none of its volumes is listed as not mounted (`Ejecting`), so no tab comes up as macOS unmounts them one after the
  other; after an eject that failed half way they are listed, truly not mounted, and Mount brings them back.
- **The epoch** (`ZoneInfo.epoch`) is another number at each mount. The engine takes a key with another epoch for a zone
  that is gone and a new one (`ZoneTable::refresh`), so a stick put in place of another at the same path is another
  place: the panels on the old one go home, its run and its breakdown end, and no `ZoneId` is used again. A phone's
  storage has the epoch 0.
- **What a volume is** (`ZoneInfo.volume`, `VolumeInfo`): the kind of disk it is on (`VolumeKind`: internal, external,
  removable, network, a disk image), whether it is read only, its `device`, the same for the volumes of one physical
  disk, and what can be done to it as a whole (`ZoneAct`). It is `None` for a phone and for the startup disk, which is
  so never read only. Its view (`VolumeView`) has the kind as an id and in the core's words, `readOnly`, `canEject` and
  `mounted` (`state != NotMounted`, so the UI reads no text key to choose a look). A volume that becomes read only, or
  writable, under one epoch is a changed view of the same zone. `DiskInfo.uuid` and `VolumeInfo.uuid` carry the
  volume's UUID as DiskArbitration's description says it (upper-case, with dashes; a volume not mounted keeps it):
  `None` for the startup disk, for a volume without one and while its description is not in yet. It tells two volumes
  at one mount point apart and is never sent to the UI nor to an agent.

**The threads of the disks** (plan 022), each named so that a sample of the process shows it:

| Thread | Started by | Waits for | Its limit | Ended by |
| --- | --- | --- | --- | --- |
| `commander-disks` | `MacDisks::new`, in the app's setup (`Host::system`) | DiskArbitration's notices, in its run loop; a volume due to be listed as not mounted after 1 s | none: it lives as long as the app | `MacDisks::close` at the quit, after the phones, inside the quit's 5 s; one that does not stop is left to the process's end |
| `commander-zones` | `Engine::new` | a wake (`ZoneWakes`): the adapters' watcher, the end of a listing | none; a look never waits for a disk | the engine's shutdown, which waits a look that hangs inside its 5 s and leaves it then |
| `commander-space` | `Zones::look_again` (`Spaces`, `crates/system/src/spaces.rs`), one a mount at most | the system's answer about one volume's space | none: nobody waits for it, a late answer is taken | its answer; at the quit it is left to the process's end |
| `commander-slow-listing` | `LimitedSource::list`, one a listing of a network volume | the share's entries | its waiter gives up after 5 s without an entry (`NotAnswering`) and hears a cancel every 50 ms | the system's answer; it is left to itself, and while it hangs no other listing of the mount starts one |
| `commander-zone-act` | `Engine::act_on_zone`, one an accepted act | our readers leaving the zones, then the system's answer | 2 s for the readers (the token every 50 ms); 60 s and one slice of 250 ms for the system, the token every 250 ms | its end (`ZoneActFailed` or nothing), or the token set at shutdown |

**Locks held together**: none of these threads holds a lock while it waits for a disk, the system or the readers, nor
while it calls a watcher. `MacDisks` holds `looking` over a look's read of the mount table (`getfsstat` with
`MNT_NOWAIT`, which never waits for a volume) and takes its table under it, never the other way round; its other locks
(the table, the disks being ejected, the watcher), the spaces' (`Spaces`), the states of the network volumes
(`LimitedSource`), the readers' count (`Readers`) and the engine's own lock are each taken alone. The engine's lock is
never held while the readers are waited for or the system acts.

**The threads of the agent's connection** (plan 029), in the shell (`app/tauri/src/control.rs`):

| Thread | Started by | Waits for | Its limit | Ended by |
| --- | --- | --- | --- | --- |
| `commander-control` | `AgentControl::start`, once the user lets an agent in | the next connection on the socket; a second agent's line written within 1 s | none: it accepts until stopped; 16 errors of `accept` in a row end it | `AgentControl::stop` (and the quit): the flag and, while the path still holds the socket it bound, a connection of its own to wake it, then joined if it ends within 2 s, else left; a run of errors or a panic ends it, shuts the agent's open connection, then turns the menu's check off; the socket is removed only while the path still holds it |
| `commander-agent` | `commander-control`, one a connection while none is open | the agent's next line, through the session (`commander_control::serve`) | the session's own (a wait 60 s at most) | the end of its stream: the agent's, or the shut of Disconnect, `stop` or the quit; never joined, and a panic ends that connection only |

**The socket's place** is a folder `childhood-commander` of mode `0700` in the user's own temporary folder of macOS
(`std::env::temp_dir()`), not the data folder: a socket's path holds at most 103 bytes (`sun_path`), which a path in
the data folder may pass. The socket is `release.sock` or `dev.sock` by the build, of mode `0600`; the names are
`commander_control::place`'s, shared with the bridge. A stale socket of an earlier launch is replaced, a live one of
another copy of the app is left alone, and anything that is not a socket of this user is never removed. The folder is
used only when its parent vouches for it (`commander_control::place::vouched_by_parent`, one rule for the app and the
bridge): the folder has its parent's owner, and neither the group nor others may write the parent. Else the switch is
refused with the parent's path ("may be changed by others", `SocketError::SharedParent`), nothing is made and the check
stays off: with `TMPDIR=/tmp` an agent cannot be let in.

**The bridge** (`commander-control-bridge`, a binary of `commander-control`, the standard library alone) is what an
agent starts as its tool server: agent, standard input and output, the bridge, the socket, the app. It copies the bytes
both ways until either side ends, and only through a socket whose folder is a `0700` folder that is not a link and
that its parent vouches for (the app's rule above), so it never reaches another user's socket; with the interface off
it ends at once with one line saying where to turn it on. It exits 0 when the app ends the stream, 64 on bad
arguments, and 2 with one line on standard error when it is refused, when the socket's side breaks ("The connection to
Childhood Commander broke: …") or when its thread cannot start.
It is built by `scripts/build-bridge.ts` before the bundle and shipped beside the app's binary
(`app/tauri/tauri.bundle.conf.json`, `externalBin`, named only by `npm run build`).

**A path belongs to its zone.** Only the paths of the startup disk and the volumes are the Mac's
(`ZoneKind::is_on_disk`); a phone's `/DCIM/a.jpg` is not the Mac's, though it reads the same. The files of any other
zone are read and written through `Zones::files` (`ZoneFiles`, `crates/core/src/zone_files.rs`), `None` for a zone on
the disk. No path of a zone off the disk reaches the disk's operations, its content port or a program:

- **Operations.** When one is accepted the engine resolves every zone it names under its lock (`ZonePlaces`); a zone it
  does not know refuses the run. One function chooses the port (`run_on`, `crates/engine/src/operations.rs`):
  `Ports.operations` only when every zone is on the disk, else `Ports.zone_operations`. No zone at all is not "on the
  disk". The paths of a report (`written_to`, `done`) are compared with a panel's only in the same zone, or when both
  are on the disk (`share_paths`).
- **A volume that does not answer.** An operation that names one, also a copy that only reads it, is refused when it is
  requested, with `core.source.not-answering`; this is looked at before read only (`refused_by_zones`). A run under way
  goes on.
- **Read-only volumes.** An operation that writes to one is refused when it is requested, before a port is called, a
  name is kept for Restore or a start is told (`refused_by_zones`, `crates/engine/src/operations.rs`), by what the zones
  are at that moment, not by what a panel knew. What it writes is `Operation::written`: the destination, and the items
  too of a move, a delete and a move into a new folder; a copy from such a volume runs. The executors' own looks
  stay. The disk's look at a destination: a folder typed in the question, a volume reached by a path of another zone
  (`/Volumes/CARD` through the startup disk), one that became read only since. Before its question it also refuses a
  delete and a move whose items lie on a read-only volume, by the read-only flag alone of the volumes of the items'
  folders, asked once per device (`Run::on_a_read_only_volume`, `Volumes::read_only`: never the free space nor the
  limits; a volume that cannot be read says nothing, and macOS refuses what it cannot do), so such a volume reached by
  a path of the startup disk's zone is refused too. The zones' executor looks at what a delete or a move takes away
  too.
- **Lists.** A list is read from its own zone: `Ports.content` on the disk, `zone_head` of the zone's `ZoneFiles`
  elsewhere ("Load a selection").
- **User commands.** Refused `not-on-disk`, naming the zone, when the active panel is off the disk, or the other one is
  and the command uses it (`on_the_disk`, `crates/engine/src/programs.rs`). Otherwise the other panel's folder, when it
  is off the disk, is in no variable: `COMMANDER_OTHER_FOLDER` is left unset.

`ZoneInfo.state` (`ZoneState`) says whether a zone can be used now: a place on the disk is `Ready`, but a network volume
that did not answer is `NotAnswering` and one that is not mounted `NotMounted`; a phone may be `Locked`, `Charging`,
`Busy` or `Silent` ("Phones"). `ZoneState::refusal` is what an open of such a zone is refused with, and its text is the
zone's `notice`: the tab has an exclamation mark (not a volume that is not mounted, below), and the notice shows under
the tabs on hover and on keyboard focus and describes the tab. The tab stays one that can be pressed: opening it tries
once (`PhoneSource`, `crates/mtp/src/zones/opening.rs`) and a panel that shows a folder keeps it; one that shows none
(its folder failed, or is still listed) goes into the zone, as for any other. The notice line says the reason again, or
that the phone answers now and its storages are listed (`SourceError::Answered`).

A volume's tab (`ZoneTabModel.volume`, from `ZoneView.volume`) has the icon of its kind (a card, a network disk and a
disk image have their own) and, when it is read only, a lock after its name. The bubble under the tabs says the kind,
"Read only" and the notice, each a line, also when the name fits; only a notice makes it a warning. The bubble stands
under its own tab, moved in to stay whole inside the row at both edges, and follows it when the row scrolls. The same lines
describe the tab, so nothing is told by a drawing or a colour alone. A volume that is not mounted
(`VolumeModel.mounted`) is drawn muted, without the exclamation mark and without an eject button, its notice in the
bubble, no warning, and as its description; the modern kit gives it the class `mk-zone-unmounted`, the tertiary text
colour and a dashed border. It stays a tab that can be pressed.

The row (`.mk-zones-row`) is the tabs, which scroll when they do not fit, then the free space and `+`, which never
scroll. Without favourites a row short of room cuts the names first, then drops the free space, then tightens the room
around `+` and scrolls last; in a panel narrower than 500 px the free space goes before a name is cut. With favourites
the names stay whole (a very long one is cut) and the tabs scroll; the free space and `+` stay in sight, the free space
in a panel of at least 500 px. An end of the scrolled part with more behind it fades (`useRowEnds`, `data-more`), or has
a line under increased contrast. The place or the favourite the panel goes to is scrolled into view.

A storage's tab with little room shortens the phone's half of its name, never the storage's own, so two storages of one
phone never look the same (`ZoneParts`: the core gives the halves, the UI splits no name). The whole name of a cut tab
shows where the notice does.

A tab of a place that can be ejected (`ZoneTabModel.eject`, from `VolumeView.canEject`) has a button after it, in the
same slot of the row and outside the tab's own button: "Eject CARD", out of the tab order, its press neither takes the
focus nor opens the place. It sends `act_on_zone` for its own zone, so a refusal shows in the notice line. The names
keep their minimum before the button is touched, and a row with no room scrolls with the button whole. The button is
for the mouse: it is `aria-hidden`, and the keyboard and a screen reader eject through `⌘E` and the tab's menu.

A focused tab's ring is drawn inside it, whole, as the row clips what is drawn outside a tab. A focused tab is opened by
Enter, never by Space: the tabs refuse the button's own press by Space, and the keymap takes a refused press as its own
(`isButtonActivation`), so Space stays the select of the active panel. A click in a panel off its tabs takes the focus
from a tab of either panel (`leaveZoneTabs`, `themes/modern/panel.tsx`).

The tab's menu (`ZoneTabModel.menu`, `zone_menu`) is popped up natively like the context menu: by a right-click on the
tab (the panel's own menu is not asked), and by the context menu's key while a tab has the focus (`zoneTabAt`, through
the tab's `data-zone`; the key goes before the keymap's text-field and button checks, so `⌃Enter` does not press the
tab), under the tab. A chosen item runs `act_on_zone` through `useKeymap`'s one path: nothing while paused, the open
breakdown closed first.

The favourites are tabs after the places in each panel's row, then the free space and `+` outside the scrolling tabs,
`+` off while the list is read-only (`aria-disabled`, so it keeps the focus it may have; `useFavouriteTabs`,
`FavouriteTabModel`, `themes/modern/favourite-tabs.tsx`): the top level of `favourites.json` (`Snapshot.favourites`, a
`FavouritesView` of `FavouriteTabView { id, name, kind: folder | both | group, available }` and `readOnly`), one view of
the list the engine keeps in `NavigationState` (`navigation/favourites.rs`). A click opens a folder in the panel or a
both-panels one in both (`open_favourite`, `Arrival::Picked`: history); a group's tab and a right-click pop the tab's
menu up (`favourite_menu`, the newest request winning with a zone's, `popFavouriteMenu`), and so does the context menu's
key on a focused favourite tab (`favouriteTabAt`, through its `data-favourite` and its panel's `data-panel`); the
current favourite is `aria-current`, never a second selected tab; a tab whose folder is on no zone listed and mounted is
greyed and does nothing (`Source(NotMounted)` while its volume is listed and not mounted, found as `location_of` finds
it, `kept::zone_of`; else `Source(Gone)`). `+` and `add-favourite` (`⌃⌘T`, Go menu; `add-favourite-both` has no key) ask
the name in a small dialog of the engine's own, the folder's name proposed, all selected (`favourite_question`,
`Asker::Favourite`); its Confirm is made one line and cut, then saved. A tab dropped on another moves to its place among
the favourites (`edit_favourites` `move`). Every change goes through `navigation::favourites::update`, one at a time
(`Inner.favourites_updates`, always taken before the state's lock): a copy changed, saved with the lock released, then
the list, `FavouritesChanged` and both panels (`PanelView.favourite` marks the top-level folder favourite the panel
shows). A newer file leaves the list empty and read-only, never written (`favourites-read-only`); one that could not be
read too, for this launch; a broken one leaves it empty with `core.favourites.broken`, said once by the first `hello`. A
save that fails is `favourites-unwritable` and changes nothing. When the zones change the tabs' `available` is looked at
again. The agent reads the tabs (`read_window` `favourites`: `name`, `kind`, `available`) and never edits them:
`add-favourite` and `add-favourite-both` are not exposed, and the name dialog is the user's (`AskedBy::Favourites`: an
agent may only cancel it).

A favourite follows its folder within the app, by the operations' reports and never by a watcher: at an operation's end,
under its lock and before `OperationFinished`, `navigation::favourites::followed` reads what moved or went (a rename by
its `land_on`, any other move each item of `done` to its destination, the folder typed when there was one, a move into a
new folder by its `land_on`, a delete each item of `done` as gone; a dry run, a refused run and a copy nothing; never a
favourite at or below an item of the report's `kept_both`, the items, nested ones too, that a Keep both put beside the
one there, named by the executors where the answer is resolved). The folders moved whole inside an item that did not
finish (a skip or a cancel in a merge) are named in `moved_inside` and carried to the same place inside that item's
destination. A place without a volume's UUID never touches a favourite of a volume that has one (`favourites.rs`,
`is_surely_on`). After the lock, `follow` saves it through the same one-at-a-time update, so its `FavouritesChanged`
comes right after `OperationFinished`, before the panels are listed again; a failed save is silent. A run that the
shutdown cancels is followed too: saved, and no one is told. What a Keep both leaves behind, and a Rename the existing:
[known issue](../known-issues/engine-favourite-not-carried-by-a-conflicts-answer.md). At the start and when a zone comes
(`Refreshed.came`: new to the table, or its volume's UUID came in), `commander-favourites` asks `is_folder` of each
favourite's folder on a ready disk zone that is surely its volume (both UUIDs equal, or neither has one); only
`NotFound` removes it, and only while the zone's root, asked right after it, is a folder still and the zone is ready
under the same id at the save (a volume that went meanwhile takes no favourite with it), never an error, what is right
below a link (its target's volume may not be here), a link or a file there, a volume not mounted, one whose UUID is not
known yet or one on the network (its source cannot tell), and nothing while an operation runs or its follow waits: such
a look is not made again until the next start or the next zone that comes ([known
issue](../known-issues/engine-favourite-of-a-gone-folder-may-stay.md)). A phone's favourite goes when an open of its
folder finds nothing (`listing.rs`, `open_failed`), under the same guard. A removal says `core.favourites.removed` with
the names; before the first `hello` the names wait for it.

### The panels

The engine owns everything a command acts on: for each panel (`PanelId`: left, right) its zone, its folder, its
listing, the sort, the selection and the cursor; and which panel is active. A listing is read on a worker thread
through the zone's `FolderSource` (cancellable; a source may be slow or disappear) and sent as `PanelChanged` with
the panel's `PanelView`. Entries carry listing-scoped `EntryId`s, the UI's only handle: commands take ids, never
paths. A row's path is joined from the system's exact name (`Entry.exact`, set when the name is not valid UTF-8), so
two lossy names never share a path; the displayed name stays lossy. The UI keeps only what changes nothing for a
command (the scroll offset, the focus ring).

A typed text finds a name by `search_key` (`crates/core/src/names.rs`: composed, NFC, then `fold_name`), on both sides:
the quick filter, the quick search, the completion of a path, the pickers and the masks (`NamePattern`), so `й` is found
however the name is stored. Whether a name is taken stays with `fold_name`, as the disk's own rule.

Names are ordered by a byte key computed once per entry (`crates/core/src/order.rs`): case ignored (`fold_name`), a run
of digits by its value (`file 2` before `file 10`, with no overflow), an accented letter as its base letter in either
Unicode form, punctuation before digits before letters, a name before the longer names that start with it, and the
system's exact bytes last, so two names are never equal. It departs from Finder: no locale rules (`ß`, `ø`, `ł` come
after `z`; `å` and `ö` count as `a` and `o` in every language, `ї` as `і`), punctuation by code point, digits of other
scripts as letters, and a precomposed letter outside its table is a letter of its own, apart from its decomposed form
(Korean and Japanese names too).

A panel's order (`Order`, in `order.rs`) is a `Sort` (a key and a direction) and whether folders come first. The keys
are the name, the extension (a file's own, its tokens, so the case of `.JPG` never splits it from `.jpg`), the size and
the date; the first direction is ascending for the name and the extension, descending for the size and the date (the
largest, the newest first). Two rows compare by folder before file (a link is a file), the key in its direction, then
the name ascending. Reversing turns the key only: `..` stays first, folders stay before files, equal keys stay in name
order, and a missing value (a file without an extension, a folder not sized yet, an unknown date) stays last in both
directions. A folder is sized by the size counted for it, once there is one. `RowKeys` holds the keys, computed once per
listing; `arranged` puts items in the order of the places it gives. Stored, a sort is `<key>-<direction>`.

Each panel has two orders: the one asked (`Panel.asked`), which a key press changes at once, and the one shown
(`Panel.order`), which is `PanelView.sort`, so the header never says an order the rows do not have. `sort_by` presses a
key on the order asked, so two quick presses reverse it although the first sort still runs. Nothing is compared under
the engine's lock: a listing is sorted by its own worker, by the order asked (again when that changed before the rows
were stored), and `sort_by` starts a worker `commander-sorting` (`crates/engine/src/sorting.rs`). The lock is taken
three times for a moment: to number the sort and take the keys and the known folder sizes, to ask whether the sort is
still the newest before it is compared, then to move the rows into place and queue the panel. A sort is applied only
while its number is the newest of the panel's rows: a later press, a new listing or a panel moved home overtakes it, and
it changes nothing (nor is it compared, when it is overtaken before it starts). The order asked goes with the panel to
every folder and zone, and home when its zone is gone.

A sort keeps the cursor and the selection on their entries and leaves the status line as it was. When the cursor's index
changed, the window shifts only as far as the cursor needs; when it did not, the window stays. Everything that reads the
rows follows the order shown: Shift with an arrow, the pages, and a `Target`'s selected entries, which an operation, a
saved list or a program gets in that order.

A panel keeps the rows it lists apart from the rows it shows (`crates/engine/src/panels/shown.rs`): `all`, every row of
the listing, `..` first, in the order shown, and `entries`, the rows of `all` that the panel's filter keeps
(`PanelFilter`, `crates/core/src/filter.rs`), in the same order. The cursor, the selection, the counts, the window and
every `Target` read `entries` alone; a sort arranges `all` and the sizes known of folders are kept in it, so a folder
left out keeps its size and its place. The filter is the panel's own, goes with it to every folder and is applied under
the engine's lock, never reading the disk: `set_filter` makes `entries` again from `all` (the ids stay), a selected row
left out leaves the selection, a cursor on one goes to the next shown row (else to the last, else to the first) and the
status is refreshed when the rows shown changed. `..` is always shown. The first filter is the setting "Show hidden
files" (`core.panels.show-hidden`, a toggle, on by default, in `Panels`): off, an entry whose name starts with a dot or
that macOS marks hidden (`EntryView.hidden`) is left out of both panels; the setting from the settings screen and the
command `toggle-hidden` (`⇧⌘.`, checked in the View menu) are one value, and the start reads it; an agent never turns it
over (`not-exposed`). `PanelView.filter` (`FilterView`: the quick text, the mask, `leftOut`, the rows not shown) says
what is left out; while a row is, the status line takes the `.filtered` twin of its summary
(`core.panel.summary.filtered`, `.sized.filtered`, `.at-least.filtered`: "3 items, 0 selected · 2 not shown"), and the
event writer of the end-to-end tests adds ` filter=<quick>|<mask>|<left out>` to the panel's line.

A panel has two filters of the user's (`crates/engine/src/navigation/filters.rs`, `Engine::filter` and
`Engine::filter_by_mask`). The quick filter keeps an entry whose name holds the text typed, case folded (a text with
`*` or `?` is a mask; one that does not parse keeps nothing but `..`), folders too; it is typed in the filter bar over
the panel (`quick-filter`, `⌘F`, the window's own: the engine never receives it) and cleared by `Escape`, by the bar's
×, by "Clear the filters" and whenever the panel leaves its folder: `Panel::arrive` returns `Arrived { left }`, the
folder shown until then, and `end_listing` hands it to `filters::arrived` before the rows are listed, which drops the
quick text when the folder changed (a re-read of the same folder and an open that failed keep it; a panel made anew
takes `filter_for`, its quick text dropped unless the folder is the same). Every kind of arrival passes through this one
hook. The mask filter is asked in a dialog of the engine's own (`filter-by-mask`, View menu and palette, no key:
`filter_question`, "Show only", one text field `mask` checked as a name pattern and suggesting the recent masks, the
panel's mask or the cursor's `*.ext` proposed); its answer becomes the panel's mask and is remembered in `recent.json`
as the select-by-mask dialog's is. It stays on the panel from folder to folder until cleared (the chip's ×, "Clear the
filters") and never hides a folder, so the panel can still be navigated under it. "Clear the filters"
(`clear-filters`, `FilterRequest::ClearAll`) ends both; "Show hidden files" is a setting and stays. A filter that leaves
the rows shown as they were leaves the status line alone, so a notice (`say`, the zone gone) survives a key typed into
the quick filter that changes nothing shown; once the rows change, the summary takes its place. An agent plays
`filter-by-mask` (its dialog is a question the agent answers) and `clear-filters`; `quick-filter` it does not, but its
tool `filter` (`panel`, `text`; an empty text clears) sets the same quick text through `Engine::filter`, ending with the
rows shown again, and `read_window` gives each panel's `filter` (`quick`, `mask`, `leftOut`) as the user sees it.

Typing a name's start in the active panel moves its cursor there, with no field to open. The core does the finding
(`Engine::quick_search`, `Panel::quick_search`): over the rows shown (a name the filter leaves out is not found, `..` is
never found) it puts the cursor on the first whose name, case folded, starts with the text, else on the first that holds
it, keeps it in the window and publishes the panel; when no name does, the cursor stays, no event is sent and the
answer is `false`. The core keeps no text: the UI keeps it, shows it over the panel's foot and forgets it after a pause
of one second, by Escape, and when the panel or its folder changes.

Each panel keeps its back and forward (`History` in `crates/core/src/history.rs`, 64 folders each way,
`NavigationState.history`; `crates/engine/src/navigation/history.rs`). They are written on the user's arrivals only:
`end_listing` hands `Arrived { left, arrival }` to `history::arrived`, which pushes the folder left when the panel came
by `Opened`, `Linked`, `GoneTo` or `Up` and is in another folder, never on a re-read, a run's refresh or a zone's
answer. `go-back` (`⌘[`) and `go-forward` (`⌘]`, Go menu, palette) move along the history at the press
(`Engine::go_back`, `go_forward`), counted from the folder a pending Back or Forward goes to; the panel lists the target
as `Arrival::Back` / `Forward`, its cursor on the folder left when that is inside it. A folder is known gone only when
its listing fails (`NotFound`, `NotAFolder`, `Gone`, its zone not listed): `history::missed` forgets it and lists the
next one, telling nothing meanwhile; with none left nothing moves and `OpenFailed` says `core.history.gone`. A listing
that fails otherwise sets the history back and is told as any open, and so do the Back and Forward presses pending that
another open replaces (going up, an open, a zone's tab, its zone gone, a run's refresh: `history::replaced`, from
`prepare_listing`): the history kept at the first press (`NavigationState.pressed_from`) is put back whole whenever one
is kept (after a round trip it is the history already), and dropped on an arrival or a failure, a skip's next target
keeping a fresh one; a further press counts from the pending one. A folder met again once a gone one between is
forgotten is dropped alone, its older visits kept. The agent plays both; its player waits with `End::Arrived` for the
panels the call began to list.

Both panels' folders are also remembered together (`NavigationState.recent`, `remember_folder` in
`crates/core/src/history.rs`): newest first, at most `RECENT_FOLDERS` (100), each once, kept between launches in
`session.json` as back and forward are. `history::arrived` writes them on the same user's arrivals (`Opened`, `Linked`,
`GoneTo`, `Up`, `Back`, `Forward`): the folder the panel left, then the one it landed in; a re-read, a refresh or a Back
that another open replaced writes nothing. A folder found gone stays in them. `clear-history` (no key; the agent never
runs it: `NOT_EXPOSED`) empties both panels' back and forward and the recent folders (`Engine::clear_history`), in
memory and in `session.json`, and closes an open list of them.

The panels open where they were left (`navigation/kept.rs`, `Engine::start`). The start reads the session
(`NavigationStore::load_session`; one that cannot be read is the default) and gives each panel its kept folder and its
mask, the active panel and, while the setting "Keep the history between launches" (`core.panels.keep-history`, a toggle,
on by default, in `Panels`) is on, back, forward and the recent folders, those of a zone listed now alone. A kept folder
is listed as `Arrival::Restored`, which is no history: one that is not there (`NotFound`, `NotAFolder`) gives way to its
parent, up to its zone's root, then to the home folder; one whose zone is not listed or not mounted opens the home
folder at once. The zones are read once, before the volumes' UUIDs are usually known, so a folder on a stick is found by
its mount point then. The session is handed to its writer, `commander-session`, after every listing that ends, after
"Clear history", after a change of the setting and at the shutdown; with the setting off it holds the panels' folders,
their masks and the active panel alone, so turning it off empties the file's history at once. A write that fails is
silent.

Six places open in the active panel by one command each (`Place` in `crates/core/src/place.rs`: the root of the zone
the panel is heading to, Home, Desktop, Documents, Downloads, Applications; `Engine::open_place`,
`crates/engine/src/navigation/places.rs`). The Mac's folders are injected, never looked up by the engine: Desktop,
Documents and Downloads are folders of `EngineConfig.home`, Applications is `EngineConfig.applications` (`/Applications`
on the Mac, `SandboxRoot::applications()` in a sandbox, a fixture in a test); each is in the zone that holds it
(`ZoneTable::zone_at`), one in no zone is refused as `Source(NotFound)`, a missing one fails as any open. A place lands
with `Arrival::Opened`, so it is history. The keys are `⌘\` (the root), `⇧⌘H`, `⇧⌘D` and `⇧⌘O`; Downloads and
Applications have none, and all six are in the Go menu and the palette. The agent plays them and waits with
`End::Arrived`.

Three commands act on both panels (`crates/engine/src/navigation/both.rs`). `swap-panels` (`⌘U`; `Engine::swap_panels`)
takes the folder each panel is heading to under one lock, then lists each in the other, the left listing first: two
listings of the user's (`Arrival::Opened`), never an exchange of the panels, so each keeps its own order, selection rule
and mask, and the active panel stays active. `mirror-panel` (`⌥⌘↓`; `Engine::mirror_panel`) lists the folder `panel`
is heading to in the other panel. `open-in-other` (`⌥⌘→`, `⌥⌘←`; `Engine::open_in_other`) lists there the folder under
the cursor, the parent on `..` (the other's cursor lands on the folder left; nothing at the root), `NotAFolder` for a
file or a link, nothing without a cursor. All three go through `prepare_listing`, so each is history of the panel it
lists, and an open that replaces a pending Back or Forward restores that panel's history whole (`history::replaced`),
a swap included. The agent plays them and waits with `End::Arrived` for the panels listed.

Linked navigation (`toggle-linked`, `⌃⌘L`, a check in the Go menu; `Engine::toggle_linked`, `navigation/both.rs`) makes
the other panel follow while it is on (`NavigationState.linked`, off at every start and never kept): opening a folder
named `n` (`open_entry`, never `..`) opens the other's folder of that exact name, found among every row it listed
(`Panel::folder_named` over `all`, whatever its filter shows), as `Arrival::Linked`; going up (`open_parent`, `..` too)
takes the other up as well (`Arrival::Up`, its cursor on the folder it left; at its root it stays, still linked); the
root (`open_place(Root)`) takes it to the root of its own zone. The panel's own listing is prepared first and
`both::follow` decides under the same lock, then the panel's listing starts, then the other's; the followed open goes
through `prepare_listing`, so it is history of the other panel (`Linked` is as `Opened` everywhere), replaces a Back or
Forward pending there and restores its history whole, and clears its quick text when its folder changes. Nothing else
follows: back, forward, the other places, a zone's tab, the path bar, swap, mirror and open in the other. When the other
has no folder of that name, the link turns itself off (`LinkedChanged { linked: false, reason: core.linked.off }` with
the name, then `MenuChanged`), the other panel stays and the panel's own open goes on; the UI puts the reason in the
notice line. While the other panel is still going to another folder (an open of it pending that is not a Back or
Forward, `Panel::heading_elsewhere`), its rows are not of that folder: it follows blind into `heading/n`, and when that
listing finds nothing there (`NotFound`, `NotAFolder`) the link turns itself off the same way (`both::follow_failed`,
from `end_listing`; `LinkedChanged` in place of `OpenFailed`, `MenuChanged` after it) and the other panel stays in the
folder it shows, the open it was going to when it followed being lost too; so it is for a folder found among the rows
and gone before its listing. A blind follow lists a link to a folder too, which the look among the rows does not take
for a folder. A Back or Forward pending there is replaced and the name looked up in the rows shown; a panel on its first
listing has no rows yet, so the link turns itself off. When the panel's own listing fails, the other's followed open is
not undone, and when a followed listing fails otherwise (`PermissionDenied`), it is told by `OpenFailed`, the link is
kept and the other panel stays where it was, two levels behind when the open before it was still pending: the panels may
end in different folders, still linked. While linked, the modern kit's panel carries `data-linked` and says `Linked` in
its path bar's row, in words. The agent plays `toggle-linked`; its `open` and `parent` while linked, and the root, wait
with `End::Arrived` for both panels, the left first; `read_window` gives `linked`.

Go to folder (`go-to-folder`, `⇧⌘G` in both presets, the Go menu; `Engine::go_to_folder`, `navigation/go_to.rs`,
`crates/core/src/go_to.rs`) asks a question of the engine's own (`Asker::GoTo`, `AskedBy::Dialog`) for the active
panel: one text field `folder`, the folder the panel shows or is going to (home for a phone's panel) proposed and
selected whole as the field writes it (`field_folder`: `~` and `~/…` below home on the startup disk, else the whole
path), the recent folders of the disk zones as its suggestions (at most 10). The field's rule (`TextRule::Folder`, pure,
never on the disk) expands the text (`expand_path`: `~` and `~/…` from home, a relative text from the folder the panel
shows or, while it opens one, is going to, `.` and `..` folded without the disk and never above `/`, a trailing `/`
dropped) and refuses a blank text, another user's `~name`, an address holding `://` and a path below no mounted disk
zone's root (`ZoneTable::disk_roots`), each under the field; a refused answer keeps the dialog. The answer, under the
lock, lists the path in the zone that holds it (`ZoneTable::zone_at`) as `Arrival::GoneTo { text }`, an open of the
user's everywhere (history, recent folders, a pending Back or Forward replaced). Before anything is listed
`commander-real-path` asks the disk what the path really is (`FolderSource::real_path`: the names as the disk writes
them, the links resolved; a network volume and a phone answer the path itself), and when it is another one the open
begins anew there, in the zone that holds it (refused when that zone is leaving): one folder has one path in the
history, the favourites and the zones' tabs. A path that cannot be resolved, or whose real one no zone holds, is listed
as typed. Its listing that fails with `NotAFolder` lists the file's folder instead, the cursor on the file
(`Arrival::Up` with its name), and with `NotFound` asks the dialog again with the text typed and
`core.field.problem.go-to.missing`, no `OpenFailed` either way (`gone_to_failed`, from `end_listing`); any other failure
is an open's. A linked panel does not follow it. The agent plays `go-to-folder` and answers the dialog with `answer` (`{
"folder": "~/x" }`), also one that the user opened; the answer waits with `End::GoneTo` for the panel listed, its
`OpenFailed` or the dialog asked again.

The field completes the path as typed (`FieldViewKind::Text.completes`, true for `TextRule::Folder` alone): each change
of the text asks `complete_folder`, which splits the text at its last `/` (`split_completion`), expands the head as the
dialog does and, when a disk zone holds that folder, lists it on a worker, `commander-completion`, never under the lock:
one at a time, a new text cancels the old completion, whose answer is never sent, and an answer is queued only while its
question is still the one shown. A text that names no folder of a disk zone, or a listing that fails, answers no items.
The whole listing is read, never the panel's rows, so the filter and the hidden setting do not apply; a network volume
goes through its `LimitedSource`; the folder is listed at its real path, in the zone that holds that, and the field
keeps what was typed. `completion_of` (pure) keeps the folders (a link is no folder) whose `search_key` starts with the
rest's, a dot name only for a dot, in name order, at most 50, each written whole with a `/`, and their longest
common start when it is longer than the text. `FolderCompletions { question, text, items, common }` carries the text it
answers: the UI draws the folders under the field only for the field's current text, and Tab sets the field to `common`.

The pickers (`navigation/pickers.rs`, `crates/core/src/picker.rs`) are one overlay of the core over a panel, as the
breakdown is: `picker` (`PickerRequest`), the view in `Snapshot.picker` and `PickerChanged`. `show-history` (`⌥↓`),
`show-recent` (`⇧⌘R`), `show-places`, and in the classic preset `show-places-left` (`⌥F1`) and `show-places-right`
(`⌥F2`) open one for the active panel or the one they name. The lists are made under the lock, never on the disk: the
history one line of time (forward farthest first, the folder shown, back newest first), the recent folders newest
first, the places the zones in the tabs' order with the letters of `ZONE_LETTERS` in turn, then Home, Desktop,
Documents, Downloads and Applications (`h d o w p`, by `place_of`); a folder is written as Go to folder's field writes
it on the startup disk, else `<zone>/<path below its root>`, and is `zone-absent` while its zone is not listed or not
mounted. The whole text typed filters (a name or a detail holding it, folded); one letter typed first picks its item,
for the other panel with `target: other-panel`. A pick lists its item as `Arrival::Picked`, an open of the user's
everywhere (history, recent folders, a pending Back replaced), in the picker's panel, made active, or the other; a zone
opens as its tab does (`zone_location`); a `missing` or `zone-absent` item is refused `place-missing`, and a listing
that cannot be prepared refuses and leaves the picker open. A history or recent picker that opens asks, on a worker
`commander-picker`, `FolderSource::is_folder` of each folder of a disk zone, its cancel looked at between items; only
`NotFound` turns an item `missing`, in one second `PickerChanged` while that picker is still open; a link, a file or an
error leaves it as it was. A zones' change makes an open places list anew, the typed text kept. A place is found by
its label in the words of the panels' language (the detail too), never by a folder name it does not show, and is
`current` when its folder, as resolved at the open, is the one the panel shows. The agent plays the five `show-*`
commands and the tool `pick`: it picks the item whose label, in the window's words, is the one given, or with no such
label the one whose detail it is (two `src` are told apart by `~/a/src`; a disk's root by its detail, which is its
label; one folder of the startup disk listed twice is one; `other` opens it in the other panel), waits with
`End::Arrived`, and refuses `no-picker`, `not-listed`, `ambiguous-name` and the engine's `place-missing`. With no list
open the engine is asked all the same, for an item nothing holds, so its refusal is told as any is. `read_window` gives
the open `picker` (`kind`, `panel`, `title`, `group`, `typed`, the items' `label`, `detail`, `letter`, `state`, `kind`
and `current`), `null` without one. The agent's tools are seventeen.

The favourites picker (`show-favourites`, `⌘B`, Go menu) is the list's second view, edited where it lists it. It shows
the top level of `favourites.json` in order, or a group's folders once the group is entered (`enter`, or a pick or the
letter of a group's item; `enter` with no group, or Escape, goes back; the title then reads
`core.picker.favourites-group`, drawn above the typed text as every picker's title is): an item's `favourite` is its id,
a both-panels one's detail its two folders (left first) joined by ` · `, a favourite on no zone listed and mounted
`zone-absent`; `PickerView.group` names the group shown and `groupFavourite` is its id. A pick opens it as
`open_favourite` does (`navigation::favourites::opens`, one rule for both). `editable` while the list may be written:
then the drag, the right-click and the hint are offered. `usePicker` takes the picker's own edit keys, as it takes ↑, ↓
and Enter, while the keymap is paused, the same keys whether or not the list may be written (a read-only one's are
refused `favourites-read-only`, never taken as a ⌘-letter pick) (`⌘R` rename, `⌘⌫` remove, `⌃⌘` and a letter or `⌫` the
letter, `⌥⌘↑` / `⌥⌘↓` one place in the level, `⌥⌘←` out of the group after it, `⇧⌘N` a new group;
`logic/picker-edits.ts`), a row dropped on a group's moves into it at its end, a right-click pops the favourite's menu
up; the kit draws `ui.picker.favourites-hint` under the rows. Every edit is `edit_favourites`; `update` makes an open
favourites picker anew after each change, keeping the group shown while it is there (else the top level) and each item's
id, and so does a zones' change. A letter that is whitespace or a control is refused `favourite-letter-invalid`
(`FavouriteProblem::InvalidLetter`). An agent picks a favourite (`pick`) and never edits one.

**The threads of the navigation** (plan 010), all in `crates/engine/src/navigation/`; none holds the engine's lock while
it reads the disk or writes a file:

| Thread | Started by | Waits for | Its limit | Ended by |
| --- | --- | --- | --- | --- |
| `commander-session` | `Engine::new` (`saver.rs`), one for the launch | a session to write, the latest one alone | none for a write; one equal to the last written is not written | `Engine::shutdown`: the last session is written first, waited for inside the shutdown's 5 s, then left to the process's end |
| `commander-completion` | `complete_folder` (`go_to.rs`), one a text whose folder is on a disk | the listing of that folder | a network volume's 5 s | its listing's end; the token set by the next text, the question's close or the shutdown |
| `commander-real-path` | the answer of Go to folder (`go_to.rs`, `spawn_typed`), before its listing | `real_path` of the typed path | none | the disk's answer, then the listing's own thread; an open that took its place meanwhile |
| `commander-picker` | a history or recent picker that opens (`pickers.rs`) | `is_folder` of each folder on a disk zone, one after the other | none | its last folder; the token, looked at between folders, set by the picker's close or the shutdown |
| `commander-favourites` | the start, and a look at the zones in which one came (`favourites.rs`) | `is_folder` of each favourite it may look at, one after the other | none | its last folder; the shutdown, looked at between folders |

While the folders of a panel sorted by size are being sized or counted, the sizes fill in where the rows stand and
nothing moves. When the work ends the panel is sorted once, by the sizing's own worker before its last publish, so the
end is one `PanelChanged`; `cancel_sizing` publishes the panel and starts a sort that puts the folders already sized in
their places. An open or a refresh stops the work without a sort, as its rows are replaced; when it fails, the places of
the rows it leaves are computed while the panel still shows `Loading`, then the panel, its rows in place, and
`OpenFailed` are queued under one lock, so nothing comes between them and an open cancelled meanwhile says nothing. A
re-read drops the sizes with the rows, so the folders are by name again.

A row's size is a `SizeView`: `bytes` for a file or a link, from the listing; `unknown` for a folder until it is sized
and for the parent row; `counting` while a folder is sized; `counted` once it is, with `partial` when a folder below it
could not be read. `EntryRef.size` is the size only when whole (`SizeView::known`).

The breakdown is a view of its own over a panel, one at a time: the engine lists the folder the cursor is on and walks
each of its child folders through the zone's `FolderSource` on a worker (links are counted as themselves, never
followed), publishing as lines are counted. The core orders it (the largest first), computes the shares in per mille and
cuts it at 500 lines, summing the rest in one `others` line; the UI only draws it. When its zone is gone or cannot be
used any more it ends as it is: what was not counted is partial.

A folder is sized only on the user's command: `size_folders` (the selected folders or the cursor's, or every folder), or
Space that selects a folder of unknown size when `core.panels.space-sizes-folder` is on (unselecting never sizes). A
folder already `counting` or `counted` is not sized again, the parent row never is, and nothing is sized or counted
while an open is pending. The walk (`crates/engine/src/walk.rs`) lists the folder and every folder below it through the
zone's `FolderSource` with an explicit stack: a folder is walked, a link counted as itself and never followed, a folder
on another volume than the folder listing it (`Entry::other_volume`, set by the local source by the operations'
mount-point rule) counted as one folder and never listed, though the folder the user points at is walked whatever its
volume, a folder that cannot be read counted as unreadable (the size is `partial`) while the walk goes on, unless the
source itself is lost (`SourceError::is_of_the_source`: gone, silent, busy, locked): then the walk ends, the rest counts
as one unreadable folder, and no other folder is asked for, as each question could be a new try to open the phone; hard
links are counted each time they are listed, and the size is the logical one (the bytes the listing gives, not the
blocks on the disk). Each sizing runs on one worker thread of its own (`commander-sizing`, `crates/engine/src/sizes.rs`)
and walks its folders one after another; a size is stored only while its token holds and the panel still lists the row.
The panel is published at most every 100 ms (by `Clock::millis`) and always at the sizing's end. A re-read, another
folder, `cancel_sizing` and shutdown cancel it; a folder whose sizing was cancelled is `unknown` again. With a selection
the status line says its size (`core.panel.summary.sized`): the selected files' and links' bytes and the selected
folders' whole sizes, or "at least" that sum (`core.panel.summary.at-least`) while a selected folder's size is not
whole.

"Count the selection" (`count_entries`) walks the selection or the cursor's entry as a sizing does, on a worker
`commander-counting` whose token joins the panel's sizings, so the same events cancel it. Files and links are counted
from the listing, folders are walked; the status line says the bytes so far (`core.panel.counting`), at most every
100 ms, and then the counts
(`core.panel.counted`, or `core.panel.counted.partial` with the folders that could not be read), and each folder walked
to its end gets its size in the column. A count of files and links only is said at once, without a worker.

A `PanelView` does not carry the whole listing: it carries a window of at most 256 rows (`RowWindow`: the index of
the first row and the rows), the total, the cursor's entry and index (`CursorAt`) and the count of the selection. The
panel keeps the window (64 rows at the start); a cursor move shifts it so the cursor stays inside, and `show_rows`
sets it, clamped to `1..=MAX_WINDOW` (256, `commander-engine`). The modern kit asks for the rows it draws and 8 rows of
overscan each side; `PageUp` and `PageDown` move by the window's size less one row, so a page is about 16 rows longer
than the screen. A new listing keeps the window's size and starts it at the first row, then shifts it only as far as
the cursor needs: a cursor that lands far down ends on the window's last row. `show_rows` never moves the cursor. 100 000 entries cost one listing, not 100 000 rows per event: a `PanelChanged` of 64 rows is about 8.7 kB of
JSON whatever the folder's size.

The selection is the engine's too (`Panel.selected`, ids of the listing). `select` applies a `SelectRequest` under the
lock and publishes the panel before it returns: a toggle (Space also moves the cursor on,
`core.panels.space-advances`), Shift with an arrow (the rows the cursor leaves take the state the first did not have),
all, none, invert, the same extension (files only, case ignored) and Restore. The parent row is never selected. An
accepted operation keeps its panel's selected names with the folder (`State.kept`); Restore selects again those still
listed, only in that folder.

An open that fails leaves the panel in its folder: while the new folder is read the panel keeps its old rows and shows
`Loading`, a failed read takes it back to them unchanged (by size, the folders sized meanwhile are put in their places)
and sends `OpenFailed` with the source's text. A network volume that does not answer may show its last listing instead
("Zones"), and `OpenFailed` follows that. Only a panel with no listing to go back to (the first listing, a zone that is
gone) and none to show shows `Failed`.

A folder below its zone's root lists the parent row `..` (`EntryKind::Parent`) first, counted in the total; the panel
builds it, so no source ever returns it. It cannot be selected and is never part of a `Target`, and the status count
leaves it out. Opening it, `Backspace` or `⌘↑` is `open_parent`, a click on a folder of the path is `open_ancestor`;
both put the cursor on the folder that was left. `open_parent` goes one level above the folder the panel is heading to
(its pending open's, counted by that zone's root, else the one shown), so quick presses go up one level each;
`open_ancestor` counts its depth in the folder shown, as the path is drawn from it.

The panel's folder reaches the UI as a `PathView`: its names from the zone's root down (`segments`) and where the path
bar starts (`start`, a `PathStart`). The engine sets `PathStart::Home { depth }` when the folder is the home folder or
below it on the startup disk (compared by zone and by path components; `depth` is how many folders the home folder is
below the root), so the bar starts with the user's name and the folders below it; anywhere else (above home, another
volume) it is `ZoneRoot` and the bar starts with the zone's name (the user, 2026-12-09). The UI only maps it: each
crumb opens `open_ancestor` with its depth below the zone's root, so `..` and `open_parent` from home still go up to
`/Users` and the root.

### The viewer

The viewer shows one file over both panels (`crates/engine/src/viewer.rs`, `crates/core/src/viewer/`). It only reads.
`viewer` (`ViewerRequest`) opens what the cursor of a panel is on, shows it in another of its modes or at another place,
reads it again or closes it; the view is `Snapshot.viewer` and `ViewerChanged`. No row and the parent row are refused
`nothing-to-view`, a zone that is leaving as every command there, a viewer that is not the open one and a mode its file
does not have `unknown-viewer`.
The row and its zone are those of the folder shown, also while another one is being opened.

- **A session** (`viewer/session.rs`) is one file shown: its last view, where it is, the `FileStamp` it was looked at
  with, a cancel token and the mailbox of its worker. Each has a new `ViewerId`. `begin` makes it under the lock and
  `spawn` starts its worker once the lock is released, the one way to a session. The first word is said under the lock:
  when `Engine::viewer` returns, the snapshot holds the file's name in `Opening`, or the new mode, with `Opening` where
  its body is not at hand.
- **The worker** is the thread `commander-viewer`, one a session. It takes its work from the mailbox, which keeps one
  waiting request of each kind, numbered and given in the order they came: a newer one takes the place of the older of
  its own kind alone. It waits there while the file is shown, so an open viewer is one idle thread, or two once a text
  was shown ("The lines", below). A panic of the disk's adapter is `Failed` and the next work is done; a thread that
  cannot start is `Failed` too.
- **The modes**: every file has `text`, `hex` and `info`, and a picture `image`, a CSV or TSV file `table`, a JSON or
  XML file `tree`, a Markdown file `markdown` and an HTML file `html` before them, in which it opens. A text, by its
  first bytes, opens in `text`, a document that macOS draws on the info, and a file of unknown bytes in `hex`, so F3
  shows something of every file. A folder has the info alone. A look keeps the mode the user chose while the file still
  has it.
- **The info** comes in two events: the facts (`ContentSource::facts`: name, size, created,
  modified, permissions, owner, group), then the kind, by `detect` of `commander-content` on at most the first 64 KiB.
  A file whose bytes cannot be read keeps its facts, and `Failed` says why (`core.viewer.failed.*`). A look replaces the
  facts, so each stands once.
- **A text** (`viewer/text.rs`) is shown without being read whole: `ViewerBody::Text` is a window of its rows, at most
  `VIEWER_ROWS` (256) and `WINDOW_BYTES` (1 MiB, counted decoded), about one place. `Show` asks for a place
  (`ViewerPlace`: the start, the end, a byte, or a part of the file, of 10 000) and how many rows before it are wished
  for; the body names the row it found there (`anchor`) and the file's size.
  - **The window**: the row at the place first, whatever its size; then the wished rows above it in at most half of the
    bytes, then rows below, and at the file's end more above. The rows are read 32 at a time through `Blocks`, made for
    each window, so a read is a block of 64 KiB and the end of a file of any size costs at most 2 MiB. A page that does
    not get past the place asked for is the end: a file cut under its reader is not asked for more. The end of a line
    alone after a cut of a long line is counted in the row before it, so no empty line is shown that the file lacks.
  - **The place** is the session's (`Shown.place`): it goes from mode to mode and through `Reload`; after a file that
    shrank it is the end. The encoding is guessed from the first bytes (`TextShown`); what is no text is read as UTF-8,
    `guessed`, unless it has a byte order mark.
  - **Another encoding** (`SetEncoding`) is one of `TextBody.encodings`; any other name changes nothing. It is the
    file's (`Shown.encoding`): it outlives the mode, a `Reload` and a change of the file, not the file, and is stored
    nowhere. The rows about the same place are read anew and those shown stay until then; `None` goes back to the guess.
  - **The lines** are counted by a thread of their own, `commander-viewer-index` (`viewer/lines.rs`), at most one a
    session, begun once the first rows were told. It reads the file once, 1 MiB at a time with no lock held and as a
    reader of the zone, and gives each block to the `LineIndex` under that one's lock; it begins no block while rows are
    read, looks at its token before and after each read, and goes on in another mode. Another encoding, a reload and a
    file that changed cancel the count, and the same thread takes the next one once it is back from its read, so a disk
    that hangs holds one thread. It holds a clone of the session's `Held`: a closed session is `away` until both are
    back.
  - **What it tells**: the worker, by the mailbox, once the end of the rows shown is counted, once a line that is waited
    for is, and at the end. The worker then numbers the same rows (`TextRow.line`, `None` on a row that goes on), says
    `endings` and the facts (Encoding, Line endings, Lines) and publishes the same window, its anchor unchanged.
  - **Rows never wait for their number.** Rows read later have it at once when nothing is read for it: at the start of
    the file, about a line that was asked for, and where the window overlaps the one shown (`Numbers`,
    `viewer/text.rs`). Else they are told first, then the worker reads one block of the index and tells the same rows
    with their numbers. A window inside one long line is asked about once: it has a number, and no row to show it on.
  - **`ViewerPlace::Line`** waits until its line is counted, the rows shown staying, and a line past the last one is
    the end. The wait is one wish (`Session::end_wish`): a newer place, a search, another mode or encoding, a reload and
    a step through the folder end it. A refused go to and a `Show` that only fills the view (`fills`) do not.
  - **A count that fails** ends without a word: what is not counted has no number. A block shorter than the file said,
    or `Changed`, is another file: it is looked at again and counted anew, once until the user asks for something.
  - **Highlighting** is the UI's, and the core's part is to name the language and give the text. A text of a language
    of at most `WHOLE_TEXT` (2 MB) is read once by the worker, after its first rows were told, and kept decoded
    (`viewer/whole.rs`; `whole_text` of `viewer/reader.rs`) with its bytes: the body then says `whole`, each row the
    UTF-16 units before it in that text (`start`), and `read_viewer_text` gives it from memory. Another encoding, a
    reload, a change of the file and the close let it go; a text of no language is not kept. A request that comes while
    it is read goes first (`Mailbox::spare`), and the read begins anew after it.
  - **The parsers run in a Web Worker** (`logic/highlight-worker.ts`, which alone loads `logic/highlighter.ts` and the
    chunk of the one language), since no step of a parser can be stopped and a worker can be ended. The UI
    (`logic/use-highlight.ts`, `logic/highlighting.ts`) asks the core for the text, sends it to the worker once and
    keeps none of it; then it asks for the runs of the rows drawn, one question at a time and after it only for the last
    window. The worker is ended after 5 s without an answer, and at once by another text, mode or the close; what it had
    sent is dropped. A row is drawn plain and coloured when its runs come: they are classes (`tok-…`,
    `themes/modern/code.css`) that change no height, and nothing writes a style. A row that is not the text at its
    `start` stays plain, and the text is asked for once more. One answer has at most 20 000 runs, the rows from the top
    one on first; none ends inside a character. Once the scroll is at rest and a row in view had no answer, the rows are
    asked for anew from the one at the top. A parser that keeps too much memory is given up between two steps
    (`logic/bounded-parse.ts`), and an older one (`StreamLanguage`) gets no text with a line over 20 000 characters, as
    an ended worker goes on until its regular expression is done: both texts are plain. A worker that does not start or
    fails leaves the text plain, without a word. `script-src 'self'` of the app's policy covers the worker and its
    chunks.
  - **A search** (`viewer/find.rs`, `Find` and `EndFind`) runs on a thread of its own, `commander-viewer-find`, one a
    session, which waits for the next one while the file is shown and holds a clone of `Held` as the count does. The
    `Finder` of `commander-content` goes through the rows of about 1 MiB at a time, forward or back; it begins no block
    while rows are read. A line that was cut into rows is searched with 1 024 characters of the rows beside it, so a
    match over a cut is found once and marked in both rows; only a match of an expression that is longer may be missed,
    be cut short or come in parts. A new search, `EndFind`, another mode, encoding or file, a reload and the close
    cancel the one under way, so a disk that hangs holds one thread however much is asked for.
  - **No expression holds the viewer.** One that may match nothing is started again at each character of a row, which
    costs the square of its length. So the search and the marking look at their tokens before each run of the expression
    over a row or the rest of one: a new search or its end takes the marks still looked for away (`Marker.unwanted`) and
    the rows come without them, another place takes the rows away too. Rows read while a search for something else waits
    get no marks at all, whatever asked for them. The marks of one window have a budget of work (`MARKS_WORK`): the
    bytes handed to the expression times its pieces (`find/size.rs`: its characters, classes and groups with the
    repetitions written out, as the engine follows that many at once at worst; read from the form `regex-syntax` parses
    it to; a text has one for each place of its first character in it). A run that found a match is charged only up to
    the next character that no piece matches, or as far as the longest match goes. A run is charged before it begins, so
    one that alone passes the budget is never begun. Past the budget the rows are shown without the marks not yet found,
    except the found one. An expression that compiles to more than `REGEX_SIZE`, has more than 2 048 pieces, is longer
    than 4 KiB or is nested more than 200 deep is refused in words of its own.
  - **Where it begins**: the same query goes on from the place found, another one from the place of the last `Show`. It
    goes on from the other end of the file once. `Searching` says how far it is, by a `Throttle`, within a slow block
    too.
  - **What it tells**: the thread leaves its answer, and the worker publishes the place (`FindView`), the rows about it
    and their marks (`TextRow.marks`, in UTF-16 units) in one event. The rows shown stay when the place is among them.
    One rule finds and marks, so what is found is always marked, past `WINDOW_MARKS` too. A failed read is `NotFound`
    with a note, which goes with the search; a file that changed is looked at again and searched anew once. The query is
    in no `Debug` text, log or answer to an agent.
  - **The latest place wins.** `Show` writes it under the lock, cancels the read of the one before (`Session.turn`, as
    another mode does) and wakes the worker; that token is looked at between two blocks and again under the lock before
    the rows are published, so rows or a failure of an older place are never told. `Show` in another mode changes
    nothing but the number heard. The rows of a file that changed stay until the new ones are there. A text that cannot
    be read is `Failed` in its own mode, and a picture of the same file is still given out.
  - **Which request the rows answer.** `Show`, `GoTo` and `Find` carry `asked`, a number of the sender's own that rises.
    `TextBody.answers` is the last one heard once no rows are waited for (`Session::say_answers`), also with the same
    rows, after a request that a newer one replaced, a reload or another encoding; the number of a search counts once it
    ends. A `Show` or `GoTo` below the last number heard was overtaken on its way, as the commands run side by side, and
    is dropped; it is answered at once when no rows are waited for that would (`answer_dropped`). A `Show` that only
    fills the view does not make a `GoTo` late. `TextBody.gone` is the number of the last `GoTo` or `Find` that moved
    the text and is shown. Both begin at 0 with each file.
  - **Go to** (`GoTo`, `⌘L`) takes the text typed, which is in no `Debug` text or log. `read_place`
    (`crates/core/src/viewer/place.rs`) reads it without a float: a line, a part of the file to two decimals, or an
    offset (`0x…`; in hex a number alone). What is none, and a mode without rows, is `go-to-refused`, said under the
    field. In hex the field and the refusal speak of a part or an offset alone: bytes have no lines. A place is a `Show`
    with 96 rows before it, so a line that is not counted yet waits as above. Once `TextBody.gone` is its number the UI
    puts the row at `anchor` at the top, held before or not. The UI's wait (`goings.ts`) ends at the user's scroll, key,
    search or other go to, at the wrap and at a choice of the encoding: it then tells the core where the text is,
    waiting for no answer, and does not follow a place that was on its way. The rows it asks for while it waits, as a
    view grows, are sent with `fills`. One bar is over a text at a time, so `⌘L` ends a search.
  - **Copy** (`viewer/copy.rs`, `⌘C`) takes two places, or all, and reads the text between them from the file, in the
    encoding of the rows shown: never the rows on screen, which show signs for control characters. A place is a row's
    offset and UTF-16 units in it; one inside a pair goes before it, one past the text is its end. The file is read 64
    KiB at a time, line ends as it has them, nothing added where a long line is cut, no byte order mark. Above
    `COPY_LIMIT` (16 MiB, of the file before the first read, then of the text as it grows) nothing is copied. It runs in
    the session's worker; a newer copy takes the place of a waiting one, and another file, mode, encoding, a reload and
    the close drop it. It carries the `TextBody.read` of the text it was selected in: once the file was read again,
    nothing is copied, also while the rows of the file before are still shown. What came of it is `ViewerView.said`,
    which the next request to the viewer empties; a file that changed is not copied but looked at again. Copy ends the
    wait for a line, as every act of the user does.
  - **Bytes** (`viewer/hex.rs`; `hex.rs` and `find/bytes.rs` of `commander-content`) are what `hex` shows, by all of the
    above but the lines: `ViewerBody::Hex` is at most `VIEWER_ROWS` rows of 16 bytes, found by arithmetic in one read of
    at most 4 KiB, each with a character a byte, the ASCII one or a dot. `answers`, `gone` and `read` are as a text's.
    - **The place** is the one of the text, so both modes show the same part of the file. A row that only holds it does
      not move it: from byte 100 hex shows the row at 96, and the text comes back to 100.
    - **A search** reads `FIND_BLOCK` and a pattern's length less one more, so a match over a block's border is found
      once; the next match is the first that begins after the one before, so matches may overlap, and their marks are
      joined. `FindHow::Bytes` takes pairs of hex digits (`4D 5A`), at most 4 KiB of them; a text is looked for in the
      encoding of the text mode, in either case unless `match_case`, and an expression is taken as a text. A change of
      the mode ends the search, as it drops a copy that waits.
    - **A copy** (`CopyWhat::Bytes`) is the bytes as pairs of digits, which the search takes back, or as the text they
      are in that encoding, where a character cut by an end of the selection is `U+FFFD`. `COPY_LIMIT` is that of what
      is written, so a third of it in bytes as digits.
  - **A table** (`viewer/table.rs`; `table.rs` of `commander-content`) is a CSV or TSV file of at most
    `STRUCTURED_LIMIT` (50 MB), read whole and parsed once, then kept with its sort: `ViewerBody::Table` is a window of
    its rows, at most `VIEWER_ROWS` and `WINDOW_BYTES`, the row at the place always, each cell cut at 1 024 characters.
    `answers`, `gone` and `read` are as a text's.
    - **Its steps**, the read, the sort and the window, are the worker's: neither the lock nor a reader is held while it
      parses or sorts, and the token is looked at between two blocks of either. Another mode, encoding or sort, a reload
      and the close end them (`Session.turn`); another place waits for the same table.
    - **The place** is a row in the order shown (`ViewerPlace::Row`) and the table's own: the one of the text and the
      bytes stays. `Offset`, `Line` and `GoTo` are none of a table's.
    - **`SortTable`** sorts by a column up, then down, then not at all, numbers by value and words as a panel sorts
      names, empty cells last both ways. It ends the search and goes to the first row. A reload, a changed file and
      another encoding forget the sort.
    - **A search** (`viewer/rows.rs`, `find_row`) goes through the whole cells row by row in the order shown, round the
      end once. `Found` has the place of the row; a row with a match is `marked`.
    - **A copy** is of the whole cell or the cells of a row with a tab between two (`CopyWhat::Cell`, `Row`, by the
      number of the row in the file), or `All`, the text of the file. An empty cell is copied as the empty text; a cell
      or a row that is not there copies nothing.
    - **What is no table**, or above 50 MB, 1 000 000 rows or 1 000 columns, is shown as text with a note that says so
      (`fall_back`), and loses the mode until the file is read again or in another encoding.
    - **The UI** (`logic/held-table.ts`) holds the rows about the view, asked for a window at a time, and the cursor,
      which its keys move and ⌘C copies. The kit's `Table` is a `grid` that draws only the rows and the columns in
      view.
  - **A tree** (`viewer/tree.rs`; `tree.rs`, `json.rs` and `xml.rs` of `commander-content`) is a JSON or XML file of at
    most `STRUCTURED_LIMIT`, read whole and parsed once, then kept with its folds: `ViewerBody::Tree` is a window of the
    nodes not folded away, cut as a table's. Its steps, its place, its fall back to the text and what ends them are a
    table's too, by the same code (`viewer/rows.rs`).
    - **The reader** is a loop with a stack of its own, never a recursion, and allocates nothing a value: a node keeps
      places in the text. A value inside more than 512 others, or one above 2 000 000, stops it at once, and it looks at
      the token once a MiB. A number stays as it is written, and so do the order and the duplicates.
    - **XML** goes by `quick-xml`'s events into the same arena, with the same two limits; an attribute is a node. It
      looks at the token between two events and at each attribute; one event, of 50 MB at most, takes under 0.2 s. The
      document type is skipped whole, so no entity of the document is expanded and nothing outside of it is opened. A
      value is what is written with its references read, built only when asked for.
    - **`Fold`** opens or folds a node by its number, its place in the file whatever is folded, and leaves the window
      where it is. It changes the places of all rows below, so each change of them is counted in `folds`, and rows of
      two counts are never shown together. It ends a search under way; one that found its node stays on it. At first the
      root alone is open. A reload, a changed file and another encoding forget the folds.
    - **A search** goes through the names and the values, whole, in the order of the file, folded or not. Every node
      above the one found is opened.
    - **A copy** of a node (`CopyWhat::Node`) is its own part of the file, unchanged; `All` is the text of the file.
    - **The UI** (`logic/held-tree.ts`) shares the rows held and the cursor with the table (`logic/held-rows.ts`). The
      cursor stays on its node when what is above it folds, and goes to the branch that hides it. The kit's `Tree` is a
      `tree` that draws only the rows in view.
  - **A document** (`viewer/pages.rs`; `commander-markdown`) is a Markdown file of at most `MARKDOWN_LIMIT` (8 MiB),
    read whole and parsed once, then kept: `ViewerBody::Markdown` is all of it, shared by the views, and `read`, which
    counts the looks. A larger one falls back to the text as a table does; its notes (`note.cut`, `note.remote-images`)
    go with the mode.
    - **The parser cannot be stopped.** It runs on the session's worker, off the lock and with no reader held. Another
      mode, another encoding, a reload and the close go on without it, and what it gives after that is dropped; a panic
      of it is `failed`, the other modes staying.
    - **Its addresses**: a link is a number in the view, its address staying in the session; only one into the document
      itself says where. An image of the folder gets an address of the channel, one on the web is counted and has none,
      any other has none. So nothing in the UI can load or show an address of the file.
    - **The page** (`logic/use-document.ts`, `themes/modern/markdown-page.tsx`) makes an element of each node and never
      sets markup, which `no-raw-markup.test.ts` holds. It is drawn a step at a time as its end comes near
      (`document-start.ts`: 60 blocks, counted however deep they are, 3 000 parts of lines or 100 000 characters), ten
      steps a frame on the way to a heading, to a footnote or to the end, and what was drawn stays. Code gets its
      colours while it is in view, one block after another by the one highlighting worker
      (`logic/document-colours.ts`), at most 20 000 runs of it, so the rest of a very long block stays plain. The place
      is kept over the modes and a reload.
    - **A place gone to is one wish**: a heading of the outline, a footnote, the end, and the place kept while the
      document is drawn up to it. It is done once it is reached, and a scroll, a key, a press or another mode on the way
      ends it; `DocumentModel.target` is taken once, so no page drawn anew follows it again.
    - **Escape** hides the outline, and the next one closes the viewer. The outline and the bar that searches are never
      shown together, as a search shows the text.
    - **The web view's own menu** does not open on a picture (`kit/stop-menu.ts`, the rule of the picture mode too).
      Code or a table wider than its place is a stop of Tab with a name, and `←` and `→` scroll it (`use-sideways.ts`);
      every other key there is the page's.
    - **The selection** of a part is the web view's own, and so is its `⌘C`. Select All and `⌘C` without a part copy the
      text of the file, and a search goes to the mode `text`.
  - **A page** (`viewer/pages.rs`; `commander-html`) is an HTML file of at most `PAGE_LIMIT` (16 MiB), read and made
    safe on the same way as a document, with the same ends: `make_safe` runs on the worker, off the lock and with no
    reader held, and what it gives too late is dropped. A larger file and one nested too deep (`TooDeep`) are shown as
    text. `ViewerBody::Html` holds the address of the page and nothing of it; a file whose name is not UTF-8 has no
    address, so it has no such mode.
    - **The page is in its channel** (`From::Page`, `ShownPage`), with the token its links were written with, and
      nowhere else: `Paged` knows only that it is there. So the page, its token and its channel come and go as one,
      under one lock. Another mode keeps them; another encoding, a reload, a changed file, a failed read, of another
      mode too, and the end drop them.
    - **What was left out** is said in this order, each with its count but the scripts: `note.scripts`, `.frames`,
      `.remote-images`, `.media`, `.remote-styles`.
    - **On the screen** (`HtmlPage` of the kit) it is one frame with an empty `sandbox` (`PAGE_SANDBOX`), a new one for
      each address, on a white ground. A frame with the focus gives the window no key, so a press in it gives the focus
      back a frame of the screen later, what it selected staying selected (`usePageFocus`, `kit/page-frame.ts`); at once
      would be too early, WebKit gives the keys to the frame after that. Tab goes into the page, and out of it back into
      the viewer.
    - **`⌘C` and `⌘A`** after a press in the page are done there: on the keydown it gets the focus (`lendPageFocus`,
      `kit/page-focus.ts`) and the web view or the native menu goes on with the chord; 100 ms later the viewer has the
      focus back. The window reads nothing of the page. The Edit menu chosen by the mouse is not helped. After Tab into
      the page the keys are the page's, also after a press in it: `Escape` closes nothing until Tab has left it. A
      search goes to the mode `text`.
    - **The navigation hook** lets a frame go to that very address, its fragment aside, and to no other
      (`Engine::page_navigates`): it looks at the view under the lock and reads nothing.
    - **A click on a link** comes to that hook as an address of the channel, and the answer is always `false`: the web
      view goes nowhere. `read_click` (`viewer/links.rs`) takes `f/<rest>` for a file of the root and `l/<n>` for the
      n-th address of `ShownPage.links`, by the token of the page shown alone and only as the engine writes them; the
      rest is nothing. The list and the token are looked at under one lock, so a number never meets the list of another
      page. What `read_address` makes of it waits in the mailbox as `Work::Click`, one at a time, and the worker gives
      it to `links::go`, the way of a document's link below. Each has a number, and the one that
      counts is kept in the session (`Session::clicked`): a newer one takes its place, another mode, encoding or file, a
      reload and the close leave none, and the worker does no other, not even one it already took. One on the web is
      dropped at the hook while an address is asked about or opened, so a page that asks again and again brings one
      question, and none after its answer.
  - **The links of a document** (`viewer/links.rs`), and from `links::go` on those of a page. `Follow` names one by its
    number, while the document is what is shown; the window holds no address. A link into the document is gone to by the
    window itself. Of the others (`read_address`):
    - **A file of the folder** is looked for by the worker (`Work::Follow`): the root joined with the path is resolved,
      every link on it followed, and the result must be below the root, else `core.viewer.link.outside` is said and
      nothing of it is read. Then it is shown in the same session under a new `ViewerId`: the document's token is dead
      before that view is published. The root stays the folder of the first document, so a file below it may lead up
      again, and never above. Each look at such a file asks again that its path resolves to itself, and its stamp holds
      every read. The last press counts; another mode, encoding or a reload ends it.
    - **An address of the web** is asked about (`Asker::OpenAddress`, `AskedBy::Viewer`): the whole address, and by
      `ascii_hosts` the host in ASCII when it is written in other letters. One question at a time; it ends with its file
      (`end_old_question`, at every view). After Open, off the lock, the thread `commander-viewer-open` gives that very
      address to `Desktop::open_address`; while one is under way no other is asked about, so a browser that hangs holds
      one thread. `core.viewer.link.failed`, or `.mail-failed` for a `mailto`, is said when it did not open and the file
      is still shown. The window's model of the question is `guarded`: by `useAnswerPress` Open takes no press that was
      meant for what lay there before it, and none in the first half second. Another question asks for the same by that
      one property; what holds in every question is said under "UI", "The question".
    - **Any other** is said not to be opened (`core.viewer.link.refused`), a path written so that it leaves the folder
      too: `Address::Refused` has no reason.
  - **The way back** (`WayBack`) holds the last `VIEWER_BACK` (32) files that links led on from, each with its mode, its
    encoding and no bytes. `Back` shows the last one under a new `ViewerId` and reads it anew; `ViewerView.origin` is
    the number it had when it was opened first, by which the window finds the place it was scrolled to. `Browse` and
    another `Open` empty the way, and the files of a zone that is gone leave it.
- **A folder** has the info alone: its facts without the size, then, once `walk` ends, how many items it holds (files,
  folders and links) and their size. Nothing is counted on a network volume. A folder counted in part has a note with
  what was counted (`Tally::text`, "… at least … could not be read"); one that could not be listed at all has no
  figures and the note `core.breakdown.unreadable`.
- **An agent** reads of a viewer and of the quick view what `read_window` gives (`viewer`, `quickView`; `viewer_of` of
  `commander-control`): the file's name, its mode and modes, its notes, why nothing is shown and its place among the
  pictures; nothing of its body, its facts, what was found or said, or a link's address. The events of the viewers are
  seen by a player's waits and told to no agent.
- **A link** is followed for the user's `Open` alone: `ContentSource::resolve`, then what it leads to is shown under its
  own name, with "Points to" and the note `note.link`. Before anything is read there the session goes to the zone that
  holds the resolved path (`ZoneTable::zone_at`), whose end or eject then closes it. A link to nothing, into no zone or
  into one that is leaving is shown itself, as gone. A reload stays with what the link led to, and a file that became a
  link meanwhile is shown as that link, not followed.
- **A phone's file** has the name, the size and the time of its row; a phone's folder its name and kind alone. The file
  is read whole by `zone_whole` (`crates/core/src/zone_files.rs`), 64 KiB at a time with the token looked at between
  two, up to `PHONE_LIMIT` (64 MiB), and kept in the session: every mode reads those bytes. A larger one is not opened.
  A phone's path is never read on the disk.
- **A file that changes**: a read that finds another file, or the same one rewritten (`Changed`), looks at it again and
  is answered once more, with `note.changed`; a second time in a row is `failed.changing`. One that has only grown gets
  `note.grown` once. Nothing else is read again unasked: `Reload` looks at the path from the start, the `ViewerId`
  stays.
- **What has nothing to read**, a folder or a file whose look failed, shows the same body in every mode
  (`Shown.unread`): `SetMode` answers with it at once.
- **Its reads** (`viewer/reader.rs`, `ShownBytes`) go through `ContentSource` with the stamp, never under the engine's
  lock, each inside `Readers::enter` with the token looked at after entering. No file stays open between two.
- **Two tokens**: the session's own, set by its end, and `Session.work`, a new one for each work its worker takes. The
  reads, the walk of a folder and the read of a phone's file look at the second. The end of the session and `Reload`
  cancel it under the lock, so a reload never waits for a walk or for the rest of a phone's file: a walk stops within
  the folder it lists, a phone's file between two blocks: a block whose bytes come is waited for, a silent one is not.
- **An answer is published** only while its session is the one shown and its work is not cancelled, looked at under the
  lock that queues the event: nothing late follows a close, a newer file or a reload. What was asked for a mode that was
  left is dropped the same way.
- **The pictures macOS decodes** (`is_decoded` and `decode`, `viewer/picture.rs`): every picture the window is not given
  as it is (HEIC, AVIF, TIFF, RAW, ICNS, PSD, JPEG XL, and those of the rule below whose size is unknown or above
  `PICTURE_PIXELS`), but no SVG and none above `PICTURE_LIMIT`.
  - **The order**: the facts are told with the body `Opening`; the file is read whole, 1 MiB at a time with the work's
    token between two (a phone's is held already); the reader is given back; then `Previews::picture` is asked for at
    most `PICTURE_SIDE` (8 192) pixels a side. No lock and no reader is held meanwhile, so an eject and a close do not
    wait. Nothing stops a decoder: an answer after the close, the next file or a `Reload` is dropped, and the thread
    counts among those not back.
  - **Asked once a file** (`Shown.decoding`): another mode keeps the answer, also one that comes while the info is
    shown. A PNG above `PICTURE_LIMIT` is asked for once more with half the side. A refusal and a panic are `Failed`
    (`core.viewer.failed.picture`) in the mode `Image`; the info stays.
  - **`MacPreviews`** judges the size by the properties before it decodes: more than 400 million pixels are refused.
    `ImageIO` is then asked for the reduced picture alone, but may hold the full one meanwhile: one decode was measured
    at 0.4 to 2 GB (the design, "Risks"). The frame is the first, of a HEIF the one it names its primary, of an ICNS
    the largest.
  - **A picture that was cut off** is drawn as far as it goes when `ImageIO` calls it complete, as it does a PNG, a
    JPEG, a BMP, a PSD and an ICNS; nothing says so. Any other is `Failed`.
  - **An exception of Objective-C** inside `ImageIO` is not caught and ends the app: `catch_unwind` holds a panic of
    Rust alone. The idea [`decode-in-a-helper.md`](../ideas/decode-in-a-helper.md) would hold it.
- **What macOS knows of a file the viewer does not draw** (`viewer/info.rs`): the info of a `Drawn` or `Binary` file is
  told first, and then its worker does `Work::Preview`: it asks `Desktop::default_app` and tells the fact
  `core.viewer.fact.app`, then asks `Previews::thumbnail` for at most `PREVIEW_SIDE` (1 024) pixels a side and tells
  `ViewerBody::Info.preview`, an address of the channel as that of a decoded picture. So the app waits for no thumbnail,
  another file's neither.
  - **Never asked** for what the viewer shows itself (a picture, a page, a document, any text), for a phone's file, and
    for one that is in the cloud alone or is no regular file by a look taken before the wait for a turn. The path is the
    resolved file's, never a link's. A folder, a bundle among them, has its app and no thumbnail.
  - **The name counts too** (`is_named_as_shown` of `commander-content`): macOS draws a file by its extension, so an
    `x.html` with the bytes of a PDF would be drawn as a page by rules that are not ours. A file whose name, or that of
    the link that led to it, is of a page, a document, a table, a tree, a text or a picture has its app alone.
  - **Asked once a file** (`Shown.is_previewed`), when its info is first shown: unknown bytes open on the hex and are
    asked about at `Info`. A refusal, a silence and a panic leave the info as it is, without a note.
  - **The wait** holds no lock and no reader. At most `THUMBNAILS` (1) is waited for in the whole engine
    (`viewer/decodes.rs`). Another mode, another file, a reload, the close, an eject and a quit end the wait for that
    turn at once and that for the thumbnail within `CANCEL_LOOK` (50 ms: a `CancelToken` wakes nobody), which tells
    macOS to stop. What comes later is dropped, and the info asks for it anew when it is back.
- **The main thread** alone may use AppKit: `AppDesktop` (`app/tauri/src/desktop.rs`) sends it the act and waits
  `DESKTOP_WAIT` (2 s) for it to begin. One not begun by then is given up and never done later; one that has begun is
  waited for, so what is said is what happened. The engine's lock is not held meanwhile. The close of the Quick Look
  panel is never given up: a main thread that is late does it later, in its turn. `default_app` alone is asked on the
  worker's own thread: macOS looks at the file, whose disk may not answer, and the window must not wait for it.
- **The Quick Look panel** (`viewer/quick_look.rs`) is macOS's own, opened by `QuickLook`: Space in any mode, or the
  button of the info (`ViewerBody::Info.quick_look`, true for a file or a folder of a disk in the full viewer). It is
  the user's own press, so it opens on any file of a disk, also on one the viewer draws. A phone's file is refused in
  words (`core.viewer.quick-look.phone`), the id of the quick view with an error.
  - **The worker looks first** whether the file is there, so a disk that does not answer holds the worker and never the
    main thread. The walk of a folder and the wait for a thumbnail stop for it and begin anew after it.
  - **One thread at a time** asks the desktop, with no lock held (`settle`). Whoever changes what is shown calls it
    after; when another thread is at it, that one does what is left. So a panel that opens after its viewer closed is
    closed at once. Only a panel that this engine opened is closed.
  - **It closes** with the viewer, with the next file in it, at a quit and before an eject: the thread that asks counts
    as a reader of the zone until the panel is gone, and `let_go` closes it before it waits for the readers.
  - **The controller** (`ffi/quick_look.rs` of `commander-macos`): the panel looks for one along the responder chain, so
    ours stands there once, after the main window and before what stood there. It is never freed, as neither the chain
    nor the panel keeps it alive. The user may close the panel, and nobody tells the engine; a second close does
    nothing.
  - **What came of it** goes into `ViewerView.said`. A body without a line of its own for it (the info, a picture, a
    page) has it under it (`ViewerModel.said`).
- **The notes** are of the file or of a body: `Shown.body_notes` keeps the latter by mode, and `ViewerView.notes` is the
  file's, then those of the mode shown (`core.viewer.note.scaled`: the PNG is smaller than the picture).
- **The view channel** (`viewer/channel.rs`) gives the bytes of the picture shown, of the pictures below the folder of
  the document shown, or of the page shown and what it shows of its folder, by an address and nothing else:
  `Engine::serve(path)`, `path` being `/<token>/f/<name>` with its escapes as they came, or `/<token>/p/0` for the PNG
  macOS made of the file, answers `Served::Found` (the bytes, their media type) or `NotFound`, which never says why. The
  shell asks it (below); the window gets the address in the image body.
  - **Which pictures** (`viewer/picture.rs`, one rule for the look and the channel): JPEG, PNG, GIF, WebP, BMP and
    SVG, at most `PICTURE_LIMIT` (128 MiB) and, but for an SVG, with a size in the header (looked for in the first
    1 MiB) of no side 0 and at most `PICTURE_PIXELS` (100 million).
  - **An SVG is bounded first** (`refusal_of`, by `check_svg` of `commander-html`), at the look and again on the very
    bytes that are served: one of which a browser would make too much, or nobody knows how much, is no picture. It opens
    as its text, with the modes Text, Hex and Info and the note `note.too-deep`, or `note.not-xml` with its line; beside
    a document or a page it is `NotFound`. What is refused:
    [`../restrictions/shown-files.md`](../restrictions/shown-files.md), "A drawing is counted
    before a browser draws it".
  - **A `Channel`** is the token, the file's name and where its bytes are: the folder of a disk's file, resolved, or a
    phone's file as it is held, so no disk is read for it; or the token and the PNG macOS made, and then nothing of the
    file itself. The worker makes it for a picture the window draws or macOS decoded; every other file has none, and so
    has a name that is not UTF-8, which has no address (`address_of`). The folder alone is resolved, never the name, and
    what lies there must still be the file whose bytes were read (its device and inode), so neither a link put in the
    file's place nor a swapped folder leads to another one. Another file there, or none, is `Changed`: the viewer looks
    once more by itself.
  - **A document's channel** has its folder, resolved before the document was read below it, and gives any file below it
    whose bytes are a picture by the rule above: no page, no style, no text, nothing through a link that leads out. What
    a file is called does not count. A document has a new token each time it is read; a phone's document has no channel.
  - **A page's channel** gives the page from memory at its own path, as `text/html` with the policy of a page. Of the
    other files below its folder it gives pictures by the rule above and those named `.css`, as `text/css` and at most
    `STYLE_LIMIT` (4 MiB), unless it holds an SVG that would not be given itself (`check_style`); no other page, and
    nothing at all under `l/`. A phone's page is given alone.
  - **Nothing beside a shown file is fetched from the cloud** (`InTheCloud::Refused`), in either view: what a document
    or a page names is given when it and each folder on the way are on this Mac. So it is for the picture ahead and that
    of the quick view. What the user opened is fetched.
  - **The picture ahead** has its name in the same channel, so its bytes are served too, and no third one's. A step to
    it keeps the channel and its token; a step to any other picture makes both anew.
  - **The token**, 32 hex digits, is a new one for each session and each `Reload` and stays when the mode changes. It is
    dead at once when the session ends, by whatever ends it. It protects nothing: the root and the refusals do.
  - **The address** (`read_path`) has the token, `f` and plain names alone, its escapes decoded once: a dot part, an
    empty one, an escaped `/`, a NUL, a broken escape and one that is not UTF-8 are refused. Then it must be the shown
    name byte for byte: another case or Unicode form of it is another file. `p` is followed by one number, in digits
    without a sign or a leading zero, and nothing after it.
  - **The read** is `read_below` from the resolved folder, at most `PICTURE_LIMIT` (128 MiB), as a reader of the file's
    zone and never under the engine's lock, on the caller's thread. The file is opened once and read 1 MiB at a time,
    the token of the session's end looked at before each block (`whole_in_blocks`, `crates/core/src/content.rs`): a
    close, another file, an eject and the quit stop it. What was read is judged again by the rule of
    the look, and the token must still be alive after it.
- **The scheme `view`** (`app/tauri/src/view_channel.rs`) carries the channel to the window. `register` puts it on the
  `Builder`, before `setup`; the channel and the engine are looked up in the app's state at each request, and while they
  are not there the answer is `NotFound`.
  - **Unread, as 404**: any request but a `GET` of `view://localhost/…` without a port, a user or a query. The rest goes
    to `Engine::serve` with its path as it came.
  - **Every answer**, 404 and 503 too, has `nosniff`, `no-store`, `no-referrer` and a policy: a page's own, or one that
    lets nothing load. A body is always whole: no range is answered.
  - **`ask` runs on the main thread and only queues.** A request is of a group, the first part of its path (the token as
    it was asked): 4 of a group are read at a time and 16 in all; 4 096 wait, 2 048 of them of one group, as a page may
    ask for hundreds of pictures at once; the next is answered 503 at once. So a disk that does not answer holds the 4
    threads of its own viewer; four tokens whose reads hang hold all 16 (`HUNG_VIEWERS` times 4), and what the next asks
    for waits. The 16 alone bound these reads: `serve` holds no `Held`, so `Viewers.away` does not count them, and the
    engine may still open a viewer whose requests wait.
  - **When a token ends**, what waits for it is answered 404 and leaves the queue, also while its 4 reads hang, and what
    still comes for it does not wait. The shell hears of it by `ViewerChanged` and `QuickViewChanged`, one of which the
    engine publishes after every end of a token: `EventForwarder` gives each event it forwarded to
    `view_channel::hear`, on its thread `commander-events`, and that asks `Engine::is_token_alive` of each
    token that waits or is read. The quit alone tells nothing.

  | Thread | Started by | Waits for | Its limit | Ended by |
  | --- | --- | --- | --- | --- |
  | `commander-view` | `ViewChannel::ask`, one a request that may be read at once | the read of `Engine::serve` | none: 16 at most, 4 of one token | no waiting request that may be read; a panic below `serve` is answered as 404 and the thread goes on; at the quit it is left to the process's end |

- **The navigation hook** (`app/tauri/src/links.rs`, the plugin `links`) is asked by the web view before the window's
  own page or a frame goes to an address, unless the app's policy (`frame-src`) stopped a frame first or Tauri's `Url`
  cannot parse the address. So `frame-src view:` and the frame's sandbox hold a frame and the hook comes after them;
  the main frame is held by the hook alone, and by nothing for an address it is not asked about, so the UI never
  navigates it (a lint rule). `may_open` lets through the app's own page (`tauri://localhost`), the development
  server's origin in a development run and `about:blank`. Of `view` the engine lets through the page shown alone
  (`Engine::page_navigates`), the full viewer's and the quick view's, and takes any other address for a click in the
  full viewer's, which it hands to its worker; a click in the quick view's page is handed to nobody;
  before the engine is in the app's state nothing is. The hook runs on the main thread: it holds the lock for a moment.
- **A disk that does not answer** holds its own thread alone. `Viewers.away` counts the closed sessions whose threads
  are not all back; `Held`, which each thread of a session keeps, takes one off when the last of them ends, by a return
  or a panic. `Open` is not refused for them: the file takes the place of what was shown and is `Opening` at once.
  While `HUNG_VIEWERS` (4) are away its own thread waits, with no lock held and nothing read (`wait_for_a_place`,
  `viewer/worker.rs`; the one wait of both views, `viewer/wakes.rs`). After `VIEWER_PATIENCE` (1 s) the body is `Failed`
  with the text of `viewer-busy`, and the file is shown all the same once a thread is back. A close, another file, an
  eject and the quit end the wait at once.
- **What ends it**: `close`, at once whatever its disk does; another file opened; its zone gone or leaving
  (`viewer::zones_changed`, so an eject closes it and then waits for its one read under way); the shutdown. What its
  panel does meanwhile, a sort or another folder, changes nothing.
- **Its content stays in the window**: an agent's reads do not hold the viewer, and the goldens' line of
  `ViewerChanged` has the name, the mode, the kind of the body and the keys of the notes, never the body.

| Thread | Started by | Waits for | Its limit | Ended by |
| --- | --- | --- | --- | --- |
| `commander-viewer` | `Open`, `Browse` past a thread at work, the quick view's follower (`session.rs`), one a session | its mailbox; a place, a read, a parser, a decoder, a thumbnail | none for a read; it begins none while `HUNG_VIEWERS` closed sessions are away, which is said after 1 s | the end of its session, once what it is at is done |
| `commander-viewer-index` | the first rows of a text (`lines.rs`), one a session | a read of the file, 1 MiB at a time | none | the end of the count or of the session |
| `commander-viewer-find` | the first `Find` (`find.rs`), one a session | the next search; a read, 1 MiB at a time | none | the end of the session |
| `commander-viewer-open` | Open on the question of an address (`links.rs`), one in the engine | `Desktop::open_address` | 2 s for the main thread to begin | its answer |

**The quick view** (`viewer/quick.rs`) shows what the cursor of the active panel is on, drawn over the other panel,
which stays as it is. `ToggleQuickView` turns it on and off; the view is `Snapshot.quickView` and `QuickViewChanged`,
`null` while it is off. The command is `quick-view` (View › Quick View, checked while on, so a turn either way queues
`MenuChanged`; `⌃⌘V`, in classic also `⇧F3`; an agent's call of it ends once its file is read, `End::QuickViewed`). It
is a second session of the viewer (`Viewers.quick` beside `Viewers.full`), with its own `ViewerId` and token, so all
that is said above of a file's reads holds for it too.

- **One place looks at the cursor**: `quick::look`, which `Inner::send_events` calls under its lock before the events
  of a change are sent. So a cursor moved by a key, a filter, a sort, a listing, a zone that went or an agent is seen
  without a call in any of them. It does no IO, and allocates nothing while the entry is the same: the same path,
  kind, size and date, whatever its id. Another entry becomes `wanted` and wakes the follower.
- **The follower**, the thread `commander-quick-view`, waits until the cursor rested for 80 ms (`QUICK_REST`), each
  move beginning the rest again, then takes the lock and shows what is `wanted` by then. The first file, at the
  toggle, has no rest to wait for. A cursor that went away and came back reads nothing. The answer of a file the
  cursor left is dropped, as that of any session that is not shown.
- **While an open is pending** the panel keeps its rows and its cursor, and so does the quick view: nothing of the
  folder being opened is read. Its listing sets the rows and the cursor under one lock, and the rest begins then. An
  open that fails, and a folder listed again after an operation, leave the same entry, and nothing is read again.
- **What it does not fetch**: a link is not followed (its info, `core.viewer.note.quick-link`), a file or a folder
  that is in the cloud alone is not read (`quick-cloud`), nor a phone's file above 8 MiB (`QUICK_PHONE_LIMIT`,
  `quick-phone`). F3 shows each. By its id it takes `set-mode`, `reload`, `show`, `set-encoding`, `sort-table` and
  `fold`; any other request is `unknown-viewer`.
- **A disk that does not answer** leaves the cursor and the toggle free. The threads of the files left count in
  `Viewers.away` with the full viewer's. While `HUNG_VIEWERS` are held the file waits at `Opening`; the end of one of
  them has it tried again after the rest. Only after a second (`VIEWER_PATIENCE`, that of the full viewer) is it
  `Failed` with `viewer-busy`, so a cursor that moves fast over a disk that answers never meets it.
- **A cursor that walks over PDFs** sees the info of each at once, and its app. A slow thumbnail that was left is given
  up, so the one of the file shown is asked for right after.
- **What ends it**: the toggle; another active panel, or a list or a breakdown on the covered one (`look`: the
  keyboard's place is never under the cover); `cancel_sizing` of its panel when nothing was being sized or counted, so
  Escape stops a sizing first; the shutdown. A zone that leaves ends its file alone: nothing to view is shown until the
  cursor is on another.

| Thread | Started by | Waits for | Its limit | Ended by |
| --- | --- | --- | --- | --- |
| `commander-quick-view` | `ToggleQuickView` (`quick.rs`), one while the quick view is on; no lock is held while it waits | a move of the cursor, then its rest; with too many held threads, one of them | 80 ms for the rest, 1 s for a held thread | the end of the quick view, whatever it waits for; a panic turns the quick view off |

**The viewer's keys.** A key counts in a context (`KeyContext`): `Panels`, or `Viewer` while a viewer is open. Each has
its own merged keymap (`Snapshot.keymap` and `viewerKeymap`, both in `KeymapChanged`), so one chord may run one command
over the panels and another in the viewer. A core command says where it counts (`CoreCommand::at`) and is known only
there: a stored change in the other context is dropped, an edit refused, the palette lists the commands of `Panels`
alone, and the key editor draws the two as groups. The presets give:

| Command (id)                        | Classic     | Mac        | Counts in |
| ----------------------------------- | ----------- | ---------- | --------- |
| View (`view`)                       | F3, ⌘Y      | ⌘Y         | Panels    |
| Close the Viewer (`viewer-close`)   | Escape, F3, ⌘Y | Escape, ⌘Y | Viewer    |
| Show Rendered (`viewer-rendered`) | 1          | 1          | Viewer    |
| Show as Text (`viewer-text`)        | 2           | 2          | Viewer    |
| Show as Hex (`viewer-hex`)          | 3           | 3          | Viewer    |
| Show the Info (`viewer-info`)           | 4           | 4          | Viewer    |
| Read Again (`viewer-reload`) | ⌘R        | ⌘R         | Viewer    |
| Zoom In (`viewer-zoom-in`)          | ⌘=, +, ⇧+   | ⌘=, +, ⇧+   | Viewer    |
| Zoom Out (`viewer-zoom-out`)        | ⌘-, -       | ⌘-, -       | Viewer    |
| Actual Size (`viewer-actual-size`)  | ⌘0          | ⌘0          | Viewer    |
| Fit to the Window (`viewer-fit`)    | ⌘9          | ⌘9          | Viewer    |
| Rotate Right (`viewer-rotate-right`) | R          | R           | Viewer    |
| Rotate Left (`viewer-rotate-left`)  | ⇧R          | ⇧R          | Viewer    |
| Next Picture (`viewer-next`)        | N           | N           | Viewer    |
| Previous Picture (`viewer-previous`) | P          | P           | Viewer    |
| Mark the Picture (`viewer-mark`)    | M, Insert   | M           | Viewer    |
| Slideshow (`viewer-slideshow`)      | S           | S           | Viewer    |
| Find in the File (`viewer-find`)    | ⌘F, F7      | ⌘F          | Viewer    |
| Find Next (`viewer-find-next`)      | ⌘G          | ⌘G          | Viewer    |
| Find Previous (`viewer-find-previous`) | ⇧⌘G      | ⇧⌘G         | Viewer    |
| Go To… (`viewer-go-to`)             | ⌘L          | ⌘L          | Viewer    |
| Select All (`viewer-select-all`)    | ⌘A          | ⌘A          | Viewer    |
| Copy (`viewer-copy`)                | ⌘C          | ⌘C          | Viewer    |
| Wrap Long Lines (`viewer-wrap`)     | W           | W           | Viewer    |
| Encoding… (`viewer-encoding`)       | E           | E           | Viewer    |
| Outline (`viewer-outline`)          | O           | O           | Viewer    |
| Back in the Viewer (`viewer-back`)  | ⌘[          | ⌘[          | Viewer    |
| Quick Look (`viewer-quick-look`)    | Space       | Space       | Viewer    |

While the viewer is open no key reaches a panel: `useKeymap` and the keys of a breakdown or a picker under it stand
aside, `useViewerKeys` takes the window's, and what had the focus loses it until the viewer closes. A chord of the
panels' keymap is always taken, bound in the viewer's or not: left alone, the native bar's key equivalent would run it
on the entries the viewer covers. In a text field the keys of text editing stay the field's, and Space that of a
button or of the words of details with the focus. Quit asks, and the bare
arrows, Page Up, Page Down, Home and End, which are none of the native bar's, scroll what is shown. A key the viewer
took stays taken until it is released, so held it does nothing on the panels once it has closed the viewer
(`useTakenKeys`: every repeat of the same physical key, whatever modifiers are held by then; a blur of the window and
a new press of that key let it go too, as WebKit sends no `keyup` for a letter let go under ⌘).

**A letter in another layout.** Every look into the viewer's keymap goes through `viewerBinding`
(`logic/viewer-binding.ts`): a key counts by what it types, and when that is bound to nothing and is one letter of a
script other than the Latin one, by the Latin letter of its place (`KeyA` to `KeyZ`). So the letters and `⌘C` work in a
Cyrillic layout, while `é` and `ı` go by themselves. A key that is no letter, `⌘[` among them, has no such second look.
The panels' keymap and the key editor have none either: a letter over a panel is typed into the quick search. In a field
over the viewer `⌘A`, `⌘C`, `⌘V`, `⌘X` and `⌘Z` are the field's in either layout.

A command chosen in the menu bar, a context menu, the palette or the button bar over the viewer closes it first and then
runs; a file command only closes it, so the user chooses again with the entries in sight. A file command starts or asks
for an operation, and the core says which (`KeyCommand::works_on_files`: actions, user commands and Save Selection), by
their kinds in `Snapshot.fileCommandKinds`; the UI keeps no list of its own. An agent's own command keeps its own rule,
the confirmations of `agent_may`: it is not the window's choice. An agent's act in the viewer is refused
`unknown-viewer` with none open, and `view` waits until the file is looked at. On a disk that does not answer it is done
too: `viewer.failed` of `read_window` says why nothing is shown.

**A picture.** `ViewerBody::Image` has
its address on the channel and its sides as it is seen (by its header and its EXIF orientation; none for an SVG),
which the info names too. The web view draws
it from `view:`: the address is new after a reload, and a body's `Debug` prints neither it nor its token. The kit's
`Picture` draws an `<img>` in its area over a chequered ground; `logic/use-picture.ts` moves it, by
`logic/picture-view.ts` (pure): fitted, at 1:1, zoomed around the pointer (the wheel with ⌘ or ⌃, WebKit's pinch, the
keys), moved (the wheel, a drag, the arrows and the page keys while it is not seen whole), turned. The place and the
scale are written on the element's `style` from script. The six commands are the window's own: the engine and an agent
have none of them, and they reach the picture by an event of the window. Another file starts fitted, or with
`core.viewer.keep-zoom` at the same scale and place, never turned. A picture that is not drawn yet is said to be read
after a moment, and the web view's own menu does not open on it.

**Through a folder's pictures** (`viewer/browse.rs`). `Browse` shows the next or the previous picture of the rows the
viewer's panel lists as it lists them now, by its order and its filters: the files and links whose name is a picture's
(`is_picture_name`), and the shown one whatever its name. The folder is not read again.

- **The place** is `ViewerView.browse` (at, of, marked), `None` for what is no picture and while the panel is in another
  folder. It follows the panel at once (`viewer::panel_changed`). A shown file that is gone from the rows keeps the
  place it had, unmarked, and the next step goes on from there.
- **A step** puts the panel's cursor on the picture and gives the viewer a new number, its name and `Opening` at once.
  At an end it does nothing, or goes around by `core.viewer.around`. `Mark` turns the selection of the shown row and
  leaves the cursor. A request with an older number is refused `unknown-viewer`.
- **A held key**: the session is kept, so a step is never refused `viewer-busy`. A newer step takes the place of the one
  that waits and stops its read after its block, so only the last picture asked for is read to its end.
- **A step waits for no read that hangs.** A thread that is at a work when the next step comes is left there, counted in
  `away`, and another one goes on, while fewer than `HUNG_VIEWERS` are away. Above that the step waits for the thread it
  has: a read cannot be told from one that hangs, and a refusal would meet a healthy disk too.
- **The one ahead**: once a picture the window draws is shown, the neighbour in the direction last gone is looked at,
  and its address goes into `ViewerBody::Image.next`: `use-next-picture.ts` loads and decodes it, one at a time and only
  once the one shown is drawn or failed, so the two do not share a slow disk. The channel then serves these two alone.
  Nothing is prepared ahead on a phone, in the cloud, of a link, or of what macOS decodes. While a link's target in
  another folder is shown they have two roots, each with one exact name. A failure ahead says nothing.
- **Decodes** (`viewer/decodes.rs`): macOS decodes at most `DECODES` (2) pictures at a time in the whole engine; the
  thumbnails have a permit of their own, and the three together are fewer than `HUNG_VIEWERS`. A
  worker reads the file whole and then takes a permit, holding no lock and no reader while it waits, so reads that hang
  on one disk stop no decode of another. Another mode, a step, a reload and the close end that wait at once, the read
  after its block, and let its bytes go; coming back to the picture reads it again. A thread in the decoder is always
  left there by a step: there are at most two.
- **In the window** a bare `←` or `→` browses while the picture is seen whole and moves it otherwise; `n` and `p` always
  browse. In the text and the info of a picture the arrows do nothing; a file with a picture's name that is none has
  no picture to go back to, and they go on from it. A held key sends one step at a time. The slideshow
  (`use-slideshow.ts`) is the window's own state: it asks for the next picture the set seconds after the last was drawn
  or failed, waits under a question, the settings and the palette and while the window is hidden, and ends at the last
  picture, at every act but the mark, and with the viewer.

**A text on screen.** The window of rows slides under the scroll of the web view, and the bar beside it is of the whole
file.

- **What decides** is `logic/sliding-text.ts`, one object a file, by the pure rules of `logic/sliding-rows.ts`;
  `useTextRows` joins it to the view. The kit's `TextRows` draws, measures and scrolls (`RowsArea`) and decides nothing.
- **The sheet** (`logic/rows-sheet.ts`): the rows lie on a sheet much higher than they are, and a row stays where it
  lies while others come above and below it. **A slide scrolls nothing.** The web view scrolls by the wheel apart from
  the script, and a `scrollTop` written meanwhile takes away the steps that came in between. So it is written only by
  a jump, by a key, and at rest (200 ms without a scroll), when the rows are brought back from the edge of the sheet
  and nothing is seen of it. One exception remains: where the sheet has no room left above, the rows and the view go
  down it together at once, by one write in the middle of a scroll. It takes a way up of 250 000 px or more without a
  rest (then once each million), or rows above that came to be higher (a narrower window, the wrap, more digits) and a
  scroll up to them before the next rest. The text does not jump; one step of the wheel may be lost. The web views' own
  scroll anchor (WebKit has one since Safari 27) is off.
- **A new layout is told, not guessed**: `onResized` tells the sheet (`layAnew`) that the size of the view, the wrap or
  the room of the numbers changed, and only then may the rows be brought back at rest for it. A change of size under a
  quarter of a pixel, counted from the last one taken, is none: WebKit makes such by itself as it draws.
- **The ends of the file** stop the scroll. The sheet ends with the last row. After a jump the first row lies somewhere
  down the sheet: the rows then stick to the top of the view (`position: sticky`), which the web view does without the
  script, and the sheet follows, so the way back down begins at once.
- **A slide** asks for the rows about the one at the top when few are left on a side and the file goes on there. The
  rows of a window that are not seen are shared by both sides, so a high view wishes for fewer rows above; a side is
  short at half of its share, so the next row does not ask again. Only a window that brings rows on the short side is
  asked for: the top row must have moved towards it from the row the window is about, or give up rows above for more
  below. So with no input the requests end, however high the view and however few rows a window holds.
- **A view that its window cannot fill** (more than 256 rows, or 128, 64 or 42 long ones cut by the bytes of a window)
  is empty where no rows are held: under them at rest, above them for a moment on the way up. The row at the top stays
  there and the text never scrolls by itself. The rows of the next window come as it is scrolled, those above half a
  window at a time, and a page key goes by the rows held less one. A scroll faster than the answers sees the empty
  sheet too, until they come.
- **One place is asked for at a time** (`sliding-text.ts`); while it is not answered only the last wish waits. It is
  answered by a body whose `answers` is not below its number, whatever rows that has, and by nothing else but a refusal.
  The text then moves only if the rows hold the place: those of a go to that took over from a jump and was left before
  they came do not, and are handled as rows that answer no jump. A place inside the rows drawn is gone to at once and
  asks nothing, and the answer to an older one does not move the text any more. A place gone to that is shown takes the
  place of a jump that still waits.
- **A new window** is drawn and laid on the sheet before the paint: the row at the top stays where it was, and a jump
  puts its own row there. Rows that answer no jump and do not hold the row at the top are not drawn: those about it are
  asked for, unless something is already. The same rows sent again draw nothing; with the numbers of their lines or with
  marks they are drawn in place.
- **A place found** (`useFind`, the kit's `FindBar`) comes a third from the top by a jump, and to the side too, but only
  when it is not seen already. Each is gone to once, when `TextBody.gone` becomes the number of its search: numbers and
  marks that come later move nothing, and a later jump of the user goes on from there. Nothing is searched for before
  Enter, `⌘G` or a button; a new query first tells the core which row is at the top. Escape closes the bar, then the
  viewer. In its field only the chords that the native menu could have are the viewer's, every other key is the text's,
  and `⌘⌫` deletes back to the start.
- **The selection** (`useSelection`, `logic/text-selection.ts`) is two places in the file kept by the logic, or all, so
  it outlives the rows that slide away; it goes with another file, mode or encoding and with a file read anew, which
  `TextBody.read` counts. It is drawn as high as the line (`selection-height.ts`). The kit tells it where the pointer is
  (`point-at.ts`, `text-drag.ts`): a drag selects, past an edge it scrolls by the frame until the button is let go, also
  outside the window; `⇧` with a click moves the end, a double click takes the word, a triple one the row. The web
  view's own selection is stopped and has no colour. `⌘C` and the Edit menu's `copy` event do the same, and an event
  that comes with the key is dropped until a key is let go. The menu's Select All reaches the page as a `selectstart` of
  the body. A press, `⌘A` and `⌘C` end the wait for a place gone to. In a field of the viewer both chords are the
  field's.
- **The numbers** stand in a column of their own, hidden from VoiceOver, with room for four digits and more once a line
  shown needs them, never less again in the same file: the text of most files does not move as they come.
- **The wrap** is the setting `core.viewer.wrap`, on, which `w` turns over. Without it a line runs to the side, the rows
  scroll there and the numbers stay at the edge. The row at the top stays when the lines break elsewhere.
- **To the side** (`side-scroll.ts` of the kit) a second `PlaceBar` lies under the rows while they are wider than the
  view. The rows end before both bars, whose room is kept while they are not there, so no bar covers a character. The
  place to the side stays while the window slides, over shorter rows too, and is the start again in another file. Every
  line begins at the same edge, a right-to-left one too. `dir="auto"` gives each line the direction of its text: WebKit
  finds a place at the edge of a line by the direction of its element alone.
- **The line under the rows** (`useTextFoot`) says the encoding, as a list of them all with "Detect" first, and how the
  lines end and, aloud too, what came of a copy. `e` puts the focus in the list; there the keys that choose are the
  list's, a chord and a function key stay the viewer's, and Escape gives the focus back to the rows.
- **The bar** (`PlaceBar`) counts in bytes, down to a part of a row, so it moves within a line of many screens too.
  While it is dragged the thumb is the pointer's, until the place it was left at is shown.
- **Bytes** slide by the same code: `hexWindow` (`logic/hex-window.ts`) gives each row its end, and the kit's `HexRows`
  is, as `TextRows`, a `RowsDocument`, not wrapped. As the mode changes the row at the top stays, or the row that holds
  its place. Rows that do not hold it are not drawn: those about it are asked for once, and a refusal draws the rows
  held. The finer place is kept for the way back, also where the other mode cannot put it at the top, near the end of
  the file (`change`, `moveFiner` and `onDrawn` in `sliding-text.ts`). The offsets have eight digits, or as many as the
  size needs.
- **A table** scrolls by the web view: its rows are all as high, so its height is known. `useTable` holds the rows about
  the view (`logic/held-table.ts`) and the cursor; `useRowsKeys` gives it and the texts their keys, wherever the focus
  is in the viewer. The kit's `Table` tells which rows are seen, draws those and the columns in view, and brings the
  cursor into sight each time it moves. The numbers of the requests are one row for all modes (`logic/ask-numbers.ts`).
- **A tree** scrolls and has its keys as a table (`useHeldRows`; the kit's `useRowsView`). `→` opens a branch, then goes
  into it, `←` folds it, then goes to the one it is in, and Enter turns it: `useViewerKeys` leaves that key to a tree,
  and to a link of a document that has the focus, and keeps it from the panels until it is released. A press on the sign
  before a row turns it too.
  A tree with more rows than a browser can draw on one sheet is scrolled by its share (`themes/modern/tall-sheet.ts`).
- **The selection of bytes** (`logic/hex-selection.ts`) is two ends between bytes and the pane it was made in, whose way
  a copy takes; the other pane shows it weaker. A double click takes the byte, a triple one its row. The place of the
  pointer is counted by the width of the panes, which every row has the same. The search offers "Bytes" in place of
  "Regular expression" and "Whole words"; what is typed and each mode's switches stay.
- **The keys** are the rows' wherever the focus is in the viewer but in the notes: the arrows a line, the page keys a
  page less a line, Home and End the ends of the file. `⌥→` and `⌥←` go to the end and the start of the widest row in
  sight; no keymap binds them.
- **What a text hides is seen** (`logic/shown-text.ts`): a control character, a separator of lines and a character that
  turns the direction of the text are drawn by a sign, one for one. The rows are text nodes, never markup.

**The viewer on screen.** `useViewer` (`logic/use-viewer.ts`) words the view, and the kit draws it with
`ThemeKit.Viewer`, the facts with `ThemeKit.ViewerInfo`, a picture with `ThemeKit.Picture`, a text with
`ThemeKit.TextRows`, bytes with `ThemeKit.HexRows`, a table with `ThemeKit.Table`, a tree with `ThemeKit.Tree`, in the
frame's slot `FrameProps.viewer`. The slot takes the panels' area as the settings' does: the panels, the button bar and
the action bar stay mounted, `inert` and hidden, so neither the mouse nor the keyboard reaches them. With the settings
open too, the settings alone are drawn. The operation's strip, the agent's mark and the question stay as they are. While
the file has two modes or more the body is a `tabpanel`, named by the tab of its mode. A closed viewer keeps nothing of
a document. The viewer's body has the focus as it is drawn, also again when the settings close; a view that changes
under it moves no focus unless its document is replaced and had it, Tab and Shift+Tab stay inside it (a dialog over it
keeps its own), and the closing viewer gives the focus back to what had it. A name in the header, a fact and a note are
drawn on one line, their breaks as spaces (`themes/modern/one-line.ts`). The notes take at most a quarter of the viewer
and scroll in their own place, a stop of Tab while they say something.

### Phones

`commander-mtp` speaks with a phone through **one `Session`** (`crates/mtp/src/session.rs`), on the caller's own worker
thread; the session has no thread. `PhoneZones` (`crates/mtp/src/zones.rs`) makes zones of the phones plugged in. The
app joins them to the disk's (`JoinedZones`, "Zones"). A storage is browsed and takes every operation of the app but a
delete to the Trash, which no phone has ("Modules and operations"). What a real phone does is known from **one phone**
so far, "the first phone" below; the second is measured by plan [023](../plans/023-android-devices/readme.md), step
05/03.

- **Turns.** Everything asked of a phone goes through `Session::turn`: one or more transactions that nobody comes
  between, first come, first served, the token looked at every 250 ms of the wait. `turn_if_free` answers at once, and
  `Notice::Idle` tells later that the turn is free. The queue's lock is held for a moment, never during a transfer; the
  link goes to whoever has the turn and comes back by a guard, so also after a panic. A turn within a turn of the same
  session is refused; one thread may hold the turns of two phones.
- **Limits.** Nobody reads a clock: a wait is cut in slices of 250 ms, a slice without a transfer counts whole. All
  waits of one question have a limit together too, which no byte sets back: its own and the time of its bytes at 128 KiB
  a second, so every question ends. 5 s for each question of an opening and for the storages, 10 s for a small question,
  15 s for a transfer of 512 KiB, 60 s for a folder's list and for the answer to an act (`session/limits.rs`). A limit
  that passed, an answer that cannot be read or a link that failed ends the session `Silent`, and nothing more is sent
  but one cancel request, 250 ms, to a phone that is in the middle of a transaction: it would not know that nobody is
  there any more (`Wire::part`). A phone that left may say `Failed` first: whoever hears `Silent` asks the bus.
- **A cancel** cuts a folder's list, a whole file read in one transaction, a block of a file once 250 ms pass without a
  transfer, and a file being sent until its last block went. Anything else is waited for: it ends soon, or it changes
  the phone.
- **Recovery** (`session/recovery.rs`): the cancel request, then the pipe read empty and the status asked until the
  phone is ready, for at most 5 s and 16 MiB. It is back and the session goes on, or the session ends `Stuck` and a new
  one may be opened. An opening whose first question gets no answer, or bytes that cannot be read, uses it once and asks
  again (`session/opening.rs`): so a phone that a program left in the middle as it died can be opened without a replug.
  By the sources of such phones, not measured. So an opening may take several of those 5 s: the first question, the
  recovery, the question again. A phone that is really silent is said to be so after up to about 20 s in all, and
  `commander-phones`, so every other phone, waits with it.
- **The end.** `Gone`, `Silent`, `Stuck` or `Closed`: told once, the link dropped, every waiting caller woken. Closing
  takes at most 3 s. A session that is over never comes back. Each session has an **epoch**, a number never used again
  in the run, by which whoever keeps a handle can tell that it is of an earlier session.
- **What an error of an act means.** An operation that changes the phone is "not done" only when the phone refused it by
  a code that says that nothing began (`session/act.rs`), or when it was cancelled before it was sent. Every other end
  is unknown, a refusal of a file whose bytes were begun too: looked up or said, never assumed, never sent again.
  `Turn::act` and `act_with` give it as `ActError::{NotDone, Unknown}`, which no `?` turns into a plain error.
- **The folders** (`folders.rs`, `tree.rs`). A phone knows handles, no paths. The tree of a storage remembers which
  handle each listed path means; it belongs to one session and goes with it. A listing asks the folder's handles anew
  each time, then the facts of those the tree does not know: one by one, or, from 200 on and not at the root, by four
  property lists. Each question has a turn of its own, so the other panel's work comes between two, and a cancel stops
  there; a listing that did not come to its end changes nothing. An event takes what it names out of the tree. A name
  listed may therefore be old until its event comes: the tree is for showing, never for an act. On a phone that nobody
  hears (its events failed, or it does not offer `0x4007`) every listing reads the facts anew.
- **Whole or an error.** A folder of which the phone named something and nothing is left to show is an error, never an
  empty folder. An object of another storage, or of another folder, is not listed.
- **A listing and its session** (`zones/hold.rs`). `commander-phones` does not close a session for its failed events
  while a listing is under way in it: no other one begins there but beside a run, they wait for the next session. After
  5 000 questions (about 8 s on the first phone) a listing may be cut all the same. One whose session ended so, or got
  stuck in the other panel's cancel, begins again once in the new session; "gone" is said only of a phone that is. One
  whose opening failed is waited for through the bus's looks, at most 5 s, before the listing says `Silent`.
- **The files of a run** (`files.rs` and `files/`): `PhoneFiles` is a storage's `ZoneFiles`. `Zones::files` makes one
  for each side of a run. An item's id is the session's epoch and the handle (the root's: the storage), so an item of an
  earlier session is `Changed` before anything is asked, also when a replug gave the same zone and the same numbers.
  Before an item is used the phone is asked for it again: the raw name, the folder, the kind and, of a file, the size
  and the date must be those looked at (`same_object`).
- **The names of a folder in a run** come from one function (`files/names.rs`): the handles are asked each time, the
  names read from the phone in this run and this session, by one property list or one info each, and read anew when the
  handles are others or an event named the folder or something in it. Nothing a panel listed counts. Of a phone that
  nobody hears the names of the folder an act lands in are read at every question. What an event names during a reading
  is asked again until none comes, else the answer is `Changed`. An item says which others of its folder are one name
  with it by the phone's rule, and which have exactly its own.
- **The three acts** (`remove`, `rename`, `move_to`) each have their checks and the request in one turn, the request
  right after the last check, sent once by `acts.rs`, which nothing else may call. Before a
  rename and a move, what an event named meanwhile is asked again, at most 8 times over; on a phone that nobody hears
  the item is asked once more after the names were read. A refusal that says that nothing
  began is an error like another; any other end is `Unconfirmed`, also of a phone that did answer. After a rename and a
  move the object is asked for again: elsewhere or under another name it is `OnlySaid`. An act marks the tree, so a
  listing that began before it does not put the old name or folder back, and the other side of the run reads the names
  again; its own names follow the act. What the run announced itself is deleted only when the names,
  read once more, hold no other of its name. In the app only the deletion point reaches them; a copy from a phone only
  reads it.
- **A new file** (`files/writing.rs`) is written in one turn: the walk to its folder, the free space, the folder itself,
  its names, the announcement, the bytes, and the object as the phone says it then. The answer to the announcement must
  name the storage and the folder that were asked for and a handle nobody had, or no byte is sent. What a stopped send
  left is looked for by its handle alone, in the same turn, whatever the user cancelled, and is handed back as an item
  only when its name, its folder, its size and its first bytes show that it is ours; else it is unknown. A folder is
  made by the announcement alone. Each date that comes back tells whether the storage keeps them, until one differs.
- **A copy within the phone** (`files/within.rs`) announces an empty file, opens it for editing and writes it block by
  block, each block of 4 MiB read and written in one turn, so the bytes go through the Mac and a cancel stops between
  two. The first phone took a write of 16 bytes so; one of 4 MiB was not tried on a real phone.
- **A run and its session.** A `PhoneFiles` holds the session from its first question until its drop, without a limit:
  a phone whose events failed is opened anew only after it. Listings go on beside a run, also those that waited already.
  A run that begins as the session is being closed waits for the next one. A `Stuck` session and a pulled cable end a
  run at once.
- **The bytes of a file** (`files/reading.rs`): 64 KiB first, then blocks of 4 MiB, each a turn of its own, the token
  and the epoch looked at before each. A block that comes in smaller parts is read on in the same turn
  (`Turn::whole_block`), a copy within the phone too; when a part has no byte before the end, it is `Changed`, so a part
  never passes for the whole. An empty file is asked for a byte. A phone without the partial read gives a file in one
  transaction: the thread `commander-phone-read` has the turn and hands the blocks on, the last ones only once the phone
  said that this was all. Dropping the reader cuts it and waits until the phone is free.
- **Two objects of one name** get two paths, the later handle numbered as Keep both numbers, and a number stays with its
  handle for the session. A name that is none (empty, `..`, with a `/`) is listed as `Object <handle>`.
- **The space** of a storage is read again after each listing of its root, stored before the listing returns.
- **Locks.** Four in the crate, taken only in this order: a session's turn, the tree, the list, the hold of the listings
  under way (a leaf: nothing is taken or asked in it). A `PhoneFiles` has three small ones of its own (its session, the
  names it read, what it announced), held for a moment, with nothing asked in them. What a session tells is told
  with neither its turn nor its queue's lock held, and the watcher of the zones is called with none.
- **The zones.** A phone that shows storages is `Ready`, a zone for each (`<phone> — <storage>`); any other is one zone
  that says why. `Locked`: it was asked and names none (the access not allowed, or another USB mode); a refusal takes no
  known storage away. `Charging`: only its debugging interface. `Busy`: another program holds it. `Silent`: it does not
  answer and is still plugged in. A locked screen is no state: a phone that answers stays `Ready`.
- **The grace.** A session just opened that shows no storage gets 500 ms, ended by the first storage event, before the
  phone is `Locked`: the first phone showed them 1 to 11 ms after its session opened. The wait is injected
  (`HostRules::wait_event`).
- **A phone that failed** may have left: it says so a moment before the bus does. The bus is asked twice, 250 ms apart,
  before a phone is `Silent`; one no longer listed is taken out without a word.
- **The looks.** After each news of the system, and when a phone said that it is gone, the bus's list is read again past
  pauses of 250 ms, 1 s and 3 s (`usb/hot_plug.rs`): what the library could not read yet is still found. Then nobody
  looks until the next news. A list that cannot be read is the last one that was.
- **What is tried again by itself:** a session that ended `Stuck` is opened once more, its zones and keys staying in the
  list. One whose events failed is opened anew too, when nobody has its turn and no listing is under way; failing again
  with no event heard since, it goes on unheard. An opening that failed at once is tried again by the looks. `Busy`
  right after our own claim of that phone is tried again for 2 s; another program's is shown at once. At one plug 16
  such things are done at most.
- **What the user tries again:** opening the zone of a phone that is not ready sends `Wake::Try` to `commander-phones`:
  `Locked` is asked for its storages in its session, `Busy` and `Silent` are opened anew, for `Charging` the bus is
  read. The caller looks at its token every 250 ms; everybody who waits for one phone shares one attempt. A phone that
  leaves while it was `Locked` is being given its access: the answer stays `Locked`, never "gone".
- **The threads.** `commander-usb` (the real bus's) sleeps until the system has news of a plug. `commander-phones` hears
  it and the sessions, and alone opens phones and changes the list; it works on a list of its own, and the one that is
  read is locked only for the swap. It never waits for a turn, so a long send keeps no plug from being heard.
  It only wakes the engine's worker of the zones ("Zones"), so a disk that does not answer keeps none from it either.
  `commander-phone-events`, one per session, waits for the phone's events, 1 s at a time, and reads every event of a
  transfer, also those that come joined or cut by its end (`EventReader`). Its half of the claim holds the interface
  too: it is joined before the phone is opened again. `PhoneZones::close` stops what is under way, closes the sessions
  with a goodbye and joins them all, 1 s with phones that answer. It waits for a phone that hangs no longer than the
  limit it is given, and lets its thread go then. A quit (`shut_down`, `app/tauri/src/compose.rs`) ends the engine
  first, as a cancelled operation may still need the phone, then the phones, then the thread of the disks
  (`MacDisks::close`), 5 s for all together. `tells_the_end`
  knows both ends the run loop tells: `ExitRequested` (F10's answer, the window's close) and `Exit`, which alone comes
  for `⌘Q`, the App menu's and the Dock's Quit.
- **The keys.** `phone:<16 digits>:<storage>`, the digits a hash of the vendor and the serial number (`zones/keys.rs`),
  so a phone has its keys again at its next plug; `#2` for a second phone of the same digits. The library gives a phone
  without a serial number or a name those of its hub: `own_texts` (`usb/finding.rs`) tells them apart. A phone without a
  serial number of its own has a key for one plug alone, so nothing kept for it opens on another phone.

### Modules and operations

A module (`Module`: a `ModuleDescriptor` and `run`) reads through the ports of its `ModuleContext` and returns
outcomes: a typed view (`ModuleView`: text, list, progress), an operation as data (`Operation`) or a
navigation. The engine checks every outcome before it reaches the UI or the operations port:

The module `file-operations` has nine actions; `move-to-new-folder` proposes the new folder's name and requests
`MoveToNewFolder`, which the executor asks for and runs.

The module `commands` owns the user commands, the trust and the buttons as the structured settings
`commands.list`, `commands.buttons` and `commands.trusted` (hidden) and the toggle `commands.button-bar`, and declares
no action; the engine edits the list through `Engine::edit_user_commands` (save, remove, move; one write at a time
through the settings, a stored list that failed its shape check is never written over) and answers its page with
`Engine::user_commands`.

Its `Target` carries the panel's folder, the other panel's folder (`other_folder`, for a copy or a move) and the
cursor and selection; its `ModuleContext` carries the user's `locale`.

- **Texts**: a module shows and fails only with keys of its own namespace (`<id>.*`), never a core key. A failing port
  is passed through as `ModuleError::Source(SourceError)`, and the engine words it with its `core.source.*` texts.
  The engine and the harness share one check, `crates/core/src/module_texts.rs` (`is_own_text`, `foreign_texts`,
  `is_inside`, and `module_may_ask` for a question).
- **Navigation** stays inside the root of the panel's zone.
- **The operation's shapes** (`crates/core/src/operation.rs`): `MakeFolder` and `MakeFile` (a parent and one plain
  name), `Copy` and `Move` (items, a `Destination` and `CopyOptions`), `Delete` (items and a mode), `WriteText` (a
  parent, one plain name and the lines of a saved list, requested by the engine itself) and `MoveToNewFolder` (items,
  their parent and the new folder's proposed name). A `Destination` is `Into` a folder (each item keeps its name) or
  `As` (one item under a new name, which makes a rename and a copy under a new name). `CopyOptions` holds the verify
  flag only (the mask of names is `NamePattern`, `crates/core/src/name_pattern.rs`, no IO; the selection by mask below
  uses it). `Operation::kind()` names what it is (`OperationKind`: make-folder, make-file, copy, move, rename, copy-as,
  trash, delete-permanently, write-text, move-to-new-folder), for the dry run's log and the report. The executor writes
  a `WriteText` (`crates/operations/src/executor/write.rs`) under a temporary name, then gives it its name by the
  exclusive rename or, after the conflict question answered Replace (the protected question first), by the swap, the old
  file put away through the deletion point; a folder or a link at the name refuses the run, never followed. The engine
  lists its folder again with the cursor on the written file and keeps the selection, whatever the outcome; it keeps no
  names for Restore. Besides an action, the engine requests one operation itself: this `WriteText` of a saved list
  (`Requester::Engine`, `operations::request`). A `MoveToNewFolder` (`run_into_new_folder`,
  `crates/operations/src/executor/make.rs`) asks the folder's name in a question that names the items
  (`into_new_folder_question`) and is its confirmation: no transfer question follows. It makes the folder in the items'
  own folder exclusively, as a new folder is made, then plans the items into it and moves them as a move does
  (`move_planned`); a failure after the folder was made leaves it, with what was moved. The engine lists the parent
  again with the cursor on the new folder and keeps the selected names for Restore.
- **Operations**: one at a time, cancellable, each ending in a defined state (`OperationFinished`). An operation acts
  on the panel's selection when it is not empty, otherwise exactly on the cursor's entry; a rename and a copy under a
  new name (`Destination::As`) act on the cursor's entry whatever is selected; it is checked again against
  the panel's current listing when it starts (`check_listed`, `crates/core/src/listed.rs`, which the module harness
  applies too), and anything the panel does not list now is refused `not-listed`. Its port is chosen by its zones
  ("Zones"). The harness also refuses to run an
  action whose `Applies` the cursor and selection given do not meet, as the engine does. A run refused by the guard
  (`GuardedOperations`) ends `Refused` with the reach's reason, and a dry run's report carries `dryRun`. A run gets
  the port `questions`: `GuardedOperations` passes it to the executor and its dry run never asks. A Cancel answer to
  its question cancels the run (its token cancelled before the run wakes); cancelling the run (`cancel_operation`, its
  zone gone, shutdown) closes its question and wakes it. At the end the panels showing a folder the run touched are
  listed again (`Arrival::Refreshed`): each cursor stays on its entry's name (unless the run names one to land on),
  a run that completed with no skipped, failed or refused line clears the selection of the panel that asked for it;
  the other panel, and any panel after any other run that changed something, keeps the selected names still listed
  but the items it finished (the report's `done`: the operation's own items finished whole, never sent), so a skipped
  or failed item stays selected and Restore brings back the rest; a refused run, or one cancelled before its acting
  phase, changed nothing and lists nothing again. A panel in which the user is opening another folder goes on opening it
  (`prepare_refresh`, `crates/engine/src/listing.rs`): the folder it shows is listed again only if that open fails, and
  the open begins again when the run changed the very folder that is opened. An open that comes while the folder shown
  is being listed again puts that off in the same way (`Panel::begin`).
- **The debug journal's port**: `DiskPorts.trace` is the core's `Trace` (`crates/core/src/trace.rs`), the writer of
  the debug journal, as the Trash is a port: a run's `RunTrace` begins from it and builds no step while it is off
  (`NullTrace` in the tests, `RecordingTrace` to see the steps). The app gives both executors and the engine's
  `journal` one `FileJournal` (`commander-store`), off at every start.

The executor (`crates/operations/src/executor/`) runs an operation in four phases, each told in the progress: plan,
confirm, act and report. The plan writes nothing. For a copy or a move (`plan.rs`) it admits the destination and every
source, refuses a read-only volume, a destination inside a source and a copy into its own folder, walks the sources
without following a link (a move within one volume does not walk), and checks each target against the destination's
limits (characters, length, case clashes among the incoming names, file size): an item the destination refuses is listed
in the question and in the report, never attempted. It also counts the targets already there (on a case-insensitive
volume a name in another case is the same item: a conflict, or a merge of two folders) and compares the space needed
with the space free; both are notes in the question, never refusals. A plan that keeps nothing asks nothing. A
destination the user edits in the question is planned again against the new values and the question asked again with the
values kept; a typed destination that is missing or refused by the reach is asked again under its field, and one
confirmed becomes the report's `written_to`. Each progress from then on tells it (`OperationProgress.written_to`, never
sent to the UI), the acting phase before the first act, so the engine learns it before anything is written there:
under its lock, once a run, the mounted zone of the disk whose root is the longest above it (`ZoneTable::zone_at`) joins
the run's zones, and from then an eject of that volume is refused and its going ends the run; its space is asked as the
run acts and at its end, as the destination's is. A folder typed for a phone is the phone's path and joins nothing; one
on a volume that is leaving ends the run as for a zone that is gone, before it writes there.

A copy then acts item by item in the plan's order (`copy.rs`, `copy/file.rs`, `conflict.rs`), each source read again and
compared with the plan (a change skips it) and each path admitted again right before its act. A file is cloned within
one APFS volume, else its data copied in blocks of 1 MiB (the bytes told as they go, the token checked between blocks)
and its metadata copied (dates, permissions, owner, ACL, extended attributes, tags, the quarantine mark), all under a
hidden temporary name (`temp_name.rs`); then its size, or with the verify its BLAKE3 hash read back past the system's
cache (`verify.rs`), is compared; then the exclusive rename gives it its name, its flags are set after it and its
metadata read back: what it could not keep is a `KeptPartly` line (a foreign owner, which the app never may set, is not
a loss). A link is copied as a link, its target never read. A folder is made `0700` while it is filled and gets its own
metadata after its content; an existing folder is merged. An existing target is a conflict: another user's item is
skipped, a locked or read-only one asks the protected question first (owner, flags and mode read with
`symlink_metadata`; an item whose metadata cannot be read is asked as read-only), then the conflict's question; Replace
writes the new file in full and swaps it with the old one (on a disk without a swap by three renames), only if the item
at the name is still the one answered about (else it is asked about again), and the old one is then removed through the
deletion point; Keep both and Rename the existing take a free name; Resume checks the existing file's start again and
appends. A cancel or a failure removes the temporary file this attempt made (a name already taken is never written to
nor removed; one that cannot be removed is a report line naming it), so no half file ever has a real name; a full disk
fails the item and the copy goes on; other errors ask the error question. A top item counts as done when all its content
was copied.

A move (`transfer.rs`) is planned and asked as a copy. Within one volume each top item takes its new name by the
exclusive rename, so it keeps its inode; a taken name is asked as for a copy (Resume is never offered), and two folders
are merged by moving each item inside the same way, the emptied source folder then removed. Across volumes it is the
copy's acts (Resume never offered, so each copy is written whole), and each file's or link's source is removed through
the deletion point right after its copy is checked, only if it did not change since its copy began (permanently: the
item exists at the destination); a folder's source is removed post-order only when everything inside was moved, so a
skipped, failed or cancelled item keeps its source. A rename and a copy under a new name are `Move` and `Copy` with
`Destination::As` in the item's own folder: the executor asks `name_question` (never the transfer question) with the
item's own name left out of the taken names, so a change of case passes; an unchanged name does nothing. A rename is the
exclusive rename, a change of case on a case-insensitive volume `rename_case` onto the same inode; a copy under a new
name is planned into its own folder under the new name and acted as a copy. A name taken meanwhile is asked again under
the field, and the cursor lands on the new name.

**Files on other disks** (plan 022; the rules and their tests: [deletion safety](../restrictions/deletion-safety.md)).
The executors are the same on every volume; what differs is asked of the volume by `fstatfs` of the opened folder and
by its capabilities (`VolumeFacts`, `LocalVolumes`), once per device in a run:

- **The ways round** (`crates/operations/src/deletion/`), chosen by the disk's answer on any file system: where the
  exclusive rename answers `ENOTSUP`, a file takes its name by an empty file of ours and a plain rename onto it
  (`by_name.rs`), a folder by a plain rename onto a free name; where the swap answers `ENOTSUP` a Replace is three
  renames (`by_renames.rs`). On `msdos`, `exfat` and `hfs` the swap is never asked, as a refused one hangs the next on
  FAT: the three renames come at once. Any other error stays the error. A change of case is read back from the folder's
  list, and one the disk did not take goes by a hidden name of ours (`by_case.rs`). Both executors and `DiskFiles`
  reach them through `rename_new`, `swap` and `rename_case`, held by a `Renames` value that the tests replace
  (`Plain`).
- **What a disk keeps** (`VolumeKeeps`: permissions, owner, ACL and flags, and the step of its dates, 2 s on `msdos`):
  a date within the step is kept, and what a disk without permissions does not keep is a line of the run
  (`core.report.kept-partly-disk`) instead of one a file, naming only what a copy lost, each kind once. On a volume with
  `._` files (`sidecars`) the walk leaves out the marks of `x` beside `x`, and a name `._x` is not made while `x` is
  there (`sidecar.rs`); a `._x` that lies alone
  stops nothing, as in Finder.
- **The room**: a copy or a move that cannot fit in its volume's available space even with every conflict skipped is
  refused before its question and before anything is written (`core.operation.refused.no-room`, the core's `no_room`,
  one rule for both executors): a copy to another disk, and one within a volume that does not clone (FAT, exFAT,
  HFS+). What fits only once some conflicts are skipped is asked with the space note; a Replace counts the new item
  whole, a move within one volume nothing, a space unknown nothing. A phone keeps the note.
- **Itself after a rename**: what the run renamed is looked at right after it and kept by that look (`is_renamed`,
  `executor/walk.rs`), as FAT gives an empty file another inode at each rename.
- **The disk written to** is the plan's: before each new name the folder's device and the disks' epoch of it are those
  the run took (`SameDisk`, `Run::still_on_the_disk`), else the run ends `core.operation.zone-gone`. A walk never enters
  another volume mounted inside a folder (`FoundKind::Mounted`, `core.report.refused.mount-point`), and a removal never
  crosses a device (`crosses`).
- **Read only**: beside the engine's refusal of a read-only zone, the disk's executor refuses before its question a
  delete and a move whose items lie on a read-only volume, by that volume's flag alone, asked once per device.

What it costs on the Mac's own disk, measured on 2026-12-15 in a release build, a copy of 10 000 files of 4 KiB within
one APFS volume, three rounds: 4.21 to 4.46 s before the look at the device before each make, 4.25 to 4.29 s after it.

A copy from a phone (`ZoneExecutor`, `crates/operations/src/zones/`) has the phases, the questions and the lines of the
disk's. Each side is asked for its files once and keeps them to the run's end: they hold the phone's session, and an
item is known by its id only within one. The plan (`plan.rs`) looks at every item and judges it before it walks the
first; one place is told by `ZoneFiles::same_place` alone. Then each file goes act by act (`copy.rs`, `place.rs`):

1. the source is looked at: another id, size or date skips it;
2. what has the name is asked about, which changes nothing yet;
3. the source is opened, its bytes written on the Mac under a hidden name created exclusively, and synced;
4. the size, with the verify the hash of a second reading, and the source once more: whole, and still itself;
5. the exclusive rename gives it its name, or for a Replace the swap, if the item there is still the one answered about.
   The existing one of "Rename the existing" is renamed only right before it;
6. the old file of a Replace is removed last, or gets a visible name and a line.

Until 5 nothing of the user's is changed, and whatever stops the item removes the hidden file or names it in a line.

A copy to a phone, from the Mac or from another phone, is the same run with another 5 and 6, as the zone's `Placing`
says. On the Mac it is the third, `Swap`: the atomic swap of act 5 above.

- `Rename` (`replace.rs`, `proof.rs`): the file takes a free name by a rename and is read there before it counts; a
  Replace is two renames, the old file to a hidden name and the new one to the real one, each read under its new name,
  and the old one goes last;
- `Direct` (`direct.rs`), a phone that cannot rename: the file is sent under its real name, and a Replace asks a
  question of its own before the old file is deleted for it.

Its question says the zone's name and what the zone keeps of an item; of the dates only once a write of this session
showed it, or when the device copies within itself, as such a copy has none. A phone that is gone or
silent ends the run, which keeps what it has copied. What a typed destination's `..` means is said by the words of the
path on a phone, and by the disk's own rule on the Mac. What differs from the disk's executor, by design, is the list at
the head of `crates/operations/tests/it/zones/parity.rs`.

A move between the Mac and a phone, or between two phones, is that copy and then, file by file, the removal of its
source (`transfer.rs`): the copy's folder settled on the Mac, the copy read in its place, the source looked at, then
removed. A folder goes after what was in it (`remove_emptied`, for every route), unless another entry of its folder may
be the same folder: then it is kept, with a line.

How the items get from one side to the other is chosen once, before the question (`route.rs`):

| The two sides                              | A copy                            | A move                                                        |
| ------------------------------------------ | --------------------------------- | ------------------------------------------------------------- |
| two devices; the Mac is one of its own     | the bytes pass through the app    | the same, then the source removed                             |
| one zone                                   | the device copies within itself   | the zone moves the item, else the device copies it            |
| two storages of one phone                  | the device copies within itself   | the same, then the source removed                             |

The bytes never pass through the app between two storages of one phone: the reader would wait for the turn that the
writer holds. A device that can do neither is refused before the question (`core.operation.refused.no-copy-within`).

A copy within the device is the copy to a phone with one act changed (`bytes.rs`, `Bytes::Within`): no reader is opened;
the source gives its first bytes, then the zone that gets the file is told `ZoneFiles::copy_within`. The checks, the
conflicts, the replacement and what a stop leaves are those of every copy, and so is the removal of a move's source.

A move within one zone (`within.rs`, the source and its names in `within/own.rs`) has the plan and the question of every
move, but a folder is one item, not walked, so the question says no size, no date is lost and no room is needed. Items
that are in the folder already are passed over, as on the disk. Then each item by one request, `ZoneFiles::move_to`, and
read in its new place. The answers to a conflict are those of a copy, with the move in the place of the new file's
rename: a Replace moves between the two renames of the old file (`hide_the_old`, then `remove_old` or `give_back`), Keep
both numbers the source in its own folder first, Rename the existing makes room, and two folders are merged item by
item. A zone that cannot rename copies the source within itself under the number, then removes it.

In place a phone has seven operations, each refused before any question on a zone that is read only or that the
build does not change. Whatever writes a name into a folder is refused there too when the folder, or one above it, has a
double, another entry that may be the same folder (`stands_apart`, `plan.rs`): a copy and a move into it as well. A
permanent delete (`delete.rs`) walks its items, asks, then removes the walked entries one by one, children first; one to
the Trash is refused, as no zone off the disk has one. A new folder and a new file (`make.rs`) ask the name beside the
names the zone gives then and are made under it at once; the zone says by its own rule whether it is free, and a taken
one is asked again under its field. A rename (`rename.rs`) asks in the same way, the item's own name left out, and is
done only once the item was read under its new name (`rename_proved`); a zone that cannot rename is refused before the
question. A saved list (`write.rs`) is one file of the copy whose source is a text, read back whole before it takes its
name; where nothing is renamed it is written only to a free name. What an answer to an act means is told by one
function, `acted` (`replace.rs`): no answer is unknown, said so, never repeated, and ends the run. A copy under a new
name (`copy_as.rs`) asks as a rename does, then copies the item by its route; a name that is taken by the time the copy
gets it is asked again, never as a conflict (`Acting::typed`). A move into a new folder (`make.rs`) plans its items
before it asks the folder's name (`plan/elsewhere.rs`), so that no folder is made for a move that cannot be; then it
makes the folder and moves the items into it by their route.

In the disk's executor a copy that replaces a file, and a move to another volume, remove nothing themselves: the old
file and the source wait in `Dues` (`executor/copy/settle.rs`) until `settle` has put the copies on the disk for good, a
group at a time, and found each in its place still; a top item counts as done only then, so `items_done` grows by groups
and `bytes_done` by blocks. The syncs are behind `System` (`system.rs`), which both executors share and the tests
replace. Measured on 2026-12-13 on an internal SSD, 1 000 files of 4 KiB in one folder, release build, before and after:
a Replace 531 and 569 ms, a move 478 and 474 ms; with a full sync for each file 6.3 and 5.8 s. In 1 000 folders of one
file: 562 and 668 ms, 791 and 904 ms.

An operation or a module asks the user through the port `Questions` (`crates/core/src/questions.rs`) and waits for a
`Reply` or an `Unanswered`. Every question is built by the core (`delete_question`, `transfer_question` with
`transfer_fields` and the `TransferFacts` it found, `no_trash_question`, `name_question`, `conflict_question`,
`delete_first_question`, `error_question`, `protected_question`, `form_question`, `mask_question`), checked by
`Question::new`, and its answer checked by `Question::check`; a text field may carry `suggestions`, texts drawn as a
list the user may pick from (the answer is still the typed text; only the mask field has any); every question offers
Cancel, and its `cancel` (`CancelShown`) says whether the UI draws
it as a button or leaves it to Escape and the dialog's close button (a locked or read-only item's "Replace it anyway?",
answered "Yes, replace" or "No"); the answers given "for all" in a run live in `RunPolicies`, a protected item's per
`Why`. The executor asks every question of an operation, the name of a new folder, a new file, a rename and a copy under
a new name included (`name_question`, never skipped by a setting): the module only proposes the start name and the
destination. The answered destination is parsed without IO by `destination_answer`; whether it is a folder and is there
is found on disk by the executor.

A user command asks two more questions of its own, built by the core: the program question (`program_question`: the
program, each argument as one line of text, the folder and a note that the app cannot see what the program changes;
Run is the dangerous answer, the default is Cancel, and no setting skips it, so it is always asked before a command's
first run and its first after a change) and the asked question (`asked_question`: one text field `asked-<n>` per
`Asked` placeholder, the default Run). A user command is resolved into an `Invocation` by the pure `invocation_of`: a
program, an argument vector and a folder, never a shell line; each placeholder becomes one or more whole arguments, so a
name with spaces, quotes or a line break stays one argument. The core declares two ports for running it, `Programs`
(runs an absolute program with its argument vector and waits; no shell) and `SelectionList` (the file that lists the
selected paths for `SelectedListFile`).

A user command's run is not an operation: the program is the user's own, and the app cannot see what it changes.
`Engine::run_user_command` (`crates/engine/src/programs.rs`) reads the command from the `list` setting of the module
that owns the user commands (`UserCommands`, one owner, as for the keymap), checks it under the lock (known, its
`applies` met by the panel, the one action slot free: an action and a program never run at once) and returns once its
thread has started. That thread, never the UI's and never under the lock, refuses a list file whose paths would not be
one per line (a listed name with a line break: `core.program.failed.line-break`, nothing run), asks the asked texts,
writes the list file, builds the invocation and, unless the stored `trusted` definitions hold the command's whole
definition (program, arguments, folder: any change asks again), asks the program question; Run stores the definition as
trusted (a refused save is ignored: it asks again next time; a stored list that failed its check is never written over).
It then runs the program through `Programs` and empties the list file whatever the end. A Cancel or a shutdown at a
question ends the run quietly; any other end reports itself, `ProgramFailed` for a failure, a view of the owner module
for a shown output, a non-zero exit, a signal (`core.program.stopped.title`) or a dry run (`core.program.dry-run`, the
program and its arguments one per line), and then lists the panels on the disk again, as after an operation, keeping
their selection: a program may change anything there, and nothing on a phone, whose paths it never gets.
`State.recent` keeps the last twenty commands run through `run_action` and `run_user_command`, newest first, in memory.

A module asks with `cx.ask(question)` and its action's thread waits for the answer; the UI's thread and the engine's
lock never wait. The engine accepts from a module only a form whose texts are the module's own (the core's Cancel
aside), as it checks the module's outcomes (`module_may_ask`); any other question is refused and the action fails
with `core.module.failed`, and the module harness reports it as a contract problem (`AsksForbidden`). A question
cancelled or ended by shutdown cancels the action.

### Texts

The core never produces prose: it emits `Text { key, args }` with typed args (count, size, date, path, text). The
core's own keys are a typed catalog (`CoreKey`, declared once by the `catalog!` macro in `crates/core/src/texts.rs`):
only a catalog key can be emitted, and the catalog and `crates/core/locales/en.json` are checked against each other.

## Events and commands

- **Commands**: sixty-three, each a `#[tauri::command]` in `app/tauri/src/commands.rs` that is one line into the engine
  (but `set_menu` and `popup_menu`, into the shell's own menu in `app/tauri/src/menu.rs`): `app_info`, `subscribe`,
  `hello`, `get_dictionary`, `get_settings`, `update_setting`, `open_zone`, `act_on_zone`, `open_entry`, `open_parent`,
  `open_ancestor`, `go_back` and `go_forward` (`panel`: along the panel's history), `open_place` (`panel`, `place`),
  `clear_history`, `open_in_other` (`panel`), `swap_panels`, `mirror_panel` (`panel`), `toggle_linked` (the panels
  linked or unlinked), `go_to_folder` (`panel`; the dialog is a question of the engine's own, answered through
  `answer_question`; its answer lists the path as the arrival `GoneTo`), `complete_folder` (`question`, `text`: lists,
  on a worker, the folder of the typed path and answers `FolderCompletions`; `unknown-question` unless the question is a
  shown Go to folder), `picker` (`request`: `open` with `panel` and `list`, `typed`, `enter`, `pick` with `item` and
  `target`, `close`; the view comes by `PickerChanged`; `no-picker`, `unknown-picker-item`, `place-missing`),
  `open_favourite` (`panel`, `favourite`, `target`: a favourite's tab or its menu's Open; `unknown-favourite`; a folder
  that is not available is refused `source`), `edit_favourites` (`edit`: `add` with `panel` and `both`, `rename`,
  `set-letter`, `move` with `group` and `index`, `new-group`, `remove`; an add, a rename and a new group ask the name;
  the tabs come by `FavouritesChanged`; `favourites-read-only`, `favourites-unwritable`, `unknown-favourite`,
  `favourite-letter-taken`, `favourite-letter-invalid`, `group-in-group`), `favourite_menu` (`panel`, `favourite`: the
  menu of a favourite's tab in that panel's row; `unknown-favourite`), `move_cursor`, `show_rows`, `select` (`panel`,
  `request`: `toggle`, `toggle-by-key`, `sweep`, `all`, `none`, `invert`, `same-extension`, `restore`), `select_by_mask`
  (`panel`, `mode`: it asks for the mask; the mask comes back through `answer_question`), `size_folders` (`panel`,
  `which`: the selected folders' sizes, the cursor's when none is selected, or every folder's), `cancel_sizing`
  (`panel`: stops every sizing and counting of the panel), `sort_by` (`panel`, `key`: sorts the panel by a column, or
  reverses it when it is sorted by that column), `toggle_folders_first` (no argument: turns "Folders before files" over
  for both panels) and `toggle_hidden` (no argument: turns "Show hidden files" over for both panels), each off the main
  thread, as each press saves the settings file, `filter` (`panel`, `request`: `quick` with its `text`, an empty one
  clearing it, `clear-quick`, `clear-mask` or `clear-all`; the panel is published with its rows shown again under the
  lock), `filter_by_mask` (`panel`: it asks the mask filter's dialog; the mask comes back through `answer_question`),
  `quick_search` (`panel`, `text`: moves the cursor to the first shown name that starts with the text, else holds it,
  and answers whether one did; the panel is published only when the cursor moved to another entry; the answer is still
  `true` for a name already under it), `count_entries` (`panel`: counts what the selection or the cursor's entry holds),
  `compare_panels` (no argument: it asks the compare form; the answer comes back through `answer_question`),
  `load_selection` (`panel`, `entry`: selects the entries the list file `entry` names), `save_selection` (`panel`: asks
  the save form; the answer comes back through `answer_question`), `ask_quit` (F10: it asks whether to quit; Quit comes
  back through `answer_question`), `activate_panel`, `run_action`, `close_view`, `cancel_operation`, `answer_question`
  (`id`, `answer`, `forAll`, `values`), `get_key_editor` (the key editor's page: a row per command with its chords, a
  warning on a reserved one, whether the user changed it, the dropped bindings and the function-key notice) and
  `edit_keymap` (`edit`: bind, unbind or reset; the changes are written to the module's hidden `changes` setting through
  the engine's own settings write, which sends `SettingChanged` and `KeymapChanged`) and `set_menu` (`menu`: the bar the
  UI worded, built natively by the shell; a failure is `internal`) and `popup_menu` (`menu`, `x`, `y`: the menu's items
  built as the bar's and shown at a point of the window in logical pixels; a failure is `internal`) and `context_menu`
  (`panel`, `entry` or `null`: it moves the cursor to the entry, makes the panel the active one and answers the items of
  the right-click menu; `unknown-entry` for a stale entry) and `zone_menu` (`zone`: the menu of a zone's tab, an item
  `zone-act` for each act the place offers, in its order, `enabled` false only while something is being done to the
  zone; nothing for a zone that offers none, and no cursor or panel moves; `unknown-zone` for a zone that is gone) and
  `get_user_commands` (the commands' page: the user
  commands and every placeholder with its label) and `edit_user_commands` (`edit`: save, remove or move a command, or
  save, remove or move a button of the button bar; a refused save is `invalid-fields` with the problem under each field:
  `name`, `program`, `args`, `folder`, and for a button `runs`; removing a command drops its buttons in the same save)
  and `run_user_command` (`command`, `panel`: it returns once the run has started; `unknown-command`,
  `command-not-applicable`, `not-on-disk`) and `find_commands` (`query`: the palette's lines, best first, each with its
  title, first chord, menu place, whether it can run now and the marked runs of its title; the recent list that breaks
  ties is in memory only) and `breakdown` (`request`: show, into, back or close; the view comes by `BreakdownChanged`)
  and `viewer` (`request`: `open` with `panel`, `set-mode` with `viewer` and `mode`, `show` with `viewer`,
  `at` and `before`, `sort-table` with `viewer` and `column`, `fold` with `viewer`, `node` and `open`,
  `reload` with `viewer`, `follow` with `viewer` and `link`, `back` with `viewer`, `close`,
  `browse` with `viewer` and `step`, `mark` with `viewer`, `set-encoding` with `viewer` and `encoding`, `find` with
  `viewer`, `query` and `back`, `end-find` with `viewer`, `go-to` with `viewer` and `text`, `copy` with `viewer`, `what`
  and `read`, `quick-look` with `viewer`, or `toggle-quick-view`; the view comes by `ViewerChanged`, the quick view's by
  `QuickViewChanged`; `nothing-to-view`, `unknown-viewer`, `go-to-refused`; a disk that does not answer refuses no
  request, its `viewer-busy` is the reason of a `Failed` body),
  `read_viewer_text` (`viewer`: the whole text of the file shown, for the colours of its language, from memory;
  `unknown-viewer`)
  and `set_agent_control` (`on`: turns "Let an agent control this window" on or off for this launch through the
  shell's `AgentSwitch` in `app/tauri/src/control.rs`; on: the socket listens, then the engine's
  `set_agent_listening(true)` checks the Help menu's item; off: the socket is removed, then `set_agent_listening(false)`
  ends the session; a place that cannot be used is refused `control-unavailable` and the check stays off) and
  `disconnect_agent` (ends the agent's session at once, the stream shut and the engine told; the switch stays on;
  `no-agent` when no session is open). Each connection is served by a session of `commander-control` in
  `Composition.agent_place` (`sandbox` in a sandbox build, `real-disk` in any other); the quit turns the switch off
  before the engine's shutdown. The UI's `toggle-agent-control` (Help menu, palette, no key) sends `set_agent_control`
  with the opposite of the item's check; an agent never runs it (`not-exposed`). And `set_debug_journal` (`on`: turns
  the debug journal on or off for this launch through `Engine::set_debug_journal`, which sets `Ports.journal` and
  checks the Help menu's "Write a debug journal of operations" from the journal's own answer, `MenuChanged` when the
  check changes; a folder that cannot be made is refused `journal-unreadable` and the check stays off). The UI's
  `KeyCommand::ToggleDebugJournal` (`toggle-debug-journal`: the Help menu, right after `toggle-agent-control`, the
  palette, no key) sends `set_debug_journal` with the opposite of the item's check; an agent never runs it
  (`not-exposed`) and reads the journal by `read_trace` (`Engine::journal`; a run not kept is `journal-unreadable`).
  Their refusals: `no-provider` (no module keeps the keys), `key-taken` (the chord runs another command, named by its
  title), `unknown-command` (a user command that is gone) and `unknown-action`; of the disks (plan 022): `act_on_zone`
  is refused `unknown-zone`, `zone-act-not-offered`, `zone-in-use` (with the running operation's title) and
  `disk-busy` (the zone something is being done to already), and an open of a zone that is not mounted or leaving is
  refused `source`, in the words of its notice (`core.source.not-mounted`, `core.source.leaving`). `ZoneView.volume` and
  `PanelView.stale` are in "Zones". Each returns `Result<_, Refusal>` (`app_info` and `subscribe` cannot be refused).
  `app_info` answers `AppInfo { name, version, build }`, the build being Tauri state the setup manages.
- **The selection by mask**: the mask dialog (`mask_question`) proposes `*.<ext>` of the file under the cursor, else
  `*.txt` (`mask_proposal`; an extension holding `*`, `?`, `;`, `|` or surrounding whitespace falls back to `*.txt`).
  Its answer adds or removes every entry `NamePattern::selects` takes (`NamePattern`,
  `crates/core/src/name_pattern.rs`, no IO: a file or a link by its name, a folder only by a folders-only mask ending in
  `/`, the parent row never) and publishes the panel with the status line `core.panel.mask.matched` (how many entries
  the mask matched and how many are selected now) or `core.panel.mask.none`; the next command that refreshes the status
  (a cursor move, a toggle, a listing) brings the summary back. The dialog's "Folders too" box (off) makes a file mask
  take folders as well (`NamePattern::selects_with`). The last ten masks applied (`RecentLists::remember_mask`, newest
  first) are the mask field's suggestions; they are saved after each applied mask, and a failed save keeps them in
  memory, silently.
- **Compare the panels**: the compare form (`compare_question`: what else to select among the files both panels have
  (nothing, another size, another date, the newer one), "Folders too", "Ignore case") is the engine's own question
  (`Engine::compare_panels`). Every row of both listings is compared, those a filter hides too, so a hidden file is not
  taken for a missing one; only shown rows are selected and counted. Its answer replaces both selections with what
  `compare_listings` returns (the core, no IO: an entry the other panel lacks by name, a file and a folder of one name
  never a pair, a paired folder never taken) and publishes both panels with the status line `core.panel.compared` or
  `core.panel.compared.none`. The options (`CompareOptions`) are kept for the session, in memory, and start the next
  form.
- **Load a selection**: `Engine::load_selection(panel, entry)` reads the file under the cursor on a worker
  (`commander-list`, `crates/engine/src/lists.rs`; at most 1 MiB of UTF-8, read through `ContentSource`, never following
  a link, or on a zone off the disk through its own `ZoneFiles`; a newer load of the same panel and the shutdown cancel
  a running one, which then says nothing) and replaces the panel's selection with the entries its lines name: a bare
  name, or a full path in the panel's folder, per line (`match_list`, the core, no IO; names matched exactly, blank
  lines skipped, a name listed twice taken once). Off the disk the panel's status says meanwhile that the list is read
  (`core.panel.list.reading`). A result that comes while the panel is listed anew waits for the end of that: it is
  applied when the folder is the same, else the notice line says that it was not used (`OpenFailed` with
  `core.panel.list.not-applied`). Every problem (not a file, over 1 MiB, not UTF-8, unreadable, lines
  that matched nothing) is said in the status line, never refused; a read that ends after the panel left the folder
  changes nothing.
- **Save a selection**: `Engine::save_selection(panel)` asks the save form (`save_question`: the file name, with
  `selection.txt` proposed and its stem selected, and names or full paths) as a question of the engine's own, for the
  selected entries or, with none selected, the cursor's entry. Its answer requests a `WriteText` itself
  (`Requester::Engine`), one name or full path per line in the listing's order, started once the lock is released; an
  existing file is asked about by the executor, never overwritten here. A name that cannot be one line of UTF-8 (a line
  break in it, or not plain text) refuses the save in the status line (`core.panel.save.unlistable`) and writes
  nothing. A list saved as names or as paths loads back to the same entries.
- **`Refusal { code, text, fields }`**: every `CommandError` becomes one shape at the edge, a kebab-case code for
  tests and logic (`CommandError::CODES`) and the core's text to show; the UI shows the text, never an error's
  message. `fields` holds the problem under each refused field of a question, empty but for `invalid-fields`.
- **Events**: one `Event` enum (`#[serde(tag = "type")]`, a discriminated union in TypeScript) through the one channel
  `subscribe` opens: `PanelChanged`, `ActivePanelChanged`, `ZonesChanged`, `ModuleShows`, `ViewClosed`,
  `ActionFailed`, `ProgramFailed` (a user command could not run or failed, its reason in the core's words),
  `OperationStarted`, `OperationProgress`, `OperationFinished`, `SettingChanged`, `LocaleChanged`,
  `ThemeChanged`, `KeymapChanged` (the keymap, the actions with their keys and the menu bar with those keys),
  `MenuChanged` (the menu bar with its items enabled anew), `ButtonsChanged` (the button bar: shown, its buttons and
  what they can run), `OpenFailed` (an open that failed: the panel kept its folder or shows a volume's last listing; or
  a list that was not used),
  `QuestionAsked`, `QuestionClosed`, `FolderCompletions` (the answer to `complete_folder`, with the text it answers),
  `BreakdownChanged` (the breakdown opened, changed or closed; the snapshot carries it as `breakdown`; a line not shown
  is refused `unknown-line`), `LinkedChanged` (`linked`, and `reason` `core.linked.off` when the link turned itself off;
  the snapshot carries it as `linked`), `PickerChanged` (the picker opened, changed or closed, `null` closed; the
  snapshot carries it as `picker`), `ViewerChanged` (the viewer opened, changed or closed, `null` closed; the snapshot
  carries it as `viewer`), `QuickViewChanged` (the quick view was turned on, changed or was turned off, `null` off; the
  snapshot carries it as `quickView`), `FavouritesChanged` (`favourites`, the tabs and `readOnly`, and `removed`, a
  notice the UI shows, `core.favourites.broken` at the start; the snapshot carries it as `favourites`; an item of a
  tab's menu is `MenuItem::Favourite { act, panel, favourite, title, enabled }`
  (`"kind": "favourite"`, `act` one of `open`, `open-in-other`, `rename`, `remove`), which the UI names `f:` and
  `{"act":"open","favourite":2,"panel":"left"}` and
  `favouriteActOf` takes back only for the four acts, a panel and a whole number), `FunctionKeysChanged`,
  `ZoneActFailed` (an eject, an unmount or a mount the system refused, did not answer or that panicked, with the zone
  and the reason in the core's words; the UI puts it in the notice line; the command is `act_on_zone { zone, act }`,
  `ZoneAct` being `"eject" | "unmount" | "mount"`, accepted or refused at once; the key command `eject-zone` (`⌘E`, the
  File menu's last group, the palette) never reaches the engine: the UI turns it into `act_on_zone` with the active
  panel's zone; an item of a zone's menu is `MenuItem::ZoneAct { act, zone, title, enabled }` (`"kind": "zone-act"`), a
  command of the keymap cannot name a zone of this session, and the UI names it `z:` and `{"act":"eject","zone":4}`,
  which `zoneActOf` takes back only for the three acts and a whole number), `QuitConfirmed` (Quit was answered: the
  event forwarder passes it on, then ends the app with `AppHandle::exit(0)`, so the run loop's
  `ExitRequested` shuts the engine down as for any quit) and `MenuActivated` (sent by the shell, never by the engine: a
  native menu item was chosen; `EventForwarder::send` puts it on the same channel), `AgentConnected` (an agent's
  session began: its `AgentView`), `AgentCommand` (one command of the agent as the window lists it, numbered from 1;
  the session keeps the last 500, `AGENT_LINES`, and counts the older ones in `dropped`) and `AgentDisconnected` (the
  session ended, whoever ended it; its open question stays the user's). The snapshot carries the open session
  (`Snapshot.agent`, `null` without one; the UI draws the mark and the agent's list from it). The snapshot
  carries the bar too (`Snapshot.menu`) and the button bar (`Snapshot.buttons`: whether it is shown, its buttons each
  with its command's title and whether it can run now; the engine queues `ButtonsChanged` after the event that changed
  it, when it differs from the one last sent, in `menus.rs` beside the availability).
- **A running operation**: `OperationStarted` carries its kind and title (`core.operation.title.<kind>`) when the
  engine launches it; a refused request sends no start, only its end. Each `OperationProgress` tells its phase
  (planning, confirming, acting, verifying), the item being handled and the seconds left, which the engine computes
  from its clock and the bytes per second since the first acting progress (`None` until a second has passed); a
  change of phase is sent at once, else at most one progress per clock second. `OperationFinished` carries the
  outcome, its summary (`core.outcome.<kind>.<end>`) and where the UI shows it (`display`, an `OutcomeDisplay`):
  `OperationOutcome::display`, the one rule, gives `dialog` when nothing was done and there is a reason (a `Refused`
  outcome, a `Failed` one with no item done, a `Done` one with no item done and a refused or failed line) and `strip`
  for anything else (a success, a partial success, a cancel, only skipped lines, a dry run's report; the user,
  2026-12-09); every producer builds the event with `Event::operation_finished`, which fills both. The UI draws the
  title, the progress and the summary with the report's lines (see "UI"). The running operation is in the snapshot
  (`Snapshot.operation`, its last progress `null` right after the start), so a UI that connects mid-run draws it.
  After the run the engine lists again the panels showing a touched folder or the folder a typed destination wrote
  (the report's `written_to`), and the panel showing the new or renamed item puts its cursor on it (`land_on`).
- **Questions**: the engine keeps one queue per window (`crates/engine/src/questions.rs`): one question shown, the
  others waiting in the order asked. The shown one is published with `QuestionAsked` and is in the snapshot
  (`Snapshot.question`); an answer the question refuses leaves it shown (`bad-answer`, or `invalid-fields` with its
  `fields`), an accepted one or Cancel closes it (`QuestionClosed`) and shows the next; an answer to a question that
  is not shown (one still waiting, one already answered) is refused `unknown-question`, so nothing is done twice.
  Every asker is woken: on its answer, on Cancel (its run cancelled too), on its operation cancelled or its zone gone
  (its questions purged and closed) and on shutdown, which empties the queue and sends no `QuestionClosed`.
  Besides an operation and an action, the engine asks three questions of its own, the mask dialog
  (`crates/engine/src/masks.rs`), the compare form (`crates/engine/src/compare.rs`) and the save form
  (`crates/engine/src/lists.rs`): no thread waits on them, `answer_question` applies their answer under the lock before
  it returns, the mask only to the folder the panel showed when it was asked, the compare only while both panels show
  the folders it was asked about, the save only while the panel shows the folder it was asked for (its `WriteText`
  starts once the lock is released).
- **The keymap** is the core's (`KeyBinding`s in the snapshot); the UI resolves a key to a `KeyCommand` and sends its
  command. One command never reaches the core: `OpenSettings` (`⌘,`) opens the settings screen, which is the UI's own
  state. `⌘=`, `+` and `⇧+` select by mask, `⌘-`, `-` and `⇧-` unselect (`SelectByMask { mode }`); a key is matched by
  the character it types, so `⇧=` (key `+` with Shift) and the keypad's `+` (key `+` alone) both select. Space sends
  `select` `toggle-by-key` (the engine moves on, as `core.panels.space-advances` says), `⇧↑` `⇧↓` sweep, `⌘A` selects
  all, `⇧⌘A` none, `⇧⌘I` (and the keypad's `*` in the classic preset) inverts, `⌃⌘=` selects the same extension and
  `⌃⌘R` restores the selection. `⌥⇧Enter` computes every folder's size (the native menu shows no key for it: only `⌘`
  and function-key chords get one) and `Escape` stops computing sizes (a key in a text field, a dialog or a sheet never
  reaches the keymap, so their Escape is their own); Space sizes a folder as its setting says. `⌘A` outside a text field
  is the keymap's: it takes the key and sends `select` `all` once, and the Selection menu's item shows it; inside a
  field the keymap leaves it alone and the Edit menu's system Select all selects the field's text. A key may run
  twenty-six kinds of command (`KeyCommand`): the cursor, selection, opening, panel and settings commands above, a
  module's action, a user command, the user menu, the menu bar as one menu, the context menu, the command palette, the
  keys' section of the settings, the button bar's toggle, quit, and the eight of the selection and the sizes (`Select`,
  `SizeFolders`, `CancelSizing`, `CountEntries`, `ShowBreakdown`, `ComparePanels`, `SaveSelection`, `LoadSelection`),
  and the two of the sort (`SortBy { key }`, `ToggleFoldersFirst`). The sort keys are `⌃⌥⌘1` name, `⌃⌥⌘2` extension,
  `⌃⌥⌘6` size and `⌃⌥⌘5` date in both layouts; `⌃F3`–`⌃F6` are the system's and no layout binds them. Option makes a
  digit type another character, so with Option held `matches` and `chordOf` read a digit from the key itself
  (`pressedKey`, `event.code`); a chord stored before with Option and a digit was the character typed and is recorded
  again. "Folders before files" has no key.
  The core's commands gain the fifteen of the selection and the sizes, named and placed in the Selection and View menus
  and the context menus, and the five of the sort (View, group 2), forty in all. A chord stores a one-letter key
  lower-case (`N` is `n`) and is checked wherever it is read, so
  a stored change is validated like a typed one. The keymap's contexts, the presets a module provides and the user's
  changes (`KeyChange`) are the core's data, merged
  by the pure `merge_keymap`; a module declares that it owns the keymap with `ModuleDescriptor::with_keymaps` (the
  registry admits one owner), and the core's own commands are described by `core_commands`. The engine merges the
  keymap (`crates/engine/src/keys.rs`): the owner's chosen preset, or `default_keymap()` without an owner, the user's
  changes and the free default keys of the actions (a default key already bound, or freed by the user, is simply not
  used). It keeps the result in its state, gives it in the snapshot (the actions' keys come from it) and sends
  `KeymapChanged` when the preset or the changes setting changes the bindings, and whenever the list of user commands
  changes. A user command is bound like an action (`RunUserCommand`, a row of its own in the key editor after the
  described commands); a change binding one that is gone is dropped from the merge and listed among the dropped
  bindings. The module `hotkeys` owns the keymap: the classic two-panel preset (the default: the function keys with
  their `⌘` twins, `F2` the user menu, `Insert` selects, `F9` the menu, `F10` asks to quit, `⇧F10` the context menu,
  `⇧⌘P` the palette) and the Mac preset (the `⌘` chords and `⌃Enter` for the context menu), and the chords macOS keeps
  for itself; a one-letter chord matches in either case (`⇧⌘N` arrives as the key `N`), in the core's own matching of a
  stored chord and in the UI's `matches`. F10 (`quit`) asks "Quit Childhood Commander?" through the engine's own
  question (`quit_question`, `crates/engine/src/quit.rs`, answered under the lock, never twice at once, never skipped by
  a setting); `⌘Q` stays the system's Quit, the App menu's predefined item, and asks nothing.
  The system's function-key preference (`FunctionKeys`: `Standard`, or `Media` when F1–F12 control the Mac) is read
  through the port `KeyboardSettings` when the engine starts and when the app becomes active (`app_activated`, on the
  window's focus), carried by the snapshot (`functionKeys`) and sent as `FunctionKeysChanged` when it differs. When
  it is `Media` while the merged keymap binds a function key, the first `hello` shows the keymap owner's one-time
  notice (`core.keys.function-keys.title`, `.text`, a text view of the owner) and sets the owner's hidden notice
  setting (`hotkeys.function-keys-notice`), so it is never shown again; a failed save shows it again next start.
- **Menus**: a command sits in a menu of the bar by its place (`MenuPlace`: a `MenuId`, a group and an order, the group
  being what a separator divides), and in a context menu by its `ContextPlace`s; a core command has them in
  `core_commands`, an action in its descriptor. The pure `menu_bar` and `context_menu` (`crates/core/src/menu.rs`) lay
  the menus out: the system's leading items, the commands by group, the system's closing items (`SystemItem`: worded and
  acted by macOS), a menu with nothing in it left out. An item carries the command, its title, its first chord from the
  merged keymap, whether it is enabled and, for a toggle, whether it is on. What is enabled is the active panel's
  availability (`Availability`: the cursor on an entry, not the parent row; something selected), by the same rule as
  `Target::applies`. The user menu (`user_menu`, `MenuBar.user`) holds the user commands in the list's order, a group's
  commands in one submenu where its first command is, each greyed by the same rule; when it is not empty it is also the
  Commands menu's submenu "User commands". The engine keeps the bar (`crates/engine/src/menus.rs`): it is in the
  snapshot and in `KeymapChanged`; whenever the availability differs from the one last sent (the cursor, the selection,
  a listing, another panel made active) the engine queues `MenuChanged` after the events of the change, under the lock
  that takes the outbox, and the snapshot is built with the availability it records. Only `Engine::snapshot`, the UI's,
  records it; every other reader (the agent's session, the player) reads by `Engine::peek`, which records nothing, so a
  read between a change and its sending loses no `MenuChanged`. Seven items are checked: View › Quick View while the
  quick view is on, the Help menu's two switches and the Go menu's "Link the panels" from the engine's own state
  (`set_agent_listening`, `set_debug_journal` and `toggle_linked` queue `MenuChanged`, and so does the link turning
  itself off), and three, each from its setting: the button bar's toggle, "Folders before files" and "Show hidden files"
  (`refresh_check` queues `MenuChanged` when one of these settings changes); the sort lines have no check, as each panel
  is sorted on its own and its column headers show it. The UI words the bar (`useNativeMenu`: every `Text` resolved in
  the current locale, each command item's id `m:` and its
  command's wire form, so a choice made on an older bar still runs what it showed) and sends it with `set_menu`, one at
  a time and only the newest waiting, once the dictionary is loaded and whenever the bar or the locale changes; the
  shell builds it natively on the main thread (`app/tauri/src/menu.rs`: a system item is macOS's own, Window and Help
  are the system's window and help menus) and, for a bar that differs only in what is enabled or checked, only updates
  those items. The menu library flips a check item itself on every choice, so on a menu event the shell sets the chosen
  check item back to the last applied bar's `checked` (`restore_check`, on the main thread, in the order the bars are
  applied, so the last bar always wins; `checked_in` decides it, without a native menu): a choice that changes nothing
  (a refused save, a command dropped while the keymap is paused) leaves the check as the core has it, and only a
  `MenuChanged` moves it. A chosen item comes back as `menu-activated` and runs through the keymap's own path
  (`runCommand`), dropped while the keymap is paused, so a key never runs twice and never under a dialog. A chord is the
  item's key equivalent only when it cannot take typing from a field: it holds ⌘, or its key is F1–F20 (the core's
  `KeyChord::is_function_key`) with any modifiers (`menu/accelerator.rs`); any other chord, a ⌃ chord without ⌘ included
  (⌃A, ⌃E, ⌃K are macOS's text-editing keys), is no key equivalent and the menu shows no key for that item. **Popups**:
  `popup_menu` shows a menu at a point of the window (`popup_menu_at`) and waits for the build, not for a choice; its
  items are planned and built as the bar's (`plan_items`), `menu.id` and `menu.title` are not shown, and a chosen item
  comes back as `menu-activated`. The UI's `popup(items, point)` leaves out the system items and the separators they
  leave first, last or doubled, names each command item `p:` and its command's wire form (as the bar's `m:`, so an id
  never resolves to another command) and shows nothing for an empty popup. F9 (`show-menu`) pops the whole bar up as one
  menu, a submenu per menu, at the active panel's top-left corner (`panelAnchor`: macOS gives no way to open the menu
  bar itself). F2 (`user-menu`) pops the snapshot's `menu.user` up the same way, a group as a submenu, and does nothing
  while the user menu is empty; a chosen command runs as its key would (`run-user-command`). The program question's body
  is drawn by every kit: the program, each argument on its own line (a line break shown as `↵`), the folder and the
  note. **The context menu** is built by the core from the commands' `context` places with the same `MenuItem` data
  (`Engine::context_menu`, `crates/engine/src/menus.rs`): the engine chooses the place (`Selection` whenever something
  is selected, `Entry` otherwise, `Background` for no entry and for the parent row), moves the cursor to the entry and
  makes the panel active (so an item runs, as its key would, on what the menu was opened on) and answers the items with
  the merged keymap's chords and the panel's availability; the selection is never changed.
- Every command is listed in `app/tauri/build.rs` (`COMMANDS`) and granted in `app/tauri/capabilities/default.json`;
  the two other permissions are Tauri's own `core:window:allow-start-dragging` and
  `core:window:allow-internal-toggle-maximize`, for the window's drag region (a drag; a double-click zooms); nothing
  else is granted: no network, no shell, no file system. `app/tauri/tests/config.rs` fails when the handler,
  the manifest, the capability and the UI's `COMMANDS` differ, and when a command's parameters (in camelCase) and
  the arguments the UI's `ipc/index.ts` sends differ.
- The types the IPC carries are generated from the core's Rust types with `ts-rs` into
  `app/ui/src/ipc/bindings.generated.ts` by `app/tauri/tests/bindings.rs` (`UPDATE_BINDINGS=1` rewrites it). The
  file lists every IPC type of the core, and a test refuses a listed type that names an unlisted one.

## Dictionaries

- **One `locales/<locale>.json` per crate with texts**, embedded with `include_str!`: `crates/core/locales/en.json`
  (the core's catalog) and `modules/<id>/locales/en.json` (each module's own namespace).
- **The merged dictionary**: `get_dictionary(locale)` returns the core's texts and every module's for the locale,
  each key missing in it filled from English. A translation holds only known keys, with English's placeholders
  (`check_translation`).
- **The UI's own texts** live in `app/ui/src/locales/en.json`; their keys are a TypeScript type (`UiKey`), so a
  missing key is a compile error. The UI's `t()` resolves both kinds: `{name}` placeholders, plural forms by
  `Intl.PluralRules`, sizes and dates formatted by `Intl` in the locale. No i18n library.
- **The locale** follows the system's languages (sent by `hello`) when a dictionary exists for one, English
  otherwise; the setting `core.ui.locale` overrides it.

## The app's data folder and settings

- The app's own files live in `~/Library/Application Support/io.github.alexsergey.childhood-commander/`, opened once
  as a `DataFolder`: an absolute path, never a symbolic link, created with mode `0700`. Only `commander-store` touches
  it.
- `journal/` holds the debug journal of the operations (`FileJournal`): one `NNNNNN.jsonl` per run, made `0600` in a
  `0700` folder that is never a link, one JSON object per line counted by `n` from 1 and never a time; at most 20 files
  of 4 MiB (the oldest removed before a run's file is made, a file cut with its `cut` line), off at every start and
  turned on for one launch by the Help menu's "Write a debug journal of operations" (`set_debug_journal`), read on or
  off. A run whose file cannot be made (the folder gone, the disk full, past run 999999, a rotation that failed) is not
  written at all, and nothing tells it.
- `recent.json` holds `{ "format": "recent", "version": 1, "lists": { "masks": [ … ] } }` (`FileRecentStore`, written
  atomically): the lists the app remembers, today the last ten masks (the folders of the navigation are in
  `session.json`). It is read at the start; a missing file is empty lists, a broken one is replaced by the next save, a
  newer one is never written over.
- `session.json` holds `{ "format": "session", "version": 1, "active": "left", "panels": { "left": <panel>, "right":
  <panel> }, "recent": [ <folder>, … ] }` (`FileNavigationStore`, written atomically): the navigation kept between
  launches. A panel is `{ "folder": <folder> | null, "mask": <text> | null, "back": [ … ], "forward": [ … ] }` (back and
  forward oldest first, at most 64 each; `recent` newest first, at most 100), a folder
  `{ "zone": <zone key>, "volume": <UUID>, "path": <path> }` with `volume` only when known; a folder whose path is not
  UTF-8 is left out. A kept folder is found by its UUID first, on that volume wherever it is mounted (its path moved
  under the zone's root); else on the zone of its key, never when that zone's UUID is another one (one not known yet
  matches by the key). A missing file is the default session; a broken one is kept aside before the next save
  (`session.broken.json`, then `session.broken-2.json` … `-9`; none free: nothing written, see the [known
  issue](../known-issues/store-nine-broken-files-kept-aside-stop-the-saves.md)), a newer one is never written over.
- `favourites.json` holds `{ "format": "favourites", "version": 1, "next": <id>, "items": [ <item>, … ] }`
  (`FileNavigationStore`, written atomically): the user's own list, never mixed with what the app records. An item is `{
  "id": <id>, "kind": "folder" | "both" | "group", "name": <text>, "letter": <one character> | null }` with its
  `folder`, its `left` and `right`, or, for a group, its `items` (folders and both-panels ones only: one level); `next`
  is the id the next item gets, so a removed id is never given again. A favourite with a path that is not UTF-8 is left
  out. It is read and written apart from `session.json`, so one failing never stops the other; a missing file is the
  empty list, a broken one (any other form, two items of one id) is kept aside before the next save
  (`favourites.broken.json`, then `favourites.broken-2.json` … `-9`; none free: nothing written), a newer one is never
  written. The saves of both files are serial.
- `settings.json` holds `{ "format": "settings", "version": 1, "values": { <key>: <value> } }` and is written
  atomically. The schema is typed in the core (`SettingKey`, `SettingKind`, `SettingValue`, `SettingDescriptor`); the
  core's settings are `core.ui.theme` (default `modern`), `core.ui.locale` (default `system`) and `core.ui.divider`
  (the place of the divider between the panels in per mille, a number from 200 to 800, default 500, hidden: not shown
  on the settings screen), and a module declares its own as `<id>.<name>`. The core also declares the confirmations a
  user may skip: `core.confirm.trash`, `core.confirm.copy`, `core.confirm.move` and `core.confirm.drop`, on by
  default, in the section `Confirmations` (after `Panels`). The questions that are always asked (the permanent delete,
  the conflict, the protected item: `ALWAYS_ASKED`) are not settings at all, so no stored value can skip them. The
  engine answers a confirmation whose setting is off itself (`EngineQuestions::ask`, after the module check, through
  the question's own `check`, so a refused field still shows it), so no executor reads a setting.
  `SettingsView.alwaysAsked` lists the three always-asked questions with their reason, built from `ALWAYS_ASKED` and
  never from the store; the settings screen shows them after the section's switches with "Always asked".
- **The panels' order is remembered in three keys**: `core.panels.folders-first` (a toggle, on by default, shown in
  `Panels`) for both panels, and the hidden `core.panels.left-sort` and `core.panels.right-sort` (a choice of the eight
  `Sort::stored` forms, `name-ascending` by default). The sorts are read at the start and written by `sort_by`, before
  its panel is sorted and only when the value changes; writing one sorts nothing by itself. That save is silent: when
  the file cannot be written, the panel is sorted all the same and only the memory is lost. A change of
  `folders-first`, from the settings screen or `toggle_folders_first`, sorts both panels, the left one first; there a
  refused save is an error and nothing changes. A file of an older version has no such keys: the defaults. A damaged
  value, or one of a later version (a column this one does not know), is the default with the usual problem, and stays
  in the file until the panel is sorted again. An older app keeps the keys it does not know.
- **Sections and descriptions**: a core setting declares its section, a `CoreSection` (`General`: the theme and the
  language; `Panels`: the Space key's two toggles, "Folders before files", "Show hidden files", "Keep the history
  between launches", the hidden divider and sorts; `Confirmations`: the four switches; `Viewer`: the wrap of long lines,
  and the three of the pictures: the zoom kept, around the ends, the seconds of the slideshow), and the schema refuses
  one without; a module's settings are listed in the module's own section (`SettingSection::Module`) and may not be
  placed in a core one. `SettingsSchema::sections` lists the sections that hold a shown setting, the core's in their
  order and then the modules', so a section with nothing shown is not listed. Every setting has a description,
  `<key>.description`; a module with a shown setting ships `<id>.module.name` and `<id>.module.description` for its
  section.
- **A setting's view carries its resolved texts**: `get_settings` returns a `SettingView` per setting with its value,
  its label, its description and its options' labels as the core's `Text`, its problem, the id of its section, and
  whether it is shown. The `SettingsView` carries the ordered sections that list a shown setting (General, Panels,
  Confirmations, Viewer, then the modules) with their titles and descriptions, `readOnly`, and the file's `notice` in
  the core's words, so the UI lists and words nothing of its own. A file that may not be written (`newer-version`,
  `unreadable`) is `readOnly`, and the settings screen disables every control; a broken one stays editable, its notice
  saying the defaults are in use. The UI reads them once after `hello`; `SettingChanged` keeps its copy fresh.
- **A setting is a toggle, a choice, a number or a structured value**: a list of a closed shape (`Shape`), always
  hidden, written only by its own commands, never by `update_setting`. Every value of the file is read; none is
  skipped.
- **One bad value never costs the others**: it falls back to its default and is reported (`SettingProblem`), and the
  stored value is written back as it was by every save until the user sets that key (`ResolvedSettings::to_stored`), so
  an unrelated or automatic write never loses a damaged list the user may fix by hand. A file that fails the full decode
  is kept aside as `settings.broken.json` before anything overwrites it. An older file is migrated in memory; a file
  from a newer version is never written.
- `selection.txt` is the list file of a user command's `SelectedListFile`: written atomically (`0600`) for a run, one
  path per line as its exact bytes (the engine refuses a run whose paths hold a line break), and emptied after it
  (`FileSelectionList`); it is never removed, so the single deletion point stays the only code that removes a file.

## Development builds and sandboxes

The app is composed in one of three modes, chosen once in its setup (`app/tauri/src/mode.rs`,
`app/tauri/src/compose.rs`). The operations port of every mode is `GuardedOperations` in front of the `Executor`, so
every operation passes the reach first and the executor admits each act again. The Trash of the executor is chosen by
the mode (`app/tauri/src/compose/trash.rs`): the sandbox's `SandboxTrash` in a sandbox, `RefusingTrash` in a dry run
(which acts on nothing), the system's `MacTrash` in a release build only.

| Mode    | Build                                     | Paths                                              | Reach                                                                     | Trash                         |
| ------- | ----------------------------------------- | -------------------------------------------------- | ------------------------------------------------------------------------- | ----------------------------- |
| release | release                                   | the data folder, the home                          | `RealDisk` (exists only in a release build)                               | `MacTrash`, the system's      |
| dry run | debug, `COMMANDER_SANDBOX` unset or empty | the development identifier's data folder, the home | `DryRun`: checked and logged, nothing done                                | `RefusingTrash`               |
| sandbox | debug, `COMMANDER_SANDBOX=<folder>`       | `<folder>/.commander-data`, `<folder>/home`        | `Sandbox`: strictly inside `<folder>/home`, never the sandbox's own files | `SandboxTrash`, `home/.Trash` |

- **A zone off the disk** has a rule of its own beside the mode's reach: `ZoneReach` (`commander-operations`) is the
  disk's `Reach` with a `ZoneRule`, chosen by the mode and the bus (`zone_rule`, `app/tauri/src/compose.rs`); no
  variable and no setting widens it. A side on the disk is judged by the `Reach` alone, so no rule of the zones opens a
  path of the Mac's: a sandbox copies from a real phone into its `home` and nowhere else.

  | Mode    | A real phone (`Usb::Real`)             | A simulated one (`Usb::Simulated`)       |
  | ------- | -------------------------------------- | ---------------------------------------- |
  | dry run | `ReadOnly`                             | `ReadOnly`                               |
  | sandbox | `ReadOnly`                             | `Only`, the zones whose key is a phone's |
  | release | `All` (exists only in a release build) | `Only`, the zones whose key is a phone's |

- **The disks' acts** have a rule of their own too: `GuardedDisks` (`commander-operations`) stands in front of the
  disks `LocalZones` is given, its `DiskRule` chosen by the mode and by whether the disks are the Mac's (`disk_rule`,
  `app/tauri/src/compose.rs`); no variable and no setting widens it. What is listed is not guarded. `ImagesOnly` judges
  the list the act itself resolves the disk on (`Disks::act_if`): the disk, and for an eject every volume of its
  device, is a disk image, else `DiskError::Development`; a kind not told yet is not an image.

  | Mode    | Real disks (`HostDisks::Real`)         | Simulated ones (`HostDisks::Simulated`) |
  | ------- | -------------------------------------- | --------------------------------------- |
  | dry run | `Nothing`                              | `Nothing`                               |
  | sandbox | `ImagesOnly`                           | `Simulated`                             |
  | release | `All` (exists only in a release build) | `Simulated`                             |

- **The variable is read once, by a debug build only**: `COMMANDER_SANDBOX` exists only in debug code; a release
  build ignores it whatever it holds and always runs on the real disk.
- **A refused sandbox stops the app**: a folder that `SandboxRoot::open` refuses (no marker, a damaged one, a link,
  not a folder) ends the start with the error on stderr; it never falls back to the dry run, so a mistyped path cannot
  pass for a sandbox. In a sandbox the zones stay the Mac's own disks, so the panels may browse the rest of
  the disk, read only: every operation on a path outside the sandbox's `home` is refused by the reach, and a marker
  damaged after the start refuses every later act.
- **The identity check**: a debug build under the released app's identifier (`io.github.alexsergey.childhood-commander`)
  refuses to start (`start it with npm run dev`); the development config runs it as `<identifier>.dev`, so a
  development build never reaches the released app's data folder.
- **The user's programs**: `GuardedPrograms` puts the reach in front of every program of a user command. A sandbox
  runs only a program inside its `home`, in `home` or a folder inside it, with every path argument `home` itself or
  inside it, and none of them a link or resolving outside `home` (a literal is never a path; the list file is the
  app's own). The guard limits what the app hands a program, not what the program itself does once it runs. A dry
  run checks the same paths, logs one `program` line (the program, the arguments, the folder, the check) and starts
  nothing; a release build runs the user's own program as it is.
- **The dry run's log**: `NO_COMMIT/dev-runs/<run>.jsonl` at the repository's root (git-ignored), one JSON line per
  operation or program, the run named `run-<start>-<process>`. A log that cannot be made, or that stops being
  written, is told on stderr by the composition and the dry run goes on without it.
- **The public composition**: `compose`, `Paths`, `Host`, `Usb`, `Mode`, `Composition` and `module_ids` are the app
  crate's API, so the sandboxes' runner composes exactly what the app runs. `Composition.agent_place` is where an
  agent's session acts: `Sandbox` for `Mode::Sandbox`, `RealDisk` for a dry run and a release build.
- **The build in the IPC**: `AppInfo.build` (`BuildMode`: `release`, `dry-run`, or `sandbox` with its canonical
  path) tells the UI which build answers; `compose` names it from the mode and `setup` manages it for `app_info`.
- **The command**: `npm run dev:sandbox -- <feature|path>` (`scripts/dev-sandbox.ts`) opens `sandbox/<feature>` after
  topping it up, or a folder holding the marker, and passes the canonical (`realpath`) path in `COMMANDER_SANDBOX`.
- **The banner**: a development build says on screen how it reaches the disk. `useBuildBanner` (`logic/`) words it
  from `AppInfo.build` (`ui.app.banner.dry-run`, `ui.app.banner.sandbox` with the path; nothing in a release build)
  and every kit draws the string it is given.

## UI

`app/ui/src/`, one folder per layer, the boundaries enforced by ESLint (`no-restricted-imports`, tested by
`scripts/eslint-boundaries.test.ts`; [`../quality.md`](../quality.md), "Layer 2"):

| Folder    | What                                                                                                   | Never imports                                                  |
| --------- | ------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------- |
| `ipc/`    | the only module that calls the Tauri API: `COMMANDS`, one typed function per command, `CommandRefused` | —                                                              |
| `i18n/`   | `t()`, plural forms, formats, the dictionary's context                                                 | any other layer (the generated types excepted)                 |
| `state/`  | the client's copy of the core: a store fed by the events, `send` for commands (records a refusal)      | a theme, `app/`                                                |
| `logic/`  | theme-free hooks (`usePanel`, `useKeymap`, `useQuestion`, `useSettingsModel`, …): models, callbacks    | a theme, `app/`                                                |
| `kit/`    | the contract: `ThemeKit`, the props of every component a theme draws, `KitProvider`, `useKit()`        | `ipc/`, `state/`, `app/`, `themes/`; `logic/` but as types     |
| `themes/` | one folder per kit (`modern/`): its components and tokens in layers (`tokens/primitive`, `semantic`, `motion`, `base/typography`; colours only in `primitive.css`); a theme only draws | `ipc/`, `state/`, `app/`, another theme; `logic/` but as types |
| `app/`    | the composition: picks the kit by the theme setting, lays out the screen through it                    | —                                                              |

- **The panel's root** (`kit.Panel`) carries `data-panel` (`left` or `right`), and each zone tab `data-zone` (its id):
  the logic finds where a menu pops up through them, never through a kit's class name.
- **The size cell**: a row's `SizeView` becomes the cell's text in `logic/size-text.ts` (`sizeText`): `bytes` and a
  whole `counted` by `formatSize`, a partial one as `ui.size.at-least` ("≥ 4 kB"), `counting` as `ui.size.counting`,
  `unknown` empty; `usePanel` gives the kit the text, so no kit reads a `SizeView`.
- **The agent's list** (`useAgent`, `kit.AgentLog`): while `snapshot.agent` is set, a list "What the agent did" sits
  under the panels, its lines from the core (`AgentView.lines`: the tool's words, the details, the outcome with the
  reason of a refusal; the newest last and in view), folded to its header by the user (the UI's own state, gone with
  the session). An answer the agent may not give shows as a refused line, the question staying in the window.
- **The context menu** is asked of the core and popped up natively: a right-click (a ⌃-click too) on a kit's row
  calls `onMenu` (`contextMenu(panel, entry)`), on the panel's background `panel.contextMenu(null, point)`, both at
  the pointer; the keymap's `context-menu` (⇧F10 classic, ⌃Enter Mac) asks for the cursor's entry and opens under the
  cursor's row (`cursorAnchor`). A right-click never selects and never moves the cursor itself: the core does. A
  chosen item comes back as `menu-activated` and runs through `runCommand`.
- **`FrameProps.banner`** is the development build's banner (`null` in a release build); every kit draws it under the
  window's strip.
- **The agent's mark**: while `snapshot.agent` is set (`useAgent` in `logic/`, from the snapshot and the events
  `agent-connected`, `agent-command` and `agent-disconnected`; `null` otherwise) the screen gives the frame
  `FrameProps.agent`, the kit's `AgentMark`: the words `ui.agent.mark`, an icon and Disconnect (`ui.agent.disconnect`,
  which sends `disconnect_agent`; a refusal shows in the notice line). The modern kit draws it in the title strip at its
  end, before the gear, after the panels in the document. Tab is the keymap's panel switch and never reaches it; the
  keyboard's way to end a session is the Help menu's and the palette's "Let an agent control this window"
  (`toggle-agent-control`, a command the user may bind), which turns the switch off.
- Only `ipc/` talks to the Tauri API; the generated IPC types may be imported as types everywhere, never as values.
- **The notice** shows the last refusal or failure. A user's command that succeeds clears it; a row request the list
  makes as it scrolls or resizes (`show_rows`, sent with the rule `keeps`) does not, as the user did nothing the
  notice was about. A refusal of either kind is shown, but an `invalid-fields` refusal of an answer, which the
  question's dialog shows under its fields instead (the notice line would sit behind the dialog).
- **Theme loaders are injected**: `THEME_LOADERS` holds one lazy chunk per theme, and `App` takes its loaders as a
  prop, so a test adds a kit. A theme that fails to load falls back to `modern` and the screen shows a notice
  (`ui.app.theme-failed`); when no kit loads at all, the app shows only the failure.
- **The swap is proven by a test kit**: `app/ui/src/test/plain-kit/` is a kit of plain markup and another layout,
  never registered as a theme; `app/ui/src/app/kit-swap.test.tsx` mounts it and the modern kit over the same state
  and compares the commands they send.
- **The window** is one 1200 × 760 window, at least 900 × 600, with an overlay title bar (`titleBarStyle: Overlay`,
  the title hidden, the traffic lights at 16, 18): the kit draws a 40 px title strip marked `data-tauri-drag-region`,
  which drags the window and zooms it on a double-click (to the screen's visible area, never full screen), with the
  app's name in the middle and the settings button at the right.
- **The kit contract** (`kit/contract.ts`) holds, besides the panels and the module views, the `Frame`'s `settings` slot
  and `settingsButton` (the gear, a toggle shown pressed while the settings are open) and the `SettingsScreen`. The
  screen is a full-window section opened by the gear or `⌘,` (both do nothing while the settings are not loaded): the
  frame draws it in place of the panels, which stay mounted and laid out, `inert` and hidden, with the action bar (its
  strip stays empty), so the lists keep their scroll and no row is asked for. Its model, `useSettingsModel`
  (`logic/use-settings.ts`), is built from the core's `SettingsView` and holds only the query and the current section:
  the sections in the core's order, a row per shown setting with its description and control (a segmented choice, a
  select, a switch), the file's notice, every control disabled when the file is read-only. The search is the pure
  `logic/settings-search.ts`: a section is kept when its title or a row's label or description holds the query, case
  ignored, and the found runs are marked. `Escape` with a query clears it and focuses the search field, wherever the
  focus is on the screen; Back or `Escape` with an empty query closes it and gives the focus back to what had it (the
  body after `⌘,`, see the known issues).
  A section the core marks with an `editor` (the keys' section: `keys`) gets it after its rows:
  `SettingsScreenProps.editor` is a slot the app fills (`KeyEditorSlot`, which calls `useKeyEditor` and draws
  `ThemeKit.KeyEditor`): the commands with their chords, a search, "Add a key" recording the next chord, a remove
  button per chord (the focus then moves to the row's "Add a key"), a warning under a reserved chord, a refusal
  under its row, "Reset to the layout", the dropped bindings and the function-key notice.
  The section of the user commands (`commands`) gets `CommandsEditorSlot`, which calls `useUserCommands` and draws
  `ThemeKit.CommandsEditor`: the list with Edit, Move up, Move down and Remove, New command, and the draft as a form
  (Name, Program, Submenu, the arguments in order with Add text and a menu of the placeholders, Run in, Output, Save,
  Cancel). `useUserCommands` reads the page on mount and after each `keymap-changed`; the UI checks no name and no
  path: a refused save puts the core's problem under its field. After the command's draft come the buttons of the bar,
  one form each (Label, Icon, Runs, Save, Remove, Move up, Move down) and New button (`useButtonDrafts`); a refused
  Runs shows under its field.
  While a row records, the key never reaches the settings screen, so `Escape` stops the recording and does not close
  the settings. The key command `show-keys` opens the settings at the section whose editor is `keys`
  (`useSettingsScreen`'s `showSection`; the UI hardcodes no module id).
- **The button bar**: `ThemeKit.ButtonBar` is drawn in the frame's slot `FrameProps.buttonBar`, above the panels
  (`null` while the bar is hidden; `inert` and hidden under the settings with the action bar). `useButtonBar` turns
  `snapshot.buttons` into its model; a button runs through the keymap's own `runCommand` (dropped while the keymap
  is paused), a greyed one does nothing. "Arrange the buttons" starts the arranging: a drag to another button's place,
  or ⇧← and ⇧→ on a focused button, sends `move-button` (`editUserCommands`); Escape or Done ends it, and so does
  hiding the bar.
- **The filter bar**: `ThemeKit.FilterBar` is drawn by the kit's `Panel` in its slot `PanelProps.filterBar`, above the
  rows (`null`: no bar). `useFilter` (`logic/use-filter.ts`) gives its model while the bar was asked for or the core's
  `PanelView.filter` has a quick text or a mask: the field's text (each change sends `filter` with `quick`; a quick text
  the core shows that was not sent from here, an agent's say, is put in the field, unless one typed since is on its
  way), the mask's chip with its × (`clear-mask`), the bar's × (`clear-all`, and the bar closes) and
  `ui.filter.left-out`, "{count} not shown" as the core counts it (the UI computes nothing). In the field ↑, ↓, PageUp,
  PageDown, Home and End move the panel's cursor, Enter opens its entry, and Escape clears the quick text, closes the
  bar and takes the focus out of the field, back to the panel's keys. While a list or the breakdown covers the panel,
  these keys are the view's (`isFilterKeyIn`), never the covered rows'. `⌘⌫` deletes what is selected, else back to the
  start of the text, as an edit of the field's own; a file command's key with `⌘` or a function key is swallowed and
  runs nothing (`isFileCommandOfTheMenu`, `logic/filter-keys.ts`), as left alone it would come back from the native
  menu; a plain Delete or character bound to one, and the text's own chords (`⌘A`, `⌘C`, `⌘V`, `⌘X`, `⌘Z`, `⇧⌘Z`), stay
  the text's. The screen keeps the panel whose bar `quick-filter` asked for; the field carries `data-filter-field`,
  through which the logic puts the focus in it when asked.
- **The quick search**: `ThemeKit.QuickSearch` is drawn by the kit's `Panel` in its slot `PanelProps.quickSearch`, over
  the panel's foot, hiding the status line under it, in a polite live region named by `ui.quick-search.label`; only the
  active panel's `PanelSlot` gives one, `null` while no text is typed. `useQuickSearch` (`logic/use-quick-search.ts`)
  keeps the text: the keymap offers it every app key through `KeymapOptions.onQuickSearchKey(event, bound)` before it
  runs a binding, and it takes a character no binding wants (no ⌘, ⌃ or ⌥), and, while a text is typed, every character
  but Space (`-` goes on with `my`, and asks for a mask otherwise), Escape (clears) and Backspace (drops a character),
  so all keep their meaning otherwise. A Backspace held is the quick search's until it goes up, so emptying the text
  never opens the parent folder. Each change sends `quick_search` with the whole text and keeps the answer; a text no
  name holds is said in words (`ui.quick-search.not-found`). The text is cleared `QUICK_SEARCH_PAUSE_MS` (1 s) after the
  last key, when the active panel changes and when the panel's folder changes; the cursor stays where the core put it.
- **The quick view**: `PanelProps.cover` is what is drawn over a whole panel. The kit keeps the panel mounted and laid
  out below, `inert` and hidden, so its scroll stays to the pixel and no `show_rows` is sent. `PanelSlot` gives
  `ThemeKit.Viewer` there, with `ViewerModel.quick` from `useQuickView` (`logic/use-quick-view.ts`), for the panel the
  view does not follow. It draws the tabs, the notes and the body: no find bar, field, link or Back, its encoding in
  words, and no key of the viewer acts on it. The keyboard stays the panel's: a press in the body is stopped, and
  `useKeptOut` (`logic/use-kept-out.ts`) gives the focus back when a page's frame takes it.
- **The command palette**: `ThemeKit.Palette` is drawn in the frame's `question` slot (after a question and an
  outcome's dialog, which close it when they come) while it is open: ⇧⌘P (`open-palette`) or Commands › Find a
  command… opens it, and the keymap is paused while it is open. `usePalette` (`logic/use-palette.ts`) sends
  `findCommands` on every change, so the last answer sent wins and an older one arriving later is dropped; it resolves
  the core's titles, places and chords (`keyLabel`), cuts the title by the core's marks counted in characters, and
  moves the highlight (↑ ↓ wrapping, Home, End; a key of an input method's composition does nothing). Enter on an
  enabled line closes the palette first; the screen then runs the line's command through the keymap's own `runCommand`
  on the next render, as its key would; a greyed line runs nothing. Escape closes it and the focus goes back to what
  had it.
- **The breakdown**: `ThemeKit.Breakdown` is drawn by a kit's `Panel` in place of its column headers and list while
  `PanelModel.breakdown` is set; its list takes the focus when it is drawn, with each view the core sends and on a click
  inside it. `useBreakdown` (`logic/use-breakdown.ts`) resolves the core's title, total, lines and note (why a folder
  has no line: empty, or unreadable); the size by `sizeText`, the share by `formatShare` (none while a line is counted):
  the UI sorts, sums and divides nothing. The highlighted line is the UI's own, kept per folder: Back finds the line it
  left, a new folder or a line no longer shown highlights the first one. A click highlights a line, a double click goes
  into its folder (while the lines still move it may be another's: [known
  issue](../known-issues/ui-breakdown-double-click-on-moving-lines.md)). ↑ ↓ (clamped), Home and End move it, Enter on a
  folder's line sends `breakdown` `into`, Backspace `back`, Escape `close`: these keys are taken on the window wherever
  the focus is but a text field, a dialog or a focused button (`isAppKey`, the keymap's own rule), and the keymap
  matches none while it is open. A command from the menu bar, the context menu, the palette or the button bar closes it
  first, then runs (`runCommand`). The focus goes back to what had it when it closes.
- **The picker**: `ThemeKit.Picker` is drawn by a kit's `Panel` in place of its column headers and list while
  `PanelModel.picker` is set (the breakdown, when open, takes the place first). `usePicker` (`logic/use-picker.ts`)
  resolves the core's title, rows and states (`ui.picker.state.*`; a row greyed for `missing` and `zone-absent`, the
  current one marked) and `ui.picker.filter` / `ui.picker.empty`: what is listed, its order, its letters and the filter
  are the core's. The UI sends what is typed (a printable key appended, Backspace dropping the last character, ⌘ and the
  letter of a row shown, while nothing is typed, for the other panel; ⌘ with any other letter is left to the app, so ⌘Q
  quits) as `picker` `typed`, and Enter, ⌘Enter or a click as `pick`; Escape sends `close`, or in a group of the
  favourites `enter` with no group. The highlight (↑ ↓ wrapping) is the UI's own and goes back to the first row whenever
  the rows change, but for a favourite just moved, which it follows, and one removed or moved out of its group, whose
  place it keeps (the next row, else the last); a row gone to before the core answered is kept too, and one is given
  back with its rows, as when a typed letter is taken back. A list just opened starts on its first row. An edit key held
  edits once; only a move in the level goes on. The keys are taken on the window as the breakdown's are (`isAppKey`),
  the keymap is paused while a picker is open, a command from a menu closes it first, and a refused pick is the notice
  with the list kept. A key bound to a file command (a module's action, a user's command) that an open picker or
  breakdown does not use is taken all the same (`useWindowKeys`, and the filter's field for itself): left alone, the
  native menu's key equivalent would run it on entries the view covers.
- **The question**: the core's shown question (`CoreState.question`) is drawn by `ThemeKit.Question` in the frame's slot
  `FrameProps.question`, over everything, inside the kit's own `Dialog` (its `DialogProps` take `busy`, `describedBy`,
  `onKeyDown` and the `alertdialog` role; one dialog element, one focus and close logic). `useQuestion`
  (`logic/use-question.ts`) builds the model with the pure `logic/question-model.ts`: every text, letter, the size line,
  "and N more" and a text field's selection are the core's, resolved, never computed; it keeps only the values typed,
  the "for all" box, whether an answer is in flight (from the answer until its question closes, or until the core
  refuses it: the answers and fields disabled, a second answer sends nothing) and the problems the core's
  `invalid-fields` refusal put under the fields until the next answer. Cancel sends no value. The keys are the pure
  `logic/question-keys.ts`: Escape is Cancel, Enter the default (a focused button's own, a focused check box toggled), a
  letter its answer or the "for all" box, case ignored, unless the focus types in a field (an input, a select, an
  editable text), an input method composes or a modifier other than Shift is held. What was typed, a secret included, is
  dropped once its question closes or another is shown; a secret input is set as the element's property only, never as
  its `value` attribute; it stays only across a refusal of the same question, after which the focus goes to the first
  refused field, else back. On open the first field takes the focus with the core's selection, else the default answer,
  which is never the destructive one; on close it goes back. While a question is shown the keymap is paused, so no panel
  key reaches the core. **One press answers one question**: a key held down (`event.repeat`) answers nothing, turns no
  "for all" and presses no focused control, in every question, while it still types and scrolls. The key that answered,
  turned the box or pressed a control is taken (`useTakenKeys`): its repeats reach nothing, neither the next question
  nor the panel, until it is let go, the window loses the focus or it is pressed anew. The second click of a double one
  presses no answer of the tone `danger` (`useAnswerPress`, `kit/answer-press.ts`), and a held Escape closes no dialog.
  A dialog is never taller than the window: its title, the danger and the answers stay in view and the question's
  content scrolls. A text field's `suggestions` (the mask dialog's last masks) are drawn under it as a list of buttons
  named by `ui.question.suggestions`: ↓ in the field moves to the first (↑ from the first goes back), and Enter, Space
  or a click on one puts it in the field and gives the field the focus back; the answer is still the field's text. A
  field that `completes` (Go to folder's) has the folders of `FolderCompletions` in a second such list,
  `ui.question.completions`, which ↓ enters first: `useCompletions` (`logic/use-completions.ts`) sends `complete_folder`
  on each change of the text and gives an answer only while it is for the field's current text; Tab puts the folders'
  common start in the field, and does nothing while the folders for the text are still asked for. A key of an input
  method that is composing is its own in every such field (`isComposing`, `kit/composing.ts`).
- **The operation and its outcome**: the frame's slot `FrameProps.operation` holds the kit's `Progress` while an
  operation runs, else its `Outcome` while the last outcome is shown in the strip, else nothing, so the two never
  show together. An outcome the core marks `display: 'dialog'` is drawn instead by the kit's `OutcomeDialog` in the
  frame's `question` slot: a modal dialog titled by the summary, its lines (the reason first) and one OK button
  (`ui.outcome.ok`) with the focus; OK, Enter and Escape close it as the strip's Close does, the keymap is paused
  while it is open and the focus goes back to what had it.
  `useOperation` (`logic/use-operation.ts`) gives the core's title (`OperationStarted.title`), the item being handled
  and one detail line, all the core's or a `ui.*` text: `ui.operation.planning` while the engine plans, else the bytes
  (`ui.operation.bytes`) when their total is known or the items (`ui.operation.items`), as
  `ui.operation.time-left` when the engine has a time left (`formatDuration` of `i18n/format.ts`); its `cancel` sends
  `cancel_operation`. `useOutcome` (`logic/use-outcome.ts`) resolves the last `operation-finished`: the core's summary,
  a tone (done, done with warnings when the report has lines, failed, cancelled, refused), the report's lines in the
  core's order (a failure's or a refusal's reason first) and `core.operation.dry-run` for a dry run; it is shown until
  Close (the closed id kept in React state, never sent) or the next `operation-started`, which clears it. Each line
  names its kind in words (`ui.outcome.kind.*`), so colour is never the only sign, and a failure's or a refusal's
  lines are open without a click (`linesOpen`). The modern kit draws it as a `role="status"` strip with its lines
  under "Details"; Escape does nothing there.
- **The column headers**: `PanelModel.columns` holds a `ColumnModel` for each of name, extension, size and modified: its
  word, the direction when the panel is sorted by it (`PanelView.sort`) and `sort`, which sends `sort_by` with the
  column's key. The UI never sorts and never picks a direction: the rows and the header change with the next
  `panel-changed`. The rows are a `listbox`, where `aria-sort` is not valid, so a kit draws the headers as a small
  `table` of their own beside it: one row of `columnheader`s, each holding a button, the sorted one with `aria-sort`;
  the arrow is hidden from a screen reader. A click on a header activates its panel and leaves the focus where it was
  (`mousedown` is prevented), so Enter and Space stay the list's. A column that gives way in a narrow panel takes its
  header with it; its key still sorts. A key held down sorts once: the keymap takes the repeats of a sort's key and of
  `ToggleFoldersFirst` and sends nothing, and a header with the focus drops the repeats of Enter. A double click on a
  row opens nothing when its first click was seen on another entry (`usePanel`, for every kit): a sort may move the rows
  between them. A first click that only brought the window to the front never reaches the page and refuses nothing; the
  clicks are forgotten when the window loses the focus.
- **A panel that is not current** (`PanelModel.stale`, `StatusBarProps.stale`): a kit writes `ui.panel.not-current`
  before the status, in an element of its own. The modern kit draws the rows in the list's secondary text too
  (`data-stale` on the panel), the selected ones in their own colour; the words are the sign, the colour only helps.
  They stand in a polite live region that is always there, so a screen reader tells them when they come. The last part
  of the path is a button then, described by `ui.panel.list-again`; in the modern kit it is plain text otherwise.
- **The virtual list**: the panel's list is a scroller with a block of `total` rows' height; it draws only the rows of
  the core's window, shifted into place. `kit/virtual-range.ts` (pure arithmetic every kit may share) turns the scroll
  offset into the range of rows to ask for, and the kit sends `show_rows` on every change of it, and once more when the
  core's window has moved off the range. Beside it,
  `kit/focus-trap.ts` (`nextFocus`) cycles Tab and Shift+Tab through a dialog's enabled controls.
- **The modern kit's tokens in two layers**: `tokens/primitive.css` holds every colour value, `tokens/semantic.css` the
  tokens the components read (surfaces, text, lines, the `--list-*` group of the file list with its row lines and every
  other row's stripe, sizes) and the depth: the sheen laid over raised fills, the elevation triplets
  (`--elevation-N-surface`, `-border`, `-shadow`), the sidebar and tile surfaces, the fading separators and the glows
  (all `none` under `prefers-contrast: more`; a glow is always the only shadow of a pseudo-element faded by `opacity`),
  with `motion.css` (the durations, easings, press scale and distances, all at rest under reduced motion) and
  `base/typography.css` (the type scale: `--type-<step>-size`, `-line`, `-weight`, `-tracking`, label to title-2) beside
  them. Tests check every text pair at WCAG AA, that no component writes a colour or a raw length, and that every CSS
  file stays within the Safari 16 baseline.
- `ipc/mock.ts` replaces the core in unit tests, `e2e/core-mock.ts` in the browser. The window's Content Security
  Policy (`app/tauri/tauri.conf.json`) allows no remote origin; `vite preview` serves the built page with the same
  policy, so a breach fails the e2e tests.
