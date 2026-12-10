# Benchmarks and performance budgets

**Since:** 2026-12-10

## Problem

Rule 3 of [`../rules.md`](../rules.md) asks a change that can move a measured number to measure before and after, but
nothing measures yet: [`../testing.md`](../testing.md) lists benches and performance specs as not set up. Without
numbers, a slower listing, sort or copy lands unnoticed, and "fast" is a claim, not a fact.

## Direction

- **Benchmarks with budgets** for what the user feels: open a folder of 100 000 and of 1 000 000 entries, sort it,
  scroll it, copy 20 000 small files, copy one big file, move a folder of 20 000 files to the Trash; time and memory
  each, on generated fixture trees in temporary folders.
- **A table of the results** in the docs (what, how measured, the number, the budget), updated by the plan that moves a
  number; the budgets checked where a check can be stable (counts of IPC events and bytes, memory), the times measured
  by a script on demand rather than failing the hooks on a noisy machine.
- **Small files copied several at a time** between local SSDs, rather than one after another; with plans
  [020](../plans/020-background-operations/00-design.md) and [027](../plans/027-background-copy/00-design.md), measured
  against the one-by-one copy.
- **Quiet when idle**: nothing redrawn or polled while nothing changes; background work (folder sizes, indexing) at the
  macOS quality-of-service classes for utility or background work, so it never competes with the user's foreground.
- Open: which crate holds the benches (criterion or the standard harness); whether the UI's scroll is measured in the
  end-to-end browser or by hand; the reference Mac the numbers are taken on.
