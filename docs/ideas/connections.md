# Connecting places: drives, cards, servers

**Since:** 2026-12-04

## Problem

The user wants every place files live in to become a zone of the panels when it is connected: a USB flash drive, a
memory card, an external disk, an FTP server, and more of the kind (the user, 2026-12-04). Each appears as a tab at the
top of the panels, with its free space, and works like a folder.

## Direction

- **One seam for all**: each kind is a `FolderSource` and a zone (plan
  [002](../plans/002-base-architecture/00-design.md), "Zones"); the panels, the operations, the dialogs and the themes
  do not change per kind.
- **Local volumes** (flash drives, memory cards, external disks): the mounted volumes appear by themselves (plan
  [003](../plans/003-base-ui/readme.md) lists them); this idea adds what goes with them: eject from the zone's tab (and
  what blocks an eject: a file open, an operation running), a drive formatted for another system shown read only when
  macOS mounts it so, the free space refreshed while copying.
- **Servers**: FTP first, then the kinds worth adding — SFTP, FTPS, WebDAV, SMB shares — each one more source. A
  connection is set up once by the user (host, port, user name, the folder to open), saved with its password in the
  [secure storage](./secure-storage.md), and appears as a zone when it is connected; a list of saved connections to
  connect from.
- **The network rule** ([`../restrictions/privacy.md`](../restrictions/privacy.md), the user's decision of
  2026-12-04): the app goes to the network only for a place the user set up, never on its own. The first server's
  plan replaces today's ban of the network crates with a guard that allows them only in the crate of the remote
  sources.
- **Slow and unreliable places**: listings streamed and cancellable, a lost connection ends its operations in a
  defined state and offers to reconnect; what a server cannot do (rename, keep dates) follows the source's
  capabilities.
- **Phones** are their own idea: [Android phones as folders](./android-devices.md).
- Open: which server kinds after FTP; plain FTP sends the password unencrypted — allowed with a warning, or FTPS and
  SFTP only; cloud storages later by the same seam.
