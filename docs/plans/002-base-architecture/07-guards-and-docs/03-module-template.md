# 002/07/03 — The module template and checklist

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** docs

How to add a feature: the files of a new module, what each holds, the one line that registers it, and the checklist
it must pass. Written from the demo module as built, and proven by building a throwaway module from it. The design:
[`../00-design.md`](../00-design.md), "The module kit"; the acceptance of plan 002 ("A module added from the template
builds, registers with one line and passes the module harness").

## Consumes

Step 06/02: `modules/demo/` as built; step 06/01: the harness; step 06/04: the registration in
`app/tauri/src/compose.rs`.

## Files

- `docs/architecture/modules.md` — new:
  - **The contract in short**: what a module may do (read through ports, show a typed view, request an operation as
    data, navigate) and never do (write, start a process, read the environment, know another module); what the crate
    guard checks.
  - **The template**: `modules/<id>/Cargo.toml` (the fields, `commander-core` only, `commander-testing` as a
    dev-dependency), `src/lib.rs` (the descriptor, `run`, tests negative first on the harness, `check_module` empty),
    `locales/en.json` (the action keys by convention, the module's own keys), each as a short code block with
    `<id>` and `<action>` placeholders.
  - **Registering**: the one line in `app/tauri/src/compose.rs` (`registry.register(Box::new(<Module>::new()?))?;`)
    and the dependency line in `app/tauri/Cargo.toml`.
  - **The checklist**: id kebab-case and not `core`; every key in the namespace; `check_module` empty; default key
    not taken; negative tests first; no third-party crate outside the guard's list; the dictionary of every shipped
    locale passes `check_translation`; the architecture's crate table gets no row (modules share
    `commander-module-<id>`).
- `docs/architecture/README.md` — a link to `modules.md` under "Crates".

## Produces

The page every module plan (005's `file-operations`, the viewer, search) starts from.

## Tests

The template proven once, by hand, in a scratch copy (`NO_COMMIT/`, git-ignored, or a temporary worktree removed
after): a module `template-check` made from the page alone builds, registers with its one line, and its
`check_module` and harness tests pass; anything the page lacked is fixed in the page, not in the scratch module. The
result goes in the step's "Notes from the implementation".

## Checks

- `cargo nextest run -p commander-module-template-check` in the scratch copy (not in the repository)
- `npm run check:typos` on the new page

## Docs

The page itself.

## Commit

`docs(docs): the module template and checklist`

## Notes from the implementation

Proven in a temporary copy inside the worktree (removed afterwards): `modules/template-check` was cut out of the page's
code blocks by substituting `<id>`, `<action>` and `<Module>`; it built, was registered with the page's two lines
(`app/tauri/Cargo.toml`, `compose.rs`), and `cargo nextest run -p commander-module-template-check` passed its three
tests (`check_module` empty, the action shows one view, an unknown action is refused); clippy with `-D warnings` and
`check:crate-deps` were clean. One fix went into the page: a line that `cargo fmt` rewrites was wrapped in the template.
