# 010/08 — Cases and docs

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** sandbox, e2e, ui, docs

The end of plan 010: the `navigation` case file made whole over everything plans 01 to 07 built, played by the runner
and by an agent; the screens of the navigation on the mocked core, by the keyboard alone, with their screenshots; the
docs read again against the code; and the check with the user at the Mac. The design:
[`../00-design.md`](../00-design.md), "Test doubles and fixtures", "Tests by plan" 8, "Docs changed by the plan",
"Plans" 8, "Risks"; the user's decisions 1 to 15.

**Depends on:** every step of plans 01 to 07. 03 is the controller's alone, with the user at the Mac; it is never given
to an implementer.

## Steps

| # | Step | Status | Consumes |
| --- | --- | --- | --- |
| 01 | [The cases](./01-the-cases.md) | ✅ approved | 01/04, 02/01 to 07/05 |
| 02 | [The docs](./02-the-docs.md) | ✅ approved | 01 to 07, 08/01 |
| 03 | [The check with the user](./03-the-check-with-the-user.md) — controller, with the user | ✅ approved | all |

Strictly in this order; one commit each.

## What holds in every step

- **No test touches the real home, `/Volumes`, a real disk or the real data folder**: the case file runs in its
  sandbox, the Playwright specs on the mocked core, `EngineConfig.applications` is a fixture folder (rulings C3, C5).
- **Nothing of the user's goes to the repository**: no path of the user's Mac, no volume's name, label or UUID, no
  favourite's name the user typed. The hand check's paths are those it makes.
- **No product is named**, in a case, a spec, a doc or a commit.
- 01 and 02 start no app and connect no agent to a running window; 03 is the only step that does, and only the
  controller runs it.

## Conclusions

Steps 01 and 02 are built, 2026-12-21; the check with the user (03) is not made yet.

- **01, the cases**: 13 negative and 24 positive, played by the runner and by an agent's session; six Playwright specs
  with their screens. Playing them found five faults, each fixed in a commit of its own (`957f8e17`, `d0241cfb`,
  `a99112f4`, `0b33dac9`, `fdcd816c`).
- **The replay on the screen had passed without checking**: a call the mock did not answer was refused quietly, and
  nothing looked. Each replayed case now ends by checking that no call went unanswered.
- **02, the docs**: read against the code; what was found and left is in the [known
  issues](../../../known-issues/README.md). The full `npm run pre-push` with the coverage, and the tests' counts, come
  after the final fixes of the branch.
