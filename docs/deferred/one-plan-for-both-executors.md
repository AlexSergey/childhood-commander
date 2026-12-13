# One plan for the disk's executor and the zones' one

**Agreed:** 2026-12-13, while plan 023 was built (a ruling of the controller, for the user to check) · **Due at:** when
one of the two plans is changed next, or with plan 028

## What is postponed

One shared structure for the planning of a copy or a move. Today it exists twice:
`crates/operations/src/executor/plan.rs` with `plan/`, for two sides on the disk, and
`crates/operations/src/zones/plan.rs` with `plan/`, for a run with a side off it. Both look at the items, walk them,
check the names against the destination's limits, find what is there and the case clashes, and ask the question.

## Why

Plan [023](../plans/023-android-devices/00-design.md) did not touch the disk's executor, so that nothing that worked on
the disk could change (its agent's call 6). The price is two places to change. The parity table
(`crates/operations/tests/it/zones/parity.rs`) guards them until then: it runs the same operations by both executors and
fails when they come apart.

## What doing it needs

1. The parts that are the same in both, over one small type for an item that was found: the limits, the clashes, the
   order, what is left out with its reason.
2. What differs stays with its side: how an item is looked at and told from another (device and inode, or the zone's
   id), the routes, the folders with a double, what the zone does not keep.
3. The tests of both plans unchanged, and the parity table as it is: no row may change.
