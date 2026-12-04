# Secure storage for passwords

**Since:** 2026-12-04

## Problem

Connections need secrets — an FTP server's password, later a key's passphrase or a token — and the user wants a
protected storage for them, so a password is never kept in plain text (the user, 2026-12-04).

## Direction

- **The macOS Keychain** holds every secret: each saved under the app's own service name and the connection's id,
  readable only by the signed app, protected by the system (and by Touch ID or the login password when the user asks).
  Nothing to build in cryptography of our own.
- **Only one crate touches it**: a `Secrets` port in the core (`save`, `read`, `forget`) implemented in
  `commander-system` over the Keychain; the settings and the store keep only the connection's id, never the secret; a
  fake in `commander-testing` for the tests.
- **Never in plain text anywhere**: not in `settings.json`, not in a log or the development run's log, not in an
  error's text, not across the IPC to the web view (the UI sends the password once when the user types it; the core
  stores it and never sends it back); a test checks that no file the app writes holds a secret written in a test.
- **The user decides**: save the password or ask each time; a list of saved connections with "forget the password".
- Development builds and the sandbox (plan [004](../plans/004-sandbox/readme.md)) use their own service name, so they
  never read the release's secrets.
- Open: a master password of the app's own on top of the Keychain (likely not needed); keys for SFTP (the user's own
  SSH agent, or keys stored here).
