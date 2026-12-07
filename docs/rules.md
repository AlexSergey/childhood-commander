# Rules — read before implementing any task

Every plan, design and change in this repository is checked against these rules before it is built. They follow from
[`goal.md`](./goal.md).

The rules below were carried over from the reference project's setup with plan
[001](./plans/001-repository-setup/readme.md) and fitted to a file manager; each is to be confirmed by the user, and the
product rules will grow with the first product plans.

## 1. The user's files come first

The product copies, moves, renames and deletes files on a real person's disk. Losing or overwriting a file the user
did not mean to touch is far worse than an extra confirmation. When in doubt, the app asks or does nothing.

## 2. Nothing destructive without the user's explicit action

A delete, an overwrite or a replacement happens only on the user's explicit action on exactly the items shown, with a
confirmation that names them. No background, scheduled or "smart" destructive work. Trash by default; a permanent
delete is a separate, explicit choice. Details: [`restrictions/deletion-safety.md`](./restrictions/deletion-safety.md).

## 3. Fast by design

Listing a folder, copying, moving and searching never block the interface; long operations stream their progress and
can be cancelled. A change that can move a measured number (time, memory) measures before and after and writes the
result in its plan.

## 4. No hardcoding of one machine

Nothing depends on the author's Mac: paths, the home folder and the system's places are injected, and every behaviour
is tested on fixture trees in temporary folders, never on the real home folder.

## 5. Private by default

The app never goes to the network on its own: no telemetry, no crash upload, no update check; it connects only to a
place the user set up, such as an FTP server (the user, 2026-12-04). Settings and history stay on the Mac. Details:
[`restrictions/privacy.md`](./restrictions/privacy.md).

## 6. Tested to the bar

Coverage is at least 90 % of lines in the Rust crates and in the UI. Negative tests come before positive ones. Every
module and every feature of the core with behaviour a person can try ships its case file,
`fixtures/sandboxes/<feature>.toml`, negatives first, with its golden report; a registered module without one fails the
sandboxes' test. Details: [`testing.md`](./testing.md).

## 7. Third-party code in the app only under permissive licences

MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, Unlicense, CC0-1.0. Anything else is asked about
before it is added. Development tools that never ship in the app may be under any open-source licence. Details:
[`restrictions/dependencies.md`](./restrictions/dependencies.md).

## 8. Nothing happens without the user

The app starts no work on its own: no background jobs, no launch agent, no login item. Every operation begins with the
user's action.
