# Android phones as folders

**Since:** 2026-12-04 · **Priority:** the user's most important idea

## Problem

A long-standing pain of the user: there is no good way on the Mac to work with an Android phone's files. The user has
two Android phones and wants to connect them and work with them as with a folder — browse, copy both ways, move,
delete, view — right in the panels (the user, 2026-12-04).

## Direction

- **A phone is a place a panel opens**: each connected phone (and each storage on it: the internal one, a memory card)
  appears in the panel's list of places, by its own name; both phones at once, one in each panel or both in one.
- **The seam exists** (plan [002](../plans/002-base-architecture/00-design.md)): a phone is one more implementation of
  the `FolderSource` port, and the writes go through `commander-operations` with the same confirmations, conflicts
  and progress (plans [005](../plans/005-first-operations/readme.md), [006](../plans/006-dialogs/readme.md)); the
  panels, the viewer and the themes need no change.
- **The protocol**: Android phones share their files over USB by MTP, which macOS does not support by itself. The
  candidates, to compare in the plan:
  - our own MTP client over USB (a USB crate under a permissive licence, IOKit underneath): the most work, no licence
    question, full control of speed and errors;
  - an existing MTP library: most are under the LGPL, which rule 7 of [`../rules.md`](../rules.md) does not allow in
    the app without the user's decision;
  - ADB over USB: needs the phone's developer options turned on, but is fast and sees more of the file system.
- **What makes it hard, to plan for**: macOS's own photo import service may claim a phone first and must be handled
  without breaking it for other apps; the phone must be unlocked and set to "File transfer"; MTP has no partial
  writes, no rename on some phones, slow listings of big folders, and timestamps it may not keep — each shown plainly,
  never silently lost; a phone unplugged in the middle of an operation ends it in a defined state.
- **Tested without a phone**: a fake MTP device in `commander-testing` (and a sandbox case file, plan
  [004](../plans/004-sandbox/readme.md)); a real-phone run by hand on both of the user's phones before it is done.
- **USB first.** Over Wi-Fi is a network connection, allowed only as a connection the user sets up
  ([`../restrictions/privacy.md`](../restrictions/privacy.md)); a later step if it is wanted.
- Open: which protocol; the phones' models and Android versions (the user's two); whether photos get a special view;
  iPhones later by the same seam.
