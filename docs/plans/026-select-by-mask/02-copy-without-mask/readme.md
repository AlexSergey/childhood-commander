# 026/02 — The copy without its mask

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** core, operations, engine,
modules, testing, sandbox, e2e, ui, docs

The copy's confirmation loses its "Only files matching" field and the executor its filtering by mask: what is copied
or moved is the selection, or the cursor's entry, which `+` now selects. The sandbox's copy-by-mask case becomes a
selection by mask followed by a copy. Then the plan's checkpoint: the docs checked against what was built, the full
pre-push checks. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The copy without its mask",
"The sandbox cases": p5, "Docs changed by the plan"); decisions 2 and 4; agent's call 9.

**Depends on:** plan [01](../01-select-by-mask/readme.md): the replaced case p5 uses its `select-by-mask` step, and
`TextRule::Pattern` and `NamePattern` stay because its dialog uses them.

## Steps

| #   | Step                                                                   | Status   | Consumes            |
| --- | ---------------------------------------------------------------------- | -------- | ------------------- |
| 01  | [The copy loses its mask](./01-the-copy-loses-its-mask.md)             | ✔️ done | 01/04, plan 005     |
| 02  | [Docs and the checkpoint](./02-docs-and-the-checkpoint.md)             | ✔️ done | 01/01–01/04, 02/01  |

01 then 02. 01 changes no IPC type (`CopyOptions` never crosses it) but changes the transfer question's fields, so it
rewrites the `file-operations` goldens and the three transfer screenshots in its commit.

## Agent's calls (to check)

None beyond the design's.

## Conclusions

Built in two steps. The copy's confirmation lost its "Only files matching" field and the executor its filtering by
mask: a copy or a move takes exactly the selection, or the cursor's entry. Case p5 of `file-operations.toml` became a
selection by mask followed by a copy; three transfer screenshots were redrawn and the goldens rewritten. The docs were
checked against the result and the checkpoint (`npm run pre-push`, the e2e runs) passed.

Deviations from the design: the removal exposed that a nested entry refused by the destination's limits had its test
only under the mask, so the test was restored without a mask (`a_nested_entry_the_limits_refuse_leaves_its_folder_made_empty`)
and the behaviour it pins, a folder made and left empty, is recorded as the known issue
[`operations-nested-entry-refused-leaves-empty-folder`](../../../known-issues/operations-nested-entry-refused-leaves-empty-folder.md).

