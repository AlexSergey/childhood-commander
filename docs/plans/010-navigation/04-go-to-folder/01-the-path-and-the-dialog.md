# 010/04/01 — The path and the dialog

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-18 · **Modules:** core, engine, modules, control,
sandbox, e2e, app, ui, docs

`⇧⌘G` asks "Go to folder" for the active panel, its folder proposed as the field writes it. The answer is checked by
the field's rule (`TextRule::Folder`, pure), then lists the folder: a file opens its folder with the cursor on it, a
path that names nothing asks again with its text and its problem. The design: [`../00-design.md`](../00-design.md),
"Go to folder" (`go_to.rs`), `TextRule::Folder`, "The new arrivals" (`GoneTo`), "Commands", "The keys", "Dictionary
keys"; agent's call 4.

**After this step** the user and the agent go to a folder by its path; a missing path stays in the dialog.

## Consumes

- 01/01: `NavigationState` (`State.navigation`), the shown rows (`Panel.entries` through the filter); a hidden folder
  entered by its path shows its contents (01/01's rule).
- 01/04: `fixtures/sandboxes/navigation.toml`, `navigation` in `CORE_FEATURES`, its golden.
- 02/01: the arrivals that write history (`history::arrived`, called from `end_listing` with 01/02's `Arrived`):
  `GoneTo` joins `Opened` there; `Panel::abandon() -> Option<Pending>` and the `Some(pending)` arm of `end_listing`.
- 02/03: `State.navigation.recent: Vec<Location>` (newest first) and its remembering on a landing: `GoneTo` joins
  `Opened` there too.
- As built: `Question::with_problems`, `FieldProblem`, `QuestionQueue::{push, shown}`, `Pending::own`,
  `Asker::Mask`'s answer under the lock (`Engine::answer_as`), `prepare` / `spawn_prepared` (`listing.rs`),
  `ZoneTable::zone_at`, `State::home`, `fold_name`, `core_commands()`, the presets' `row`, `plays` / `core_call`.

## Files

- `crates/core/src/go_to.rs` (new), `crates/core/src/lib.rs` (its exports), `crates/core/src/form.rs`
  (`TextRule::Folder`), `crates/core/src/keymap.rs`, `crates/core/src/commands.rs`, `crates/core/src/texts.rs`,
  `crates/core/locales/en.json`.
- `crates/engine/src/navigation/go_to.rs` (new; declared in `navigation.rs`), `crates/engine/src/questions.rs`
  (`Asker::GoTo`), `crates/engine/src/listing.rs` (`Arrival::GoneTo`, `end_listing`), `crates/engine/src/panels.rs`
  (the arrival's matches), `crates/engine/src/zones.rs` (`disk_roots`), `crates/engine/src/engine.rs`
  (`go_to_folder`, the answer), `crates/engine/tests/it/go_to.rs` (new) and `main.rs`.
- `modules/hotkeys/src/presets.rs` (the row and the two table tests).
- `crates/control/src/player/calls.rs` (`CoreCall::GoToFolder`), `crates/control/src/player.rs` (`going_to`, the
  answer's end), `crates/control/src/player/end.rs` (`End::GoneTo`), `crates/control/src/player/calls/tests.rs`.
- `app/tauri/src/commands.rs`, `app/tauri/src/lib.rs`, `app/tauri/build.rs`, `app/tauri/capabilities/default.json`,
  `app/tauri/tests/bindings.rs` (no new type: `KeyCommand` changes), `app/ui/src/ipc/bindings.generated.ts`
  (regenerated).
- `app/ui/src/ipc/commands.ts`, `app/ui/src/ipc/index.ts`, `app/ui/src/logic/use-keymap.ts` and its test,
  `app/ui/e2e/sandbox-cases.ts` (`effective`, `coreOnly`), `app/ui/e2e/go-to-folder.spec.ts` (new).
- `fixtures/sandboxes/navigation.toml`, `fixtures/sandboxes/golden/navigation.json`,
  `fixtures/golden/menu-bar-classic.json`, `fixtures/golden/menu-bar-mac.json`, `crates/e2e/tests/it/agent/acts.rs`.

## Produces

```rust
// crates/core/src/go_to.rs
/// The id of the Go to folder question's text field.
pub const GO_TO_FIELD: &str = "folder";

/// Why a typed path is refused in the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GoToProblem { Empty, OtherUser, Url, OutsideZones }

impl GoToProblem {
    /// `core.field.problem.go-to.<empty|other-user|url|outside-zones>`.
    pub fn text(self) -> Text;
}

/// Pure, never touches the disk: trims; `~` and `~/…` from `home`; a relative text from `folder`; `.` and `..` folded
/// (never above `/`); a trailing `/` dropped. `Url` for a text holding `://`; `OtherUser` for `~name`; `Empty` for a
/// blank text. The result is absolute.
pub fn expand_path(text: &str, folder: &Path, home: &Path) -> Result<PathBuf, GoToProblem>;

/// A folder as the field writes it: `~` for `home`, `~/…` below it when `on_startup`, else the whole path (lossy UTF-8).
pub fn field_folder(path: &Path, home: &Path, on_startup: bool) -> String;

/// The dialog: title `core.question.go-to.title`, a text field `folder` (label `core.field.go-to.label`, `proposal`,
/// all selected, placeholder `core.field.go-to.placeholder`, `rule`, suggestions: `recent`, at most 10); Go
/// (`AnswerKey::Confirm`, `core.answer.go.label`) and Cancel, the default Go. No confirmation: no setting skips it.
pub fn go_to_question(proposal: &str, rule: TextRule, recent: &[String]) -> Question;

// crates/core/src/form.rs, TextRule
    /// A folder's path (Go to folder): `expand_path(text, folder, home)`, then `OutsideZones` unless a root of `roots`
    /// is above the path (`Path::starts_with`); each problem is `GoToProblem::text`.
    Folder { folder: PathBuf, home: PathBuf, roots: Vec<PathBuf> },

// crates/core/src/keymap.rs, KeyCommand
    /// Asks a folder's path for the active panel and lists it.
    GoToFolder,
```

`core_commands()` gains, after `toggle-linked` (03/02), its preset row after `ToggleLinked`'s:

| id | command | Applies | menu |
| --- | --- | --- | --- |
| `go-to-folder` | `KeyCommand::GoToFolder` | `Anywhere` | `MenuPlace::new(MenuId::Go, 3, 0)`, no context |

```rust
// crates/engine/src/navigation/go_to.rs
/// What a Go to folder question was asked for: the panel and the folder relative paths start from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GoToAsk { pub(crate) panel: PanelId, pub(crate) folder: PathBuf }

/// Queues the question for `panel`: its folder proposed by `field_folder` (the text `proposal` instead when asked
/// again), the rule `TextRule::Folder { folder, home, roots: state.zones.disk_roots() }`, the suggestions the recent
/// folders of a disk zone as `field_folder` writes them, the first 10; `problem` preset under the field
/// (`with_problems`). After shutdown asks nothing.
pub(crate) fn ask_go_to(state: &mut State, panel: PanelId, proposal: Option<&str>, problem: Option<Text>)
    -> Result<(), CommandError>;

/// Under the lock, the answer: `expand_path` again with the ask's inputs, the zone `zone_at(path)`; no zone → asked
/// again with `outside-zones`; else `prepare(state, panel, Location { zone, path }, Arrival::GoneTo { text })`. A
/// listing that cannot be prepared (`Source(e)`) queues `OpenFailed { panel, reason: e.text() }`.
pub(crate) fn apply_go_to(state: &mut State, ask: &GoToAsk, reply: &Reply) -> Option<Prepared>;

/// Under the lock, in `end_listing`: the open of `GoneTo { text }` failed with `error`. `NotAFolder` → the parent of
/// the path prepared as `Arrival::Up { left: name }`, the cursor landing on its name (an `Opened` forgets a name to
/// land on in another folder; history and the recent folders take both alike); `NotFound` → asked again with `text`
/// and `core.field.problem.go-to.missing`; any other → `None` (an open's failure, as today).
pub(crate) fn gone_to_failed(state: &mut State, panel: PanelId, at: &Location, text: &str, error: SourceError)
    -> Option<GoneToFailure>;

pub(crate) enum GoneToFailure { Parent(Option<Prepared>), AskedAgain }

// crates/engine/src/zones.rs
/// The roots of the disk zones, mounted (`is_on_disk`, a root not empty).
pub(crate) fn disk_roots(&self) -> Vec<PathBuf>;

// crates/engine/src/questions.rs
Asker::GoTo(GoToAsk)   // asked_by → AskedBy::Dialog; may_ask → false, as Mask

// crates/engine/src/listing.rs
Arrival::GoneTo { text: String }
// is_users → true; Panel::user_open and Panel::asker_of treat it as Opened; prepare_listing makes the panel
// `Panel::loading` for it as for Opened; Panel::arrive as Opened; history and the recent folders record it as Opened.

// crates/engine/src/engine.rs
impl Engine {
    /// Asks Go to folder for `panel`, the panel's folder proposed as the field writes it.
    pub fn go_to_folder(&self, panel: PanelId) -> Result<(), CommandError>;
}
```

- **The answer** (`answer_as`): `Asker::GoTo(ask)` with a reply → `apply_go_to`; the `Prepared` is spawned by
  `spawn_prepared` after the lock and `send_events`, as a `SaveList`'s launch is. Cancel → nothing.
- **`end_listing`**: in 02/01's arm `Err(error)` with `Some(pending) = shown.abandon()`, a `pending.arrival` of `GoneTo
  { text }` with `NotAFolder` or `NotFound` goes to `gone_to_failed(state, panel, &pending.location, &text, error)`
  before 02/01's `history::missed` (which answers `Other` for it); no `OpenFailed` is queued; the panel is queued and
  the sort finished as today; `Parent(prepared)` is returned as `Step::Ended(prepared)` (it wins over a put-off refresh:
  it is the newer listing), `AskedAgain` ends as `Step::Ended(None)`. Every other error and arrival is as today.
- **IPC**: `go_to_folder(panel)` (`commands.rs`, `lib.rs`, `build.rs`, `allow-go-to-folder`, `COMMANDS.goToFolder`,
  `ipc/index.ts`: `goToFolder(panel)`); `use-keymap.ts`: `case 'go-to-folder'` → `goToFolder(active)`.
- **Keys**: `row(KeyCommand::GoToFolder, &[("g", SHIFT_COMMAND)], &[("g", SHIFT_COMMAND)])`.
- **The agent**: `CoreCall::GoToFolder` → `engine.go_to_folder(panel)`, `going_to = Some(panel)` on success,
  `End::Nothing`. `Player::answer` with `going_to = Some(panel)` and not Cancel ends with `End::GoneTo { panel }`: a
  `Ready` `PanelChanged` of `panel`, its `OpenFailed`, or a `QuestionAsked` (asked again). `going_to` is cleared by a
  Cancel and by an accepted answer after which no Go to folder question is shown (`peek().question` title
  `core.question.go-to.title`).
- **The UI's replay** of the sandbox: `effective` returns `null` for `go-to-folder`, and `coreOnly` is true for a case
  with a `key` step bound to it (its flow on screen is `go-to-folder.spec.ts`).

| Key | English |
| --- | --- |
| `core.command.go-to-folder.name` / `.description` | Go to folder… / Opens a folder by its path, typed or pasted. |
| `core.question.go-to.title` | Go to folder |
| `core.field.go-to.label` / `core.field.go-to.placeholder` | Folder / ~/Documents or /Volumes/… |
| `core.answer.go.label` | Go |
| `core.field.problem.go-to.empty` | Type a folder. |
| `core.field.problem.go-to.other-user` | Only your own home folder (~) is understood. |
| `core.field.problem.go-to.url` | Addresses of servers are not opened here yet. |
| `core.field.problem.go-to.outside-zones` | No disk of this Mac holds this path. |
| `core.field.problem.go-to.missing` | No folder at this path. |

## Tests

`crates/core/src/go_to.rs` (a table each), negative: `an_empty_text_is_refused` (also blanks),
`another_users_home_is_refused` (`~root`, `~root/x`), `a_url_is_refused` (`smb://s/x`, `file:///x`),
`dots_never_climb_above_the_root` (`/..`, `/a/../../b` → `/b`). Positive: `tilde_is_home` (`~`, `~/`, `~/Documents/`),
`a_relative_text_is_from_the_folder` (`docs`, `./docs`, `../x`, `.`), `an_absolute_text_is_itself` (trailing `/`
dropped, `//a` → `/a`), `a_folder_below_home_is_written_with_a_tilde` (`field_folder`: home → `~`, below → `~/a`,
elsewhere and off the startup disk → the whole path), `the_question_holds_the_proposal_all_selected` (title, field, Go
and Cancel, the default Go).

`crates/core/src/form.rs`, negative: `a_folder_rule_refuses_a_path_outside_every_root` (roots `/r`: `/etc` →
`outside-zones`), `a_folder_rule_says_each_problem_under_the_field`. Positive:
`a_folder_rule_takes_a_path_below_a_root`.

`crates/engine/tests/it/go_to.rs`, on `FakeFolderSource` (`home/docs/a.txt`, `home/docs/inner/`, `home/.hidden/b.txt`),
negative: `a_path_outside_every_zone_stays_in_the_dialog` (the answer `InvalidFields`, the question still shown, the
panel unchanged), `a_missing_path_asks_again_with_its_problem` (the text kept, the problem `go-to.missing`, no
`OpenFailed`, the panel at its folder), `a_denied_folder_fails_as_an_open` (`OpenFailed`, the dialog not asked again),
`cancel_changes_nothing`. Positive: `a_file_opens_its_folder_with_the_cursor_on_it`,
`a_folder_opens_and_is_in_the_history` (back after it returns), `tilde_and_a_relative_path_open_their_folders`,
`a_hidden_folder_typed_shows_its_contents` (with `show-hidden` off), `the_recent_folders_are_the_suggestions`.

`modules/hotkeys/src/presets.rs`: `the_classic_preset_is_the_table`, `the_mac_preset_is_the_table` with `⇧⌘G`.
`crates/control/src/player/calls/tests.rs`: `go_to_folder` plays. `crates/e2e/tests/it/agent/acts.rs`, negative:
`go_to_folder_refuses_a_path_outside_the_sandbox`; positive: `go_to_folder_is_answered_by_the_agent` (`run_command`
`go-to-folder`, then `answer` with `{ "folder": "~/docs" }`, the panel listed when the answer returns).

`fixtures/sandboxes/navigation.toml`, negatives first: "a path outside the sandbox stays in the dialog" (`/etc`),
"a missing path asks again with its text"; then "go to folder opens a folder by its path" (`~/g1/docs`), "a file's path
opens its folder with the cursor on it", "a relative path opens from the panel's folder". The commands through `key`
(`g` with `shift`, `command`), the dialogs through `answer` (`values = { folder = "…" }`).

`app/ui/e2e/go-to-folder.spec.ts` (mocked core, keyboard only), negative: "a refused path stays in the dialog with its
problem"; positive: "⇧⌘G asks, Enter sends the typed path" (one screenshot of the dialog). `use-keymap.test.tsx`:
`go-to-folder` sends `go_to_folder` for the active panel.

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-module-hotkeys -p commander-control -p
  commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read: `KeyCommand` gains
  `go-to-folder`
- `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff read: `navigation.json` gains the cases, the two menu bars gain Go
  to folder…, nothing else changes; then `npm run test:e2e:core`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only (look at it), then `npm run test:e2e:ui`

## Docs

`docs/architecture/README.md`, "Events and commands": `go_to_folder` (`panel`; the dialog is a question of the engine's
own, answered through `answer_question`); the arrival `GoneTo`. `docs/testing.md`, "Sandboxes": a dialog of the
engine's own answered with `answer` (`values = { folder = "~/x" }`).

## Commit

`feat(engine): go to a folder by its path`

## Pre-flight

- `TextRule` derives `PartialEq, Eq`: `PathBuf` keeps them. `refusal()` gains the arm; `TextRule::Folder` is never
  sent to the UI.
- A sandbox's startup disk is the sandbox's folder, so `/etc` is refused by the rule and nothing outside it is read.
- `expand_path` folds `..` textually: `/a/link/..` is `/a`, as a shell's `cd` without `-P` does; the listing then
  follows a link passed as the folder (`Pages::list`), never an entry.
- No `pending_open`: the `Pending` that `abandon` returns (02/01) holds the location and the arrival.
- The `go-to-folder` key opens a question; in the agent's run its `answer` is the tool `answer` (`AskedBy::Dialog`).
- A Go to folder of a panel that is not `Ready` (still loading its first listing) fails as any open of such a panel:
  `prepare_listing` makes it `Panel::loading` at the path, and its failure is the panel's.
