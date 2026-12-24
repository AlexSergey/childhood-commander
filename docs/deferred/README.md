# Deferred

Agreed work postponed to a known stage. Unlike [`../ideas/`](../ideas/README.md), deferred work is decided: it waits
for its turn. Before starting a new stage (a plan, a release), check whether a row here is due and remind the user.

## Format

One file per item, `<topic>.md`: what is postponed, who agreed and when, the stage it is due at, and what doing it
needs. When it is done, its row and file are removed in the same change.

```markdown
# <Item>

**Agreed:** YYYY-MM-DD, by the user (<where>) · **Due at:** <stage>

## What is postponed

## Why

## What doing it needs
```

## Items

| Item                                                                                               | Agreed     | Due at                                                  | What                                                                                          |
| -------------------------------------------------------------------------------------------------- | ---------- | ------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| [Release workflow](./release-workflow.md)                                                          | 2026-12-04 | when the first release is prepared                      | a release document and a tag-triggered workflow that drafts a release for a person to publish |
| [Signing, notarization and the disk image](./signing-and-notarization.md)                          | 2026-12-04 | when the first release is prepared                      | Developer ID, hardened runtime, notarization, universal build, disk image, bundle check       |
| [Licence notices shipped with the app](./licence-notices.md)                                       | 2026-12-04 | when the first release is prepared                      | cargo-about and the npm notices, shown in the app; `check:notices`                            |
| [Version check across manifests](./version-check.md)                                               | 2026-12-04 | when the first release is prepared                      | one version in every manifest, checked and written together                                   |
| [Report a problem](./report-a-problem.md) | 2026-12-10 | when the first release is prepared | an issue filled in with versions, settings and a log, private names taken out, sent by the user |
| [Finder's services in the context menu](./context-menu-services.md) | 2026-12-10 | plan 019 | the system's services for the items under the cursor or selected, through a responder in `ffi` |
| [A drop on a button, an app's icon on a button](./button-bar-drop-and-app-icons.md) | 2026-12-10 | plan 019 | files dropped on a button run its user command (`DroppedPaths`); a button with an application's icon |
| [Quit while an operation runs](./quit-while-an-operation-runs.md) | 2026-12-10 | when the first release is prepared | F10 and `⌘Q` while an operation runs neither warn nor refuse; the shutdown cancels the operation |
| [One plan for the disk's executor and the zones' one](./one-plan-for-both-executors.md) | 2026-12-13 | when one of the two plans is changed next, or with plan 028 | the planning of a copy exists twice; the parity table keeps the two alike |
| [A bound on the events an idle agent's session holds](./agent-session-event-queue-bound.md) | 2026-12-16 | when an agent's session is next changed | an idle session's channel grows with the user's events; dropping events breaks the player's state, so it needs a bounded subscription and a resync |
| [The debug journal's cost measured again on a quiet Mac](./journal-cost-on-a-quiet-mac.md) | 2026-12-16 | the next measurement of the copy, or before the first release | the journal-off cost (-2.4 % best, +1.6 % median) was taken on a loaded Mac |
| [Remote images on request](./remote-images.md) | 2026-12-22 | plan 028 | a button that loads the images on the web of the document or the page shown, asked each time, never remembered, never a style sheet |
| [The quick view rests under the open viewer](./quick-view-rests-under-the-viewer.md) | 2026-12-23 | when the quick view or the walk through the pictures is next changed | today each step reads and decodes the same picture twice, once unseen |
| [The viewer tested with more contrast and less motion](./viewer-contrast-and-motion-tests.md) | 2026-12-23 | when the viewer's browser tests are next changed, or before the first release | Playwright with both media features; the theme's tokens hold them today |
| [README generator and its check](./readme-generator.md)                                            | 2026-12-04 | when needed                                             | generated parts of the README and a link check; `check:readme`                                |
| [UI component gallery and visual stories](./ui-gallery.md)                                         | 2026-12-04 | when needed                                             | a development-only gallery of the components' states, checked for look and accessibility      |
| [Text check and writing guide](./text-check-and-writing-guide.md)                                  | 2026-12-04 | when needed                                             | `docs/writing.md` and `check:texts` for every text the app shows                              |
| [Build flags](./build-flags.md)                                                                    | 2026-12-04 | when needed                                             | a flags file read at build time; `check:flags`                                                |
| [Development run record](./dev-run-record.md)                                                      | 2026-12-04 | when needed                                             | the commands, answers and events of a development run, and a script that reads a run back     |
| [Website and Homebrew tap](./website-and-homebrew.md)                                              | 2026-12-04 | when needed                                             | a static website and a Homebrew cask, both after the first release                            |
