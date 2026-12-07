# A notification when a long operation ends

**Since:** 2026-12-07

## Problem

A long copy runs in the background (plan [020](../plans/020-background-operations/00-design.md)) while the user works
in another app; its end, or a question it waits on, goes unseen.

## Direction

- A macOS notification when an operation that ran longer than a threshold ends, fails or waits on a question, only
  while the app is not in front; a click brings the app and its operation forward.
- Asked for permission the first time, a setting to turn it off; the notification names counts, never paths.
- Open: the threshold; a sound; the Dock icon's badge and progress instead of, or with, a notification.
