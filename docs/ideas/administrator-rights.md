# Writing to protected folders with administrator rights

**Since:** 2026-12-07

## Problem

Some folders (system locations, another user's files) cannot be changed by the user's own account; today such an
operation can only fail with "permission denied".

## Direction

- An operation refused for permissions offers to repeat it with administrator rights, after macOS asks for the
  password; only that operation, on exactly the items shown, runs with the rights.
- A small privileged helper installed with the user's consent, speaking a narrow typed protocol, never a shell line.
- Open: whether the gain is worth a privileged helper's risk and review; what macOS's System Integrity Protection
  leaves possible at all; Full Disk Access, which is a different thing, explained to the user.
