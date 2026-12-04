# A test that ties the UI's command arguments to the Rust parameters

**Agreed:** 2026-12-04, in the final review of plan 002 (the user asked to close the plan) · **Due at:** before the
first command with a parameter of two or more words

## What is postponed

A test that reads the parameters of every command in `app/tauri/src/commands.rs` (as `app/tauri/src/config.rs`
already reads the handler) and compares them with the argument names the UI's IPC module sends
(`app/ui/src/ipc/index.ts`).

## Why

Tauri turns a Rust parameter `snake_case` into a `camelCase` argument. Every parameter is one word today, so the names
match without conversion; a mismatch already happened once during plan 002 (`subscribe` sent `onEvent` for the
parameter `channel`) and was found only by review.

## What doing it needs

A parser of the commands' parameters next to the handler's, the expected camelCase names, and a test on both sides
that fails on any difference.
