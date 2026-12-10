# 022 — Connections: volumes and servers: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, system, macos, remote,
store, operations, testing, sandbox, e2e, app, ui, deny, scripts, docs

## Intent

The user's task (translated): "Look at the catalogue of the classic two-panel file manager's features: update the
draft plans that exist (for example the operations) and draft plans for all these things, merging what fits; secondary
things go to the ideas." (the user, 2026-12-07). Then: "take the recommended decisions" (the user, 2026-12-07).

It takes up two ideas of 2026-12-04, carried here whole and deleted: **connecting places** — every place files live in
becomes a zone when it is connected, "a USB flash drive, a memory card, an external disk, an FTP server, and more of
the kind", each a tab at the top of the panels with its free space, working like a folder (the user, 2026-12-04); and
**secure storage** — connections need secrets, and the user wants a protected storage for them, so a password is never
kept in plain text (the user, 2026-12-04).

## Goals

1. **Volumes as first-class zones**: the label, the kind (external, removable — a USB drive, a memory card —, network,
   disk image), read only when macOS mounts it so (a drive formatted for another system), the space macOS calls
   available, refreshed while a copy runs; eject from the zone's tab and from its right-click menu, saying what
   blocks it; a partition of a connected disk that is not mounted is shown and mounted on request (the user,
   2026-12-08).
2. **Servers as zones**: FTP and FTPS first, then SFTP; SMB shares and WebDAV through macOS's own mount. A connection is
   set up once (kind, host, port, user name, the folder to open, its options), kept in a list of saved connections, and
   becomes a zone while it is connected.
3. **Passwords only in the macOS Keychain**, never in plain text anywhere ([privacy](../../restrictions/privacy.md)).
4. **Transfers through the operations**: upload, download, rename, new folder and delete on a server are plan
   [005](../005-first-operations/readme.md)'s operations with plan [006](../006-dialogs/readme.md)'s dialogs, with
   progress, resume and plan [020](../020-background-operations/readme.md)'s queue.
5. **Slow and unreliable places handled**: listings streamed and cancellable, a lost connection ends its operations in
   a defined state and offers to reconnect, what a server cannot do follows the source's capabilities. A server or a
   network volume that does not answer is reported within seconds, never freezes the panel or the window, and its
   last listing is still shown, marked as not current, until it answers again.
6. **The network only for a connection the user saved and opened**: the bans of `deny.toml` become a guard that allows
   the network crates in one crate.

## Non-goals

- Android phones: plan [023](../023-android-devices/readme.md), by the same seam.
- The queue and background work themselves (plan [020](../020-background-operations/readme.md)), the comparison and
  synchronisation logic (plan [017](../017-compare-sync-and-file-tools/readme.md)), the properties dialog (plan
  [018](../018-properties-and-columns/readme.md)), archives on a server (plan [016](../016-archives/readme.md)).
- FTP proxies and server-to-server transfer without the Mac (idea
  [proxies and transfers](../../ideas/server-proxies-and-transfers.md)), cloud services through their own APIs (idea
  [cloud storage](../../ideas/cloud-services.md)).

## Design

### Volumes (`commander-system`, `commander-macos`)

- `ZoneKind::Volume` carries `VolumeKind { External, Removable, Network, DiskImage }` and `read_only: bool`, read from
  the mount's flags and the disk's description (DiskArbitration, through the `ffi` of `commander-macos`). A read-only
  volume's source lacks the new `Capability::Write`, so the operations refuse a write before planning it.
- **Space**: the zone shows the capacity macOS calls available ("available for important usage", through
  `commander-macos`), `statfs` when that call fails; a copy's plan checks the same figure. This closes the known issue
  [purgeable space](../../known-issues/system-free-space-purgeable.md). During an operation the engine reads the
  destination's space again at most once a second.
- **A slow volume delays nothing**: a finished listing is sent before the zones are read again, and each volume's space
  is read on a worker with a time limit (2 s); a volume that does not answer keeps its last space. This closes the known
  issue [a slow volume delays listings](../../known-issues/engine-zones-list-delays-listings.md), which network mounts
  make real.
