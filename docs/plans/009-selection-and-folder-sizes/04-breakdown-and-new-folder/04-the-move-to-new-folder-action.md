# 009/04/04 — The action move to a new folder

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** file-operations, sandbox, e2e,
docs

The ninth action of `file-operations`: `move-to-new-folder`, on the selection or the cursor's entry, no default key,
in the File menu (group 3, order 4) and the right-click menu of an entry or a selection. It lists the panel's folder and
proposes the new folder's name (the one item's name without its extension, else "New folder"; a taken proposal made
free, `name (2)`), then requests 04/03's `MoveToNewFolder`. The sandbox proves it in `file-operations.toml` (a
Cancel at the name makes nothing; a confirmed name moves exactly the selection); the goldens and the menu goldens are
rewritten. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The module `file-operations`",
"Dictionary keys", "The sandbox cases"); decisions 10 and 16; agent's call 17.

## Consumes

- 04/03: `Operation::MoveToNewFolder`, `check_listed`'s rule for it, the executor's `run_into_new_folder`, the
  engine's landing.
- The module as built: `modules/file-operations/src/actions.rs` (`Action`, `ACTIONS`, `ON_ITEMS`, `descriptors`,
  `operation_of`, `items`), `src/lib.rs` (`run`, `started`), `locales/en.json`; core `extension_of`, `start_name`,
  `free_name`, `NameSet`; `commander-testing`'s `ModuleHarness` (`cursor`, `select`, `listing_fails`, `run`,
  `run_unchecked`), `check_module`; the case file's `run` and `answer` steps (`crates/sandbox/src/case_file.rs`),
  the UI's replay of `run` (a click on the action bar's button by its label, `app/ui/e2e/sandboxes.spec.ts`).

## Files

- `modules/file-operations/src/actions.rs` — `ACTIONS: [Action; 9]`, the ninth below; `operation_of`'s arm; the
  module's doc line "The nine actions"; tests.
- `modules/file-operations/src/lib.rs` — `run` proposes the name for `move-to-new-folder`; `proposed_folder` (new,
  private); the doc comments say nine actions; tests.
- `modules/file-operations/locales/en.json` — the two keys below.
- `fixtures/sandboxes/file-operations.toml` — the negative case `n17` after `n16`, the positive case `p20` last.
- `fixtures/sandboxes/golden/file-operations.{txt,json}` and every other `.json` golden whose `actions` list the
  module's actions — rewritten (`UPDATE_GOLDEN=1`), the diff read: only the new cases and the ninth action.
- `fixtures/golden/menu-bar-classic.json`, `fixtures/golden/menu-bar-mac.json` — rewritten: the File menu's group 3
  gains "Move to a new folder" after "Copy as".
- `crates/e2e/tests/menu.rs` — `the_context_menu_of_an_entry` and `the_context_menu_of_the_selection` list
  `move-to-new-folder` where the module's actions of the `Entry` and `Selection` contexts are.

## Produces

```rust
// modules/file-operations/src/actions.rs, the ninth of ACTIONS (after "delete")
Action {
    name: "move-to-new-folder",
    applies: Applies::Selection,
    keys: &[],
    place: MenuPlace::new(MenuId::File, 3, 4),
    contexts: ON_ITEMS,
},
// operation_of: "move-to-new-folder" => Some(Operation::MoveToNewFolder {
//     items: items(target)?, parent: target.folder.clone(), name: start? }),
// `start` is now read by `run` for make-folder, make-file and move-to-new-folder.

// modules/file-operations/src/lib.rs
/// The new folder's proposed name: with exactly one item (the one selected, else the cursor's), its name without
/// its extension (`extension_of`); with several, the core's start name of a folder (`start_name`, "New folder");
/// made free against the names the target's folder lists now (`free_name`, `name (2)`).
fn proposed_folder(target: &Target, cx: &ModuleContext<'_>) -> Result<String, ModuleError>;
```

