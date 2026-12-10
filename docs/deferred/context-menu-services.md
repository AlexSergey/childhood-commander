# Finder's services in the context menu

**Agreed:** 2026-12-10, an agent's call of plan [021](../plans/021-commands/00-design.md) (call 15), on the user's
instruction "take the recommended decisions" · **Due at:** plan
[019](../plans/019-clipboard-and-macos-integration/readme.md) (clipboard and macOS integration)

## What is postponed

The Services submenu of the right-click menu for the items under the cursor or selected: the system's services that
take files (compress, share, open in another app), offered the items' file URLs. Plan 021 builds the context menu
from the modules' commands without it; the app menu's own Services item (for selected text) is there from plan 021.

## Why

The services system asks the window's responder chain for a requestor that can write the selection to a pasteboard.
The web view knows only its text, so the app needs a responder of its own in `commander-macos`'s `ffi`
(`validRequestorForSendType:returnType:` and `writeSelectionToPasteboard:types:`), a class defined through `objc2`.
Plan 019 brings the pasteboard of files (Cut, Copy, Paste, Share, Open with…), which is the same work.

## What doing it needs

1. A responder in `commander-macos`'s `ffi` that offers the file URLs of the items the engine names, inserted into
   the window's responder chain, each `unsafe` operation in its own block with its `// SAFETY:` comment.
2. A `Services` system item of the context menu (`SystemItem::Services` in a popup), the items given by the engine
   from the panel's selection or cursor, checked by `check_listed`'s rule.
3. Its tests: the URLs offered are exactly the listed items; nothing is offered for the parent row.
