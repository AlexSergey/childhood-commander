# Modules by other authors

**Since:** 2026-12-07

## Problem

The classic two-panel file managers grow through add-ons by other authors: new archive formats, file systems, viewers
and columns. Our modules are crates built into the app (plan
[002](../plans/002-base-architecture/00-design.md)), so only we can add one.

## Direction

- A module loaded at run time, isolated from the app: a separate process or a WebAssembly sandbox speaking the same
  module contract (read through ports, show typed views, request operations as data, never write).
- What a module may reach is declared and shown to the user before it is turned on; nothing is downloaded by itself
  ([`../restrictions/privacy.md`](../restrictions/privacy.md)).
- Open: the sandbox (a process or WebAssembly), signing, how a module is installed and updated, whether it is worth it
  at all once the built-in modules cover the common needs.
