# Showing an operation's outcome in the UI

**Agreed:** 2026-12-04, in the final review of plan 002 (the user asked to close the plan) · **Due at:** plan
[005](../plans/005-first-operations/readme.md), before the first module requests an operation

## What is postponed

The UI keeps the outcome of the last operation (`lastOutcome` in `app/ui/src/state/reduce.ts`, from
`OperationFinished`), but nothing draws it. An operation that is refused (`busy`, `not-listed`, `unavailable`) or
fails ends silently on screen.

## Why

No module requests an operation in plan 002, and the operations port is a stand-in that refuses everything, so there
is nothing to show yet.

## What doing it needs

A `logic/` hook that resolves the outcome's text, drawn by every kit (the notice or the kit's `Progress` slot), with
unit tests and a case in the kit-swap test; the first operation of plan 005 shows it end to end. A report with
`dryRun` ends with `core.operation.dry-run`, and a refused outcome shows its reason (the reach's texts,
`core.operation.refused.*`).
