# 028 — Servers: FTP, SFTP, SMB and WebDAV: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, system, macos, remote,
store, operations, testing, sandbox, e2e, app, ui, deny, scripts, docs

Split from plan [022](../022-volumes/00-design.md) on 2026-12-11 (the user's decision): the volumes stay there, the
servers, the secrets and the network are here. Its decisions below are those of plan 022, dated as they were taken.

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits; secondary
things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user, 2026-12-07).

It takes up two ideas of 2026-12-04, carried here whole: **connecting places** — every place files live in becomes a
zone when it is connected, "a USB flash drive, a memory card, an external disk, an FTP server, and more of the kind"
(the user, 2026-12-04; the disks are plan 022's); and **secure storage** — connections need secrets, and the user
wants a protected storage for them, so a password is never kept in plain text (the user, 2026-12-04).

## Goals

1. **Servers as zones**: FTP and FTPS first, then SFTP; SMB shares and WebDAV through macOS's own mount. A connection is
   set up once (kind, host, port, user name, the folder to open, its options), kept in a list of saved connections, and
   becomes a zone while it is connected.
2. **Passwords only in the macOS Keychain**, never in plain text anywhere ([privacy](../../restrictions/privacy.md)).
3. **Transfers through the operations**: upload, download, rename, new folder and delete on a server are plan
   [005](../005-first-operations/readme.md)'s operations with plan [006](../006-dialogs/readme.md)'s dialogs, with
   progress, resume and plan [020](../020-background-operations/readme.md)'s queue.
4. **Slow and unreliable places handled**: listings streamed and cancellable, a lost connection ends its operations in
   a defined state and offers to reconnect, what a server cannot do follows the source's capabilities. A server that
   does not answer is reported within seconds, never freezes the panel or the window, and its last listing is still
   shown, marked as not current (plan 022's mark), until it answers again.
5. **The network only for a connection the user saved and opened**: the bans of `deny.toml` become a guard that allows
   the network crates in one crate.

## Non-goals

- Volumes, eject and the available space: plan [022](../022-volumes/readme.md). Android phones: plan
  [023](../023-android-devices/readme.md), by the same seam.
- The queue and background work themselves (plan [020](../020-background-operations/readme.md)), the comparison and
  synchronisation logic (plan [017](../017-compare-sync-and-file-tools/readme.md)), the properties dialog (plan
  [018](../018-properties-and-columns/readme.md)), archives on a server (plan [016](../016-archives/readme.md)).
- FTP proxies and server-to-server transfer without the Mac (idea
  [proxies and transfers](../../ideas/server-proxies-and-transfers.md)), cloud services through their own APIs (idea
  [cloud storage](../../ideas/cloud-services.md)).

## Design

### Secrets (`commander-core`, `commander-system`)

- A port `Secrets { save(&ConnectionId, &Secret), read(&ConnectionId) -> Option<Secret>, forget(&ConnectionId) }`.
  `Secret` is zeroed on drop, its `Debug` prints `[secret]`, it has no `Serialize`, so it cannot reach a log, an event or
  a file by accident.
- `KeychainSecrets` (`commander-system`, the `security-framework` crate) saves a generic password under the app's
  service name and the connection's id, readable only by the signed app; a connection may ask for Touch ID or the login
  password before each use (the Keychain's user-presence access control). No cryptography of our own; no master
  password of the app's own.
- A release build uses the app's identifier as the service, a development build `<identifier>.dev`, so it never reads
  the release's secrets; a sandbox (plan [004](../004-sandbox/readme.md)) uses `MemorySecrets`, forgotten at quit, so it
  never writes the Keychain. `FakeSecrets` in `commander-testing`.
- The password crosses the IPC once, from the UI to the core (`connect { connection, password, save }`); no command
  answers it and no event carries it. The settings, `connections.json` and the logs hold only the connection's id.
- The user decides per connection: save the password or ask each time; the list of saved connections offers "forget
  the password". Plan [016](../016-archives/readme.md)'s archive passwords may use the same port.

### The remote seam (`commander-remote`, new)

- **One crate holds the network**: `crates/remote`, may depend on core; the crate table and `scripts/check-crate-deps.ts`
  get its row. The bans of `deny.toml` stay for every crate but it: each network crate is allowed only with its parent
  in `wrappers`, and the crate guard fails a network crate reached from any other crate of the workspace.
- **Saved connections**: `Connection { id, name, kind, host, port, user, folder, mode, encryption, ask_password,
  trust }` (`kind`: `Ftp`, `Ftps`, `Sftp`, `Smb`, `WebDav`; `mode`: passive, or active with its port range) in
  `connections.json` of the data folder (`commander-store`, the same versioned, atomic, migrated format as
  `settings.json`). Commands: `list_connections`, `save_connection`, `remove_connection` (asks, as it is a deletion of a
  saved entry, never of a file), `connect`, `disconnect`, `forget_password`.
- **A connected server is a zone** of `ZoneKind::Remote`, its `ZoneKey` the connection's id after a prefix, its root
  `/`, no space unless the server reports it. `JoinedZones` (`crates/core/src/joined_zones.rs`, built by plan 023,
  composed by the app), which joins `LocalZones` and the phones, gains the remote zones as one more part. Their keys
  take a prefix of their own before the connection's id, as a phone's starts with `phone:` and a disk's key is its path:
  a key belongs to the first part that lists it, so no two parts may share one.
- **Never in the background**: a connection opens on the user's `connect` and closes on `disconnect`, on quit, or when
  no panel shows the zone and no operation uses it. No keep-alive; a dropped connection is reopened once, on the user's
  next action, with the saved password or by asking.
- **Trust**: an FTPS certificate is checked against the macOS trust store (`rustls` with `ring` and
  `rustls-platform-verifier`); a certificate that fails, or an SFTP host key never seen, is a question of plan 006 with
  its fingerprint (trust once, always, or cancel); a trusted fingerprint is kept in the connection; a changed one is
  refused with a warning and only a new explicit trust accepts it.
- **Sources and writers**: each connection gives a `FolderSource` (listings streamed in pages, cancellable) and
  implements the `ZoneFiles` port (`crates/core/src/zone_files.rs`: `look`, `children`, `open`, `write_new`, `rename`,
  `make_folder`, `remove`, `set_permissions` and the rest) that plan 023 built for the phones and the `ZoneExecutor`
  (`crates/operations/src/zones.rs`) drives. The single deletion point calls `ZoneFiles::remove`, so nothing else
  deletes on a server either.

### FTP and FTPS

- Our own client over `std::net` and `rustls`, blocking on worker threads like the rest of the core: `MLSD` with a
  parser of `LIST` as fallback, `REST` and `APPE` for resume, `SITE CHMOD` for permissions, UTF-8 names (`OPTS UTF8 ON`).
- Passive mode by default (`EPSV`, then `PASV`), active mode as an option with its port range; the control port in the
  connection.
- **Encryption**: explicit FTPS (`AUTH TLS`) is the default; implicit FTPS is a kind; plain FTP is the user's explicit
  choice, warned in the form ("the password and the files travel unencrypted") and marked with an open lock on the
  zone's tab. FTPS never falls back to plain on its own. A client certificate is a Keychain identity the user picks.
- **Capabilities** from `FEAT`: rename, partial writes, permissions; dates are kept only with `MFMT`; the modified time
  carries its precision (a minute for `LIST`), which plan 017 uses as its tolerance.

### Transfers

- A copy or a move between zones is plan 005's operation: planned, confirmed, executed by `commander-operations`
  through `ZoneFiles`, progress per item and byte. A download writes to a temporary name and renames it into place; an
  upload does so when the server can rename, else writes the real name and reports a cancelled one as incomplete.
- **Resume**: an interrupted transfer keeps its temporary file; retrying the same operation continues from its size
  (`REST`, an SFTP offset) when the source's size and date are unchanged, else starts again.
- **Between two servers** the bytes stream through the Mac, no file kept on the disk.
- **Delete on a server**: there is no Trash, so a delete to the Trash is refused with that reason and the user may
  choose the permanent delete with its own confirmation ([deletion safety](../../restrictions/deletion-safety.md)).
- Background transfers and the queue are plan 020's, used as they are.

### SFTP, SMB and WebDAV

- **SFTP** with `russh` and `russh-sftp` (their async runtime confined to `commander-remote`): the user's SSH agent
  first, then a key file the user picks, its passphrase in the Keychain; host keys from the user's `known_hosts` read
  only, plus the app's own trusted keys.
- **SMB and WebDAV** are mounted by macOS (NetFS, through `commander-macos`) with the Keychain password: the share
  becomes a volume zone of plan 022's kind `Network`, unmounted on disconnect. No SMB or WebDAV protocol of our own.

### What plan 022 built for it

- **A share is a zone of `VolumeKind::Network`** as soon as macOS mounts it (`LocalZones` over `MacDisks`,
  `crates/system/src/local_zones.rs`, `crates/macos/src/disks.rs`): its tab, its kind's icon, its space read on a thread
  of its own; its source of the mount table, which names the user, is never kept. Its act is `Eject`, which unmounts it
  (`ZoneAct`, `crates/core/src/disks.rs`): the disconnect of a mounted share is `Zones::act` with it, through
  `act_on_zone` and its refusals (`zone-in-use`, `disk-busy`), as built in `crates/engine/src/zone_acts.rs`.
- **A share that does not answer**: its listings run on a thread of their own and are refused after 5 s without an
  entry (`LimitedSource`, `crates/system/src/slow_source.rs`); the zone is then `ZoneState::NotAnswering`, an operation
  that names it is refused, and a panel on it keeps its rows marked `PanelView.stale`. The last listing of each network
  zone is kept in memory (`State.last_listings`, `crates/engine/src/last_listing.rs`) and shown for a zone opened anew
  that does not answer. A server of this plan's own (FTP, SFTP) takes the same state, the same mark and the same last
  listing through its `FolderSource`; what it needs is a `Zones` part that answers `NotAnswering` by its own limit.
- **Not built**: copies to a share go by the exclusive rename and the swap as on any disk; whether a share has them is
  measured in plan 022's step 06/03 ([a known
  issue](../../known-issues/operations-nothing-is-copied-to-network-disks.md)).
  A run inside the system on a share that died is not cancelled before macOS gives up ([another
  one](../../known-issues/operations-run-hangs-on-a-dead-network-disk.md)).

### Compare and sync, permissions

Plan 017's comparison and synchronisation read through `FolderSource` and write through the operations, so they work
on a remote zone unchanged; this plan adds the remote cases and the time tolerance. Plan 018's permissions dialog
writes through `ZoneFiles::set_permissions` when the source has the capability.

### Testing

- Negatives first: a refused password, a certificate that fails, a changed host key, a connection dropped mid-listing
  and mid-transfer, a server without `REST`, a full disk, a secret searched for in every file, log and IPC message a
  test produced.
- The test servers: a scripted FTP/FTPS server of our own in `commander-testing` and an in-process SFTP server on
  `russh`, both on loopback, both able to fail on cue. A debug build's reach admits a remote write only to a connection
  on loopback: one more `ZoneRule` of the `ZoneReach` (`crates/operations/src/zone_reach.rs`), which plan 023 built and
  the app chooses by its mode, so the sandbox's case file `fixtures/sandboxes/connections.toml` runs against them.
- e2e: the connection form, the trust question, the lock mark, keyboard only. A run by hand against a real FTPS and
  SFTP server before the plan is done.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-07 (the recommended ones, on the user's instruction "take the recommended decisions"):

1. **Server kinds**: FTP and FTPS first, then SFTP; SMB and WebDAV through macOS's own mount, not protocols of our own.
2. **Plain FTP is allowed** as the user's explicit choice, with a warning in the form and an open lock on the tab;
   explicit FTPS is the default and never falls back on its own.
3. **The macOS Keychain** holds every secret; no master password of the app's own.
4. **SFTP keys**: the user's SSH agent first, then a key file the user picks, its passphrase in the Keychain.
5. **No background connection**: no keep-alive; a connection closes when nothing shows or uses it.
6. **A server has no Trash**: a delete there is the permanent one, chosen and confirmed as such.
7. **Cloud storage** comes later by the same seam, as an idea of its own.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

8. **An unreachable place fails fast** and shows its last known listing, marked, rather than waiting on the network.

The user's decisions of 2026-12-11:

9. **Split from plan 022**: the servers are this plan, a draft not yet ordered.

## Agent's calls (to check)

1. One new crate `commander-remote` for every protocol, rather than a crate per protocol.
2. `rustls` with `ring` and the macOS trust store, not the system's deprecated TLS calls.
3. Our own FTP client (a small, well-specified protocol) rather than an FTP crate, for control of errors and resume.
4. `ZoneFiles` as the one write port for servers and phones, built by plan 023.
5. Test servers on loopback count as no network for the testing rules: nothing leaves the Mac.
6. The last listing of an unreachable server is kept in memory for the session only, never written to disk, and is
   read only while it is marked (plan 022's mark).