- **Eject** (`eject_zone { zone }`, ⌘E, a button on the tab, the zone tab's right-click menu of plan
  [021](../021-commands/00-design.md)): refused while an operation uses the zone (its text names
  it); otherwise DiskArbitration unmounts then ejects, and a dissent (a file open by another app) is shown in the
  system's words. Eject is not destructive and asks nothing; the panels on the zone move home as today.
- **Unmount and mount** (the user, 2026-12-08): the zone tab's right-click menu also offers Unmount (the volume
  unmounted, the disk left attached, so its other partitions stay) and, for a partition DiskArbitration lists as not
  mounted, Mount; such a partition is shown greyed in the zones until it is mounted. Both go through DiskArbitration,
  refused while an operation uses the volume, and ask nothing.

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
- **A connected server is a zone** of `ZoneKind::Remote`, its `ZoneKey` the connection's id, its root `/`, no space
  unless the server reports it. A composite `Zones` in the engine joins `LocalZones`, the remote zones and plan 023's
  phones.
- **Never in the background**: a connection opens on the user's `connect` and closes on `disconnect`, on quit, or when
  no panel shows the zone and no operation uses it. No keep-alive; a dropped connection is reopened once, on the user's
  next action, with the saved password or by asking.
- **Trust**: an FTPS certificate is checked against the macOS trust store (`rustls` with `ring` and
  `rustls-platform-verifier`); a certificate that fails, or an SFTP host key never seen, is a question of plan 006 with
  its fingerprint (trust once, always, or cancel); a trusted fingerprint is kept in the connection; a changed one is
  refused with a warning and only a new explicit trust accepts it.
- **Sources and writers**: each connection gives a `FolderSource` (listings streamed in pages, cancellable) and a
  `ZoneFiles` port (`read`, `write_new`, `rename`, `make_folder`, `remove`, `set_permissions`) that
  `commander-operations` drives; plan 023's phones implement the same port, and whichever plan is built first adds it.
  The single deletion point calls `ZoneFiles::remove`, so nothing else deletes on a server either.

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
  becomes a volume zone of kind `Network`, unmounted on disconnect. No SMB or WebDAV protocol of our own.

### Compare and sync, permissions

Plan 017's comparison and synchronisation read through `FolderSource` and write through the operations, so they work
on a remote zone unchanged; this plan adds the remote cases and the time tolerance. Plan 018's permissions dialog
writes through `ZoneFiles::set_permissions` when the source has the capability.

### Testing

- Negatives first: a refused password, a certificate that fails, a changed host key, a connection dropped mid-listing
  and mid-transfer, a server without `REST`, a full disk, a read-only volume, an eject while copying, a secret searched
  for in every file, log and IPC message a test produced.
- The test servers: a scripted FTP/FTPS server of our own in `commander-testing` and an in-process SFTP server on
  `russh`, both on loopback, both able to fail on cue. A debug build's reach admits a remote write only to a connection
  on loopback, so the sandbox's case file `fixtures/sandboxes/connections.toml` runs against them.
- e2e: the connection form, the trust question, the lock mark, eject, keyboard only. A run by hand against a real FTPS
  and SFTP server and a USB drive before the plan is done.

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
6. **The space shown is macOS's available capacity**, `statfs` as the fallback; both known issues on space close here.
7. **A server has no Trash**: a delete there is the permanent one, chosen and confirmed as such.
8. **Cloud storage** comes later by the same seam, as an idea of its own.

The user's choices of 2026-12-10, from a look at the ideas of other file managers:

9. **An unreachable place fails fast** and shows its last known listing, marked, rather than waiting on the network.

## Agent's calls (to check)

1. One new crate `commander-remote` for every protocol, rather than a crate per protocol.
2. `rustls` with `ring` and the macOS trust store, not the system's deprecated TLS calls.
3. Our own FTP client (a small, well-specified protocol) rather than an FTP crate, for control of errors and resume.
4. `ZoneFiles` as the one write port for servers and phones, added by whichever of 022 and 023 comes first.
5. Test servers on loopback count as no network for the testing rules: nothing leaves the Mac.
6. Eject asks nothing; ⌘E as in Finder.
7. The space during an operation is read at most once a second; the slow-volume limit is 2 s.
8. Unmount and Mount sit beside Eject in the zone tab's right-click menu; an unmounted partition is shown greyed, not
   hidden.
9. The last listing of an unreachable place is kept in memory for the session only, never written to disk, and is
   read only while it is marked.
