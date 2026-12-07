# Cloud storage through the services' own interfaces

**Since:** 2026-12-07

## Problem

The cloud drives that install a macOS File Provider (iCloud Drive and others) already appear as folders and need
nothing. A service without one, or a folder the user does not keep on this Mac, can be reached only through the
service's own web interface.

## Direction

- One more `FolderSource` and zone, like the servers of plan [022](../plans/022-connections/00-design.md): sign-in
  by the service's own sign-in page in the browser, the token in the Keychain, listings streamed, writes through
  `commander-operations`.
- Only a connection the user sets up talks to the network
  ([`../restrictions/privacy.md`](../restrictions/privacy.md)).
- Open: which services are worth it beyond File Provider; quotas and rate limits; files that exist only online
  (documents of the service's own editor).
