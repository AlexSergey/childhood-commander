# Files dropped on a button, and an application's icon on a button

**Agreed:** 2026-12-10, an agent's call of plan [021](../plans/021-commands/00-design.md) (call 14), on the user's
instruction "take the recommended decisions" · **Due at:** plan
[019](../plans/019-clipboard-and-macos-integration/readme.md) (clipboard and macOS integration)

## What is postponed

- **A drop on a button**: files dragged onto a button of the button bar run its user command with them as the
  `DroppedPaths` placeholder; a button of an action takes no drop and says so.
- **The `DroppedPaths` placeholder** of user commands.
- **`ButtonIcon::AppIcon(AbsolutePath)`**: a button showing an application's icon. Plan 021 gives a button a label
  and one of a closed set of the kit's symbols.

## Why

No file drop exists yet: plan 019 brings the drop and checks its paths as a paste's. An application's icon needs the
system's icon of a file (`NSWorkspace`) turned into an image the web view can draw, which is plan 019's macOS
integration too.

## What doing it needs

1. The drop of plan 019 on the button bar's buttons; the dropped paths checked as a paste's and passed as
   `Placeholder::DroppedPaths` (one argument each).
2. A refusal, in the core's words, for a drop on a button of an action or of the user menu.
3. `ButtonIcon::AppIcon` with the icon read by `commander-macos` and cached; every kit draws it.
4. Cases in `fixtures/sandboxes/commands.toml` and an e2e drop on a button.
