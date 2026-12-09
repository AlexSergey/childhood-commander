# 026 — Select by mask

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-09 · **Modules:** core, engine, operations, modules,
testing, sandbox, e2e, app, ui, docs

## Goal

`+` selects the entries a mask matches, `-` unselects them; the mask proposed is `*.<ext>` of the file under the
cursor, else `*.txt`. The copy loses its own mask and copies the selection. The design:
[`00-design.md`](./00-design.md).

## Plans

Written after the design is approved.

## Acceptance

- On `a.jpg`, `+` then Enter selects every `.jpg` file of the panel; `-` then Enter unselects them.
- Not on a file, the dialog proposes `*.txt`; an invalid mask is refused and changes nothing; `..` is never selected.
- The copy's confirmation has no mask field; a copy takes exactly the selection.
- Every case passes in the sandbox, negatives first.
- `npm run pre-push` passes; the docs describe what was built.

## Conclusions

Not built yet.
