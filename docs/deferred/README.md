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
| [Exact names for entries whose name is not valid UTF-8](./non-utf8-names.md)                       | 2026-12-04 | plan 005, before real operations are wired              | the fix of the known issue: an exact OS name or a refused entry                               |
| [Showing an operation's outcome in the UI](./operation-outcome-in-ui.md)                           | 2026-12-04 | plan 005, before the first module requests an operation | draw the last operation's outcome (`lastOutcome`) in every kit                                |
| [A test that ties the UI's command arguments to the Rust parameters](./ipc-argument-names-test.md) | 2026-12-04 | before the first command parameter of two words         | the UI's argument names checked against `commands.rs`                                         |
| [Release workflow](./release-workflow.md)                                                          | 2026-12-04 | when the first release is prepared                      | a release document and a tag-triggered workflow that drafts a release for a person to publish |
| [Signing, notarization and the disk image](./signing-and-notarization.md)                          | 2026-12-04 | when the first release is prepared                      | Developer ID, hardened runtime, notarization, universal build, disk image, bundle check       |
| [Licence notices shipped with the app](./licence-notices.md)                                       | 2026-12-04 | when the first release is prepared                      | cargo-about and the npm notices, shown in the app; `check:notices`                            |
| [Version check across manifests](./version-check.md)                                               | 2026-12-04 | when the first release is prepared                      | one version in every manifest, checked and written together                                   |
| [README generator and its check](./readme-generator.md)                                            | 2026-12-04 | when needed                                             | generated parts of the README and a link check; `check:readme`                                |
| [UI component gallery and visual stories](./ui-gallery.md)                                         | 2026-12-04 | when needed                                             | a development-only gallery of the components' states, checked for look and accessibility      |
| [Text check and writing guide](./text-check-and-writing-guide.md)                                  | 2026-12-04 | when needed                                             | `docs/writing.md` and `check:texts` for every text the app shows                              |
| [Build flags](./build-flags.md)                                                                    | 2026-12-04 | when needed                                             | a flags file read at build time; `check:flags`                                                |
| [Development run record](./dev-run-record.md)                                                      | 2026-12-04 | when needed                                             | the commands, answers and events of a development run, and a script that reads a run back     |
| [Website and Homebrew tap](./website-and-homebrew.md)                                              | 2026-12-04 | when needed                                             | a static website and a Homebrew cask, both after the first release                            |
