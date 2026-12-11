# 028 — Servers: FTP, SFTP, SMB and WebDAV

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, system, macos, remote,
store, operations, testing, sandbox, e2e, app, ui, deny, scripts, docs

Split from plan [022](../022-volumes/readme.md) on 2026-12-11 (the user's decision), which keeps the volumes.

## Goal

The servers the user sets up become zones of the panels when they are connected — FTP and FTPS first, then SFTP, with
SMB and WebDAV mounted by macOS as volumes of plan 022. Passwords live only in the macOS Keychain; the app goes to the
network only for a connection the user saved and opened. The design: [`00-design.md`](./00-design.md).

## Plans

1. **Secrets**: the `Secrets` port over the macOS Keychain, the fakes, the no-plain-text test.
2. **The remote seam**: the crate `commander-remote`, the network guard, saved connections, connect and disconnect,
   the remote zone, host trust.
3. **FTP and FTPS**: listing, passive and active modes, ports, encryption, client certificates.
4. **Transfers**: copy, move, rename, new folder and delete on a server through the operations; resume; the queue of
   plan 020.
5. **SFTP**: the user's SSH agent and keys, known hosts.
6. **SMB and WebDAV through macOS's mount**: a saved connection mounted as a volume, unmounted on disconnect.
7. **Remote folders compared and synchronised** with plan 017 on remote sources; remote permissions with plan 018.

## Acceptance

- A saved FTPS, plain FTP (with its warning) and SFTP connection lists, copies both ways, resumes an interrupted
  transfer and ends a lost connection in a defined state, against the test servers and by hand against a real server.
- A server that stops answering is reported within seconds, the window stays responsive and the last listing stays
  shown, marked as not current.
- No secret written in a test is found in any file the app wrote, in a log or in an IPC message to the web view.
- No network crate outside `commander-remote`; the guard fails a build that adds one elsewhere.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
