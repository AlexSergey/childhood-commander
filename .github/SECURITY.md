# Security policy

## Supported versions

The latest `main`. There is no release yet; once there is, the latest release is supported too.

## What counts

Anything that:

- changes, moves or removes a file the user did not ask to;
- follows a link out of the folder the user works in, or acts on another path than the one shown;
- connects to the network on its own, or sends anything anywhere but a place the user set up;
- asks for more access than it needs.

The rules are in [`deletion-safety.md`](../docs/restrictions/deletion-safety.md) and
[`privacy.md`](../docs/restrictions/privacy.md).

## How to report

Privately, through the repository's Security tab, "Report a vulnerability":
<https://github.com/AlexSergey/childhood-commander/security/advisories/new>. Do not open a public issue.

Include the macOS version, the app's version or the commit, the steps, and what was changed or reached.
