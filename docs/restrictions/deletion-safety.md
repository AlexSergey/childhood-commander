# Deletion safety

The app deletes, moves, renames and overwrites files on a real person's disk. These rules hold in every version.

Each rule says whether it is **enforced now** or held by **review** until the file-operations plan builds its
enforcement. The rules are carried over from the reference project's setup (plan 001) and adapted to a file manager,
to be confirmed by the user.

## Only on an explicit action, on exactly the shown selection

- **Rule:** a destructive operation — a delete, a copy or move that overwrites an existing item, a rename onto an
  existing name — runs only on an explicit action of the user, on exactly the items selected and shown at that
  moment, after a confirmation that names them (or their count) and the destination. No background, scheduled or
  automatic destructive operation. An operation the user started never widens its set on its own: an item that
  appears in the folder after the confirmation is not part of it.
- **Why:** a file manager acts on the user's word; one that acts on more than it showed cannot be trusted.
- **Enforced by (now):** the core's listed check (`commander-core`, used by the engine and the module harness): an
  operation a module requests names only the selection, else the cursor's entry, and only the two shown folders as a
  destination; anything else is refused before the `Operations` port.
  The core's `delete_question` names the items (the first ten and "and N more") and their size, and `Question::new`
  refuses any question whose default writes over an item or is a permanent delete's confirm.
  The engine queues and shows every question an operation asks through its `Questions` port, and Escape or Cancel
  answers it without acting.
  **Not covered yet:** no executor asks the delete's question yet: plan 005's asks it before its first act. A name
  that is not valid UTF-8 gets a wrong path ([known issue](../known-issues/system-non-utf8-names.md)); it must be
  fixed before plan 005 wires real operations.

## Trash first

- **Rule:** a delete moves the items to the Trash by default. A permanent delete is a separate, explicit command with
  its own confirmation that says it cannot be undone; it is never a setting that turns the default into it. A volume
  with no Trash is reported, and the item is never deleted permanently instead.
- **Why:** a mistake must be recoverable.
- **Enforced by:** review, until the file-operations plan. The permanent delete's question is not a setting at all
  (`ALWAYS_ASKED`), so no stored value skips it; only the Trash's, a copy's, a move's and a drop's may be turned off,
  and the engine, not the executor, answers those (`EngineQuestions::ask`).

## Overwrite is asked, never assumed

- **Rule:** a copy or a move that meets an existing item of the same name asks the user what to do (replace, skip,
  keep both, for this item or the rest); it never replaces by default. A rename onto an existing name is refused or
  asked the same way.
- **Why:** an overwrite is a delete of the item replaced.
- **Enforced by:** the core offers only the answers that fit a pair (an item of another kind is never replaced),
  defaults to Skip, and `RunPolicies` applies an answer "for all" per item, skipping with its reason an item the rule
  does not fit (`crates/core/src/conflict.rs`, `run_policies.rs`); plan 005's executor asks it. The conflict's and the
  protected item's questions are not settings at all (`ALWAYS_ASKED`), so no stored value skips them.

## Never follow a link out

- **Rule:** an operation acts on a symbolic link or a Finder alias as on itself — it copies, moves or deletes the link,
  never what it points to — unless the user asked for the target. A recursive operation never descends through a link,
  so it never reaches outside the folder the user chose.
- **Why:** a link can point anywhere, and a delete that follows it removes files the user never selected.
- **Enforced by:** review, until the file-operations plan.

## One single deletion point

- **Rule:** nothing in the code removes a file or a folder except one single deletion point, in the crate of the file
  operations; every delete, permanent or as part of an overwrite, goes through it.
- **Why:** one place to check, test and audit; a stray removal elsewhere could delete the user's files.
- **Enforced by (now):** Clippy `disallowed-methods` in `clippy.toml` forbids `std::fs::remove_file`,
  `std::fs::remove_dir` and `std::fs::remove_dir_all` everywhere; until the deletion point exists, no code may delete.
  **Not covered yet:** other ways to remove or replace an entry (`std::fs::rename` onto an existing name, a system
  call through the `ffi` of `commander-macos`, an async file system crate) are held by review; the file-operations
  plan widens the lint and adds a test that only the deletion point deletes.

## A development build writes only inside a sandbox

- **Rule:** a development (debug) build never changes the real disk. Started with `COMMANDER_SANDBOX=<folder>`, it
  acts only strictly inside the sandbox's `home` (`<folder>/home`) and never on the sandbox's own files (its marker,
  its data folder, its Trash); started without it, it runs a dry run that checks and logs every operation and does
  nothing. A folder that is not a valid sandbox stops the start; it never falls back to another mode.
- **Why:** a development build runs unfinished code; a mistake in it must land on a throw-away tree, never on the
  developer's own files.
- **Enforced by (now):** `Reach` in `commander-operations`: its `RealDisk` variant exists only in a release build
  (`#[cfg(not(debug_assertions))]`), so a debug build cannot even name the real disk; `Reach::Sandbox` admits a path
  only strictly below the sandbox's `home`, with no link on the way and a valid marker read again before every act.
  The app composes `GuardedOperations` in front of the executor in every mode (`app/tauri/src/compose.rs`), so no
  operation reaches the executor without the reach's check; a debug build under the released app's identifier refuses
  to start (`app/tauri/src/mode.rs`).

## Tests never touch the real home folder

- **Rule:** a test works on fixture trees it builds in a temporary folder and never on the developer's real home. The
  home folder is looked up once, in the app's setup; everything else is given its roots.
- **Why:** a test of a destructive operation that reaches the real home can delete the developer's own files.
- **Enforced by (now):** Clippy `disallowed-methods` in `clippy.toml` forbids `std::env::home_dir` and Tauri's
  `PathResolver::home_dir`; the fixture trees are built by `commander-testing`. That a test never builds a path to the
  home by other means is held by review. The sandboxes' runner (`crates/e2e/tests/sandboxes.rs`) makes every sandbox
  in a temporary folder, next to an outside canary it checks unchanged after every case.

## No administrator rights

- **Rule:** the app never elevates: no privileged helper, no launch daemon, no password prompt, no `sudo`. An item the
  user may not change is reported with the reason, never forced.
- **Why:** a file manager with administrator rights could break macOS or another user's data with one wrong selection.
- **Enforced by:** a `NotOwner` item is skipped without a question and never offered Replace
  (`RunPolicies::protected`); otherwise review, until the file-operations plan.
