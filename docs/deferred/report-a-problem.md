# Report a problem

**Agreed:** 2026-12-10, by the user (a look at the ideas of other file managers) · **Due at:** when the first release
is prepared

## What is postponed

A "Report a problem" action in the settings: it opens a new issue in the project's GitHub repository in the browser,
filled in with the app's and macOS's versions, the main settings and the latest lines of the app's log, with the
user's name, the Mac's name, server names and file and folder names taken out. The user reads and edits the text and
sends it; the app sends nothing itself.

## Why

A useful report needs the versions and the log, and most people do not know where to find them; taking the private
parts out by rule keeps the report inside the [privacy](../restrictions/privacy.md) restrictions.

## What doing it needs

1. An app log a release build writes (today only a debug build's dry-run log exists), with a size limit.
2. A redaction step in the core, with tests that no home path, user name, host name or file name survives it.
3. The issue text built by the core and opened through the browser by the shell; nothing goes to the network from
   the app.
4. A row on the settings screen and a section in the privacy restrictions.
