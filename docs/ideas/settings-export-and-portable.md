# Settings carried to another Mac, a portable mode

**Since:** 2026-12-07

## Problem

Settings, favourites, tabs, keys and user commands are set up over months; moving to another Mac, or running the app
from an external disk with its own settings, means doing it again.

## Direction

- Export and import of the store as one file, read back with every value validated; passwords never exported (they
  stay in the Keychain).
- A portable mode: the settings kept beside the app on the disk it runs from, chosen at launch.
- Open: which parts are exported (all, or chosen sections); merging with the settings that exist; how the portable
  mode fits macOS's app translocation and signing.