`run`: `"move-to-new-folder" => Some(proposed_folder(target, cx)?)`; the folder listed through `cx.folders` as
`started` does (a listing error ends the run as `started`'s does, nothing requested). A single item's stem: for
`a.txt` `a`, for `photos` (a folder) `photos`, for `.zshrc` `.zshrc`; a taken stem (the folder `photos` itself)
becomes `photos (2)`.

`modules/file-operations/locales/en.json`: `"file-operations.action.move-to-new-folder.name": "Move to a new
folder"`, `"file-operations.action.move-to-new-folder.description": "Make a folder here and move the selection, or the
item under the cursor, into it."`.

`fixtures/sandboxes/file-operations.toml`:

- `n17`, kind `negative`, "a move to a new folder cancelled at its name makes nothing": files `home/n17/a.txt` "a",
  `home/n17/b.txt` "b"; open `n17` in both panels; select `a.txt`, `b.txt`; run `file-operations.move-to-new-folder`
  on the left; answer `cancel`. Expect `home/n17/a.txt` text "a", `home/n17/b.txt` text "b", `home/n17/New folder`
  absent.
- `p20`, kind `positive`, "a move to a new folder moves exactly the selection": files `home/p20/a.txt` "a",
  `home/p20/b.txt` "b", `home/p20/c.txt` "c"; open `p20` in both panels; select `a.txt`, `b.txt`; run
  `file-operations.move-to-new-folder` on the left; answer `confirm` with `name = "batch"`. Expect
  `home/p20/batch/a.txt` text "a", `home/p20/batch/b.txt` text "b", `home/p20/c.txt` text "c", `home/p20/a.txt`
  absent, `home/p20/b.txt` absent.

## Tests

- `modules/file-operations/src/actions.rs`, negative `no_two_actions_share_a_place` (kept, over nine); positive
  `the_places_are_the_designs` gains `("move-to-new-folder", 3, 4)` (its contexts `Entry`, `Selection`),
  `make_folder_and_make_file_are_in_the_background_menu` (unchanged: the ninth is not).
- `modules/file-operations/src/lib.rs`, negative `move_to_a_new_folder_needs_an_item` (folder `other`, nothing listed →
  `NotApplicable`), `a_folder_that_cannot_be_listed_requests_no_move_to_a_new_folder` (`listing_fails(Gone)` →
  `Source(Gone)`, no outcome), `the_module_never_asks` and `every_action_requests_what_check_listed_accepts` over the
  nine (the latter with a cursor and with two selected). Positive: `move_to_a_new_folder_proposes_the_items_stem`
  (cursor `a.txt` → `MoveToNewFolder { items: [home/a.txt], parent: home, name: "a" }`),
  `move_to_a_new_folder_of_several_items_proposes_new_folder` (`a.txt`, `b.txt` selected → name `New folder`, the
  items in the selection's order), `a_taken_proposal_is_made_free` (cursor on the folder `photos` → `photos (2)`),
  `the_trash_and_the_permanent_delete_have_their_keys` (the action count 9; `move-to-new-folder` has no key and
  applies to the `Selection`), `the_module_keeps_the_contract` (kept: its texts are in English).
- `crates/e2e` (`npm run test:e2e:core`): `file-operations.toml`'s cases `n17` and `p20` against their goldens;
  `menu.rs`'s `the_classic_bar_is_the_golden`, `the_mac_bar_is_the_golden` against the rewritten menus.
- `app/ui/e2e/sandboxes.spec.ts`: plays `n17` and `p20` from the goldens (the action bar's "Move to a new folder"
  button, the name form); no change to the spec.

## Checks

- `cargo nextest run -p commander-module-file-operations`
- `npm run test:e2e:core` (fails on the goldens only), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read (the
  two cases' lines, the ninth action in each `.json`'s `actions`, the File menu in both menu goldens; no other line),
  `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npm run test:e2e:ui` (the replay of the new cases; every screenshot unchanged)

## Docs

`docs/testing.md`, "Sandboxes": `file-operations.toml` holds 17 negative and 20 positive cases.
`docs/architecture/modules.md` — `file-operations`: nine actions, the ninth `move-to-new-folder` (no key; File menu and
the right-click menu of items; the module proposes the name, the executor asks it); `docs/architecture/README.md`,
"Modules and operations": the action that requests `MoveToNewFolder`.

## Commit

`feat(modules): the action move to a new folder`

## Pre-flight

Cross-check of 2026-12-11 (`NO_COMMIT/009-plan-notes/preflight.md`):

- The action's contexts are `Entry` and `Selection`, so the right-click menus of the release modules change: the
  e2e menu tests that list them (`crates/e2e/tests/menu.rs`) and the menu goldens change in this commit.
- `docs/testing.md` counts `file-operations.toml`'s cases (16 and 19 today): 17 and 20 after `n17` and `p20`
  (ruling C7).
- The module asks nothing and deletes nothing: it requests `MoveToNewFolder`, whose name question is the
  confirmation (`n17` proves a Cancel makes nothing).
