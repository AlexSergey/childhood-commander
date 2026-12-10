# 022 — Connections: volumes and servers

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, engine, system, macos, remote,
store, operations, testing, sandbox, e2e, app, ui, deny, scripts, docs

## Goal

Every place the user's files live in becomes a zone of the panels when it is connected: the mounted volumes with
their labels, kinds, space and eject, and the servers the user sets up — FTP and FTPS first, then SFTP, with SMB and
WebDAV mounted by macOS. Passwords live only in the macOS Keychain; the app goes to the network only for a connection
the user saved and opened. The design: [`00-design.md`](./00-design.md).

## Plans

1. **Volumes**: kinds, read-only volumes, the space macOS calls available, a slow volume that delays no listing, eject.
2. **Secrets**: the `Secrets` port over the macOS Keychain, the fakes, the no-plain-text test.
3. **The remote seam**: the crate `commander-remote`, the network guard, saved connections, connect and disconnect,
   the remote zone, host trust.
4. **FTP and FTPS**: listing, passive and active modes, ports, encryption, client certificates.
5. **Transfers**: copy, move, rename, new folder and delete on a server through the operations; resume; the queue of
   plan 020.
6. **SFTP**: the user's SSH agent and keys, known hosts.
7. **SMB and WebDAV through macOS's mount**: a saved connection mounted as a volume, unmounted on disconnect.
8. **Remote folders compared and synchronised** with plan 017 on remote sources; remote permissions with plan 018.

## Acceptance

- A USB drive, a memory card and an external disk appear with their name, kind and space, and eject from their tab;
  an eject that is blocked says why.
- A saved FTPS, plain FTP (with its warning) and SFTP connection lists, copies both ways, resumes an interrupted
  transfer and ends a lost connection in a defined state, against the test servers and by hand against a real server.
- A server or network volume that stops answering is reported within seconds, the window stays responsive and the
  last listing stays shown, marked as not current.
- No secret written in a test is found in any file the app wrote, in a log or in an IPC message to the web view.
- No network crate outside `commander-remote`; the guard fails a build that adds one elsewhere.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
