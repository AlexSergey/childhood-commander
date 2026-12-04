# Goal

## The problem

The user loved a classic two-panel file manager on Windows: it was one of the user's favourite applications, and the
user misses it badly on the Mac (the user, 2026-12-04).

## What the product is

Childhood Commander is a desktop file manager for macOS: the user's own implementation of the ideas and the best
solutions of the file managers built on that classic two-panel idea (the user, 2026-12-04).

- **macOS only.** No other operating system is planned (the user, 2026-12-04).
- **The core is Rust**, with a **Tauri 2 shell** and a **React + TypeScript** interface over it (the user,
  2026-12-04).
- **The same architecture as the reference project** the repository setup was taken from (plan
  [001](./plans/001-repository-setup/readme.md)): a core with no IO, ports implemented by adapters, a thin shell and a
  typed IPC ([`architecture/`](./architecture/README.md)).

## What it must achieve

The detailed list is written with the user before the first product plan. What is settled so far:

1. **The two-panel idea, for the Mac.** The best ideas of the classic two-panel file managers, taken as ideas and
   designed anew, never copied ([`restrictions/repository.md`](./restrictions/repository.md), "Clean room").
2. **Safe with the user's files.** A file manager copies, moves, renames and deletes real files: nothing destructive
   happens without the user's explicit action on exactly what is shown
   ([`restrictions/deletion-safety.md`](./restrictions/deletion-safety.md); carried over from the reference project's
   setup, to be confirmed by the user).

## Non-goals

- Other operating systems.
