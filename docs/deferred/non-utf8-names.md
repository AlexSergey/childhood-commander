# Exact names for entries whose name is not valid UTF-8

**Agreed:** 2026-12-04, in the final review of plan 002 (the user asked to close the plan) · **Due at:** plan
[005](../plans/005-first-operations/readme.md), before real operations are wired

## What is postponed

The fix of the known issue [A name that is not valid UTF-8 gets a lossy name and a wrong
path](../known-issues/system-non-utf8-names.md).

## Why

The fix changes the contract of `Entry` that plan 005 builds on; it is harmless while the operations stand-in refuses
every operation.

## What doing it needs

One of the options of the known issue: carry the exact OS name through `Entry` and the panel's row, or mark such
entries and have the listed check refuse them; tests on a fixture with such a name.
