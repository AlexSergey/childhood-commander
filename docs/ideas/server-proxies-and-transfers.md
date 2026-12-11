# Proxies and transfers between two servers

**Since:** 2026-12-07

## Problem

Plan [028](../plans/028-servers/00-design.md) connects to servers directly and copies through this Mac. Some
networks reach servers only through a proxy, and copying between two servers through the Mac doubles the traffic.

## Direction

- A proxy per connection (SOCKS, HTTP CONNECT, an FTP proxy), its password in the Keychain.
- A copy between two FTP servers done by the servers themselves, when both allow it; otherwise through the Mac, as
  plan 028 does.
- Open: whether anyone needs it; servers that forbid direct transfers between them for safety.
