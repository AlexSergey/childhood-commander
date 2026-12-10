# 021/04/05 — The commands' IPC and editor

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** engine, app, ui, docs

The one IPC change of the user commands, whole in this commit: three commands from the UI into the engine
(`get_user_commands`, `edit_user_commands`, `run_user_command`), the new types in the bindings, the UI's `ipc/`
functions, the keymap's `run-user-command` command, the model of the commands' section (`useUserCommands`) and the
kit's `CommandsEditor`, drawn by the settings screen on the section of the module `commands` (its `SectionEditor` is
`commands`). The design: [`../00-design.md`](../00-design.md), "Implementation" ("The shell": commands; "The UI":
`ipc/`, `use-keymap.ts`, `use-user-commands.ts`, the kit; "Dictionary keys": the UI's); agent's call 13.

## Consumes

- 04/01: `UserCommand`, `UserCommandId`, `Arg`, `Placeholder`, `FolderArg`, `Output`, `Button`, `ButtonId`,
  `ButtonSymbol`; the refusal `command-not-applicable`.
- 04/03: `Engine::run_user_command`.
- 04/04: `Engine::user_commands`, `Engine::edit_user_commands`, `UserCommandsView { commands, placeholders }`,
  `UserCommandsEdit` (`SaveCommand`, `RemoveCommand`, `MoveCommand`), `UserCommandDraft`, `PlaceholderView`, the
  module `commands` registered (its section listed by its
  shown toggle).
- 01/06: `SettingSectionView.editor: Option<SectionEditor>` and `SectionEditor { Keys, Commands }`, set for the
  keymap's provider (`Keys`) where the engine builds the settings view; `useKeyEditor`'s rule for re-reading its page
  after `keymap-changed`.
- 01/07: the settings screen's editor slot (`app/ui/src/app/screen.tsx`: the `SettingsScreen`'s `editor` prop, drawn
  by `KeyEditorSlot` for a page whose `editor` is `keys`), `SettingsPageModel.editor`, the kit's `KeyEditor` as the
  model of a kit component of a section.
- 01/02 and 01/03: `KeyCommand` `{ kind: 'run-user-command', command }` in the bindings and the placeholder case for it
  in `commandFor`.
- The code as built: the shell's command pattern (`app/tauri/src/commands.rs`), `lib.rs`, `build.rs`,
  `capabilities/default.json`, `tests/bindings.rs` (`listed::<T>`), `tests/config.rs`; the UI's `ipc/`, `send`,
  `useCore`, the question model's way of putting a refusal's `fields` under their fields (`logic/question-model.ts`),
  `kit/contract.ts`, `themes/modern/index.ts`, `test/plain-kit/index.tsx`.

## Files

- `crates/engine/src/settings.rs` (`view`, where 01/06 sets `Keys`) — the section of the user commands' provider
  gets `editor: Some(SectionEditor::Commands)`; its test.
- `app/tauri/src/commands.rs` — `get_user_commands`, `edit_user_commands`, `run_user_command` and their tests;
  `app/tauri/src/lib.rs`, `app/tauri/build.rs`, `app/tauri/capabilities/default.json` — the three, after the last
  command an earlier step added (`allow-get-user-commands`, `allow-edit-user-commands`, `allow-run-user-command`).
- `app/tauri/tests/bindings.rs` — `listed::<Placeholder>`, `Arg`, `FolderArg`, `Output`, `UserCommand`,
  `UserCommandDraft`, `PlaceholderView`, `UserCommandsView`, `UserCommandsEdit` (each type its fields need first;
  `UserCommandId` is listed since 01/02; the button types come with 05/01).
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/ipc/commands.ts`, `app/ui/src/ipc/index.ts`, `app/ui/src/ipc/index.test.ts`.
- `app/ui/src/logic/models.ts` — the models below; `app/ui/src/logic/use-user-commands.ts` (new),
  `app/ui/src/logic/use-user-commands.test.tsx` (new); `app/ui/src/logic/index.ts` — the export.
- `app/ui/src/logic/use-keymap.ts` — `case 'run-user-command'`; `use-keymap.test.tsx`.
- `app/ui/src/kit/contract.ts` — `CommandsEditorProps`, `ThemeKit.CommandsEditor`.
- `app/ui/src/themes/modern/commands-editor.tsx` (new), `commands-editor.test.tsx` (new), its rules in
  `settings-screen.css`; `app/ui/src/themes/modern/index.ts` — the kit gains it.
- `app/ui/src/test/plain-kit/index.tsx` — `CommandsEditor`.
- `app/ui/src/app/screen.tsx` — `CommandsEditorSlot` (calls `useUserCommands`, draws `kit.CommandsEditor`), passed
  as the `SettingsScreen`'s `editor` when the page's editor is `commands`; `app/ui/src/app/screen.test.tsx`.
- `app/ui/src/locales/en.json` — the keys below.

## Produces

```rust
// app/tauri/src/commands.rs
/// The commands' page.
#[tauri::command(async)]
pub(crate) fn get_user_commands(engine: State<'_, Engine>) -> Result<UserCommandsView, Refusal>;
/// A change of the user commands.
#[tauri::command(async)]
pub(crate) fn edit_user_commands(engine: State<'_, Engine>, edit: UserCommandsEdit) -> Result<(), Refusal>;
/// Runs a user command on `panel`; returns once it has started.
#[tauri::command(async)]
pub(crate) fn run_user_command(engine: State<'_, Engine>, command: UserCommandId, panel: PanelId)
    -> Result<(), Refusal>;
```

```ts
// app/ui/src/ipc/commands.ts: editUserCommands: 'edit_user_commands', getUserCommands: 'get_user_commands',
// runUserCommand: 'run_user_command'
// app/ui/src/ipc/index.ts
export const getUserCommands = (): Promise<UserCommandsView> => call('getUserCommands');
export const editUserCommands = (edit: UserCommandsEdit): Promise<void> => call('editUserCommands', { edit });
export const runUserCommand = (command: UserCommandId, panel: PanelId): Promise<void> =>
  call('runUserCommand', { command, panel });

// app/ui/src/logic/use-keymap.ts, commandFor
case 'run-user-command': {
  return (): Promise<void> => runUserCommand(command.command, active);
}

// app/ui/src/logic/models.ts
/** A text the user edits, with the core's problem under it. */
export type DraftText = {
  readonly change: (value: string) => void;
  readonly problem: null | string;
  readonly value: string;
};
export type ArgModel =
  | { readonly kind: 'asked'; readonly label: string; readonly prompt: DraftText; readonly remove: () => void }
  | { readonly kind: 'placeholder'; readonly label: string; readonly remove: () => void }
  | { readonly kind: 'text'; readonly remove: () => void; readonly text: DraftText };
export type FolderChoice = 'active-folder' | 'fixed' | 'other-folder';
export type CommandDraftModel = {
  readonly addText: () => void;
  readonly args: readonly ArgModel[];
  /** The core's problem under the arguments (a blank prompt). */
  readonly argsProblem: null | string;
  readonly cancel: () => void;
  readonly folder: {
    readonly choice: FolderChoice;
    readonly choose: (choice: FolderChoice) => void;
    readonly path: DraftText;
  };
  readonly group: DraftText;
  readonly name: DraftText;
  readonly output: Output;
  /** Every placeholder of the core's page, each adding itself to the arguments. */
  readonly placeholders: readonly { readonly add: () => void; readonly label: string }[];
  readonly program: DraftText;
  readonly save: () => void;
  readonly setOutput: (output: Output) => void;
};
export type UserCommandRowModel = {
  readonly edit: () => void;
  readonly group: null | string;
  readonly id: UserCommandId;
  /** `null` for the last one. */
  readonly moveDown: (() => void) | null;
  /** `null` for the first one. */
  readonly moveUp: (() => void) | null;
  readonly name: string;
  readonly program: string;
  readonly remove: () => void;
};
export type UserCommandsModel = {
  readonly commands: readonly UserCommandRowModel[];
  /** Opens an empty draft (`id: null`, the active folder, hidden output). */
  readonly create: () => void;
  /** The command being edited; `null` when none. */
  readonly draft: CommandDraftModel | null;
  /** A refusal not under a field (a read-only settings file, a command gone), in the core's words. */
  readonly problem: null | string;
};

// app/ui/src/logic/use-user-commands.ts
/** The commands' section: `getUserCommands` on mount and after each `keymap-changed` (the core sends it after every
 * edit); `null` until the page arrives. */
export const useUserCommands = (): UserCommandsModel | null;

// app/ui/src/kit/contract.ts
export type CommandsEditorProps = { readonly model: UserCommandsModel };
// ThemeKit gains: readonly CommandsEditor: ComponentType<CommandsEditorProps>;
```

- `save` sends `editUserCommands({ kind: 'save-command', command: draft })` with the draft as the core's
  `UserCommandDraft` (each text argument a `literal`, each placeholder its `Placeholder`, an asked one `{ kind:
  'asked', prompt }`); accepted → the draft closes; refused `invalid-fields` → each problem under its field by id
  (`name`, `program`, `args`, `folder`), the draft kept; any other refusal → `problem`, the draft kept.
- `edit` opens the row's command as a draft (its id kept); `remove` sends `remove-command`; `moveUp` / `moveDown` send
  `move-command` with the index before or after.
- No rule of the core is repeated in the UI: the UI never checks a path or a name itself.
- The modern `CommandsEditor`: the list (name, program, a group shown as `Submenu: <group>`, Edit, Move up, Move down,
  Remove as buttons with their labels), New command, and the draft as a form: Name, Program, Submenu, the arguments
  as an ordered list (a text field per text, a label per placeholder, a prompt field per asked one, Remove each), Add
  text and Add a placeholder (a menu of the placeholders' labels), Run in (three radio choices, a path field for
  This folder), Output (two radio choices), Save and Cancel; every control reachable by Tab, every text from a
  dictionary. A hint line under the arguments list (`ui.commands.args-hint`) advises a literal `--` before the name
  placeholders and the path placeholders in preference, because a name such as `-rf` is read as an option by many
  programs (the app builds no shell line and the question shows the arguments, so it does not forbid it).

## Dictionary keys

The UI's (`app/ui/src/locales/en.json`), the design's and the ones the editor needs besides:

| Key                              | English                     |
| -------------------------------- | --------------------------- |
| `ui.commands.new`                | New command                 |
| `ui.commands.name`               | Name                        |
| `ui.commands.program`            | Program                     |
| `ui.commands.args`               | Arguments                   |
| `ui.commands.args-hint`          | A name that starts with “-” is read as an option by many programs: put a literal -- before name placeholders, or use the path placeholders. |
| `ui.commands.add-text`           | Add text                    |
| `ui.commands.add-placeholder`    | Add a placeholder           |
| `ui.commands.prompt`             | Question                    |
| `ui.commands.folder`             | Run in                      |
| `ui.commands.folder.active`      | This panel's folder         |
| `ui.commands.folder.other-panel`  | The other panel's folder    |
| `ui.commands.folder.fixed`       | This folder                 |
| `ui.commands.output`             | Output                      |
| `ui.commands.output.hidden`      | Hidden                      |
| `ui.commands.output.shown`       | Shown in a window           |
| `ui.commands.group`              | Submenu                     |
| `ui.commands.group.shown`        | Submenu: {group}            |
| `ui.commands.save`               | Save                        |
| `ui.commands.cancel`             | Cancel                      |
| `ui.commands.edit`               | Edit                        |
| `ui.commands.remove`             | Remove                      |
| `ui.commands.up`                 | Move up                     |
| `ui.commands.down`               | Move down                   |
| `ui.commands.none`               | No commands yet.            |

## Tests

- `crates/engine` (the settings view's test), positive `the_commands_section_shows_the_commands_editor`.
- `app/tauri/src/commands.rs`, negative `run_user_command_refuses_an_unknown_command` (`unknown-command`),
  `edit_user_commands_refuses_an_invalid_command_under_its_fields` (`invalid-fields`, `program`); positive
  `get_user_commands_lists_the_placeholders`, `edit_user_commands_saves_a_command` (then
  `get_user_commands` holds it with id 1).
- `app/ui/src/ipc/index.test.ts`, positive `sends get_user_commands`, `sends edit_user_commands with the edit`, `sends
  run_user_command with the command and the panel`.
- `app/ui/src/logic/use-user-commands.test.tsx`, negative `a refused save puts each problem under its field and
  keeps the draft`, `a read-only file is the section's problem and the draft stays`, `the first command cannot move
  up and the last cannot move down`; positive `lists the commands of the page`, `a new draft is saved with a null id`,
  `texts, placeholders and an asked prompt keep their order in the saved draft`, `a fixed folder is sent with its
  path`, `move up sends move-command with the index before`, `remove sends remove-command`, `the page is read again
  after keymap-changed`.
- `app/ui/src/logic/use-keymap.test.tsx`, negative `sends nothing for a user command's key while paused`; positive `a
  key bound to a user command sends run_user_command on the active panel`.
- `app/ui/src/themes/modern/commands-editor.test.tsx`, negative `with no command it says so`, `a field's problem is
  shown under it and the field is aria-invalid`; positive `lists each command with its buttons`, `the draft's fields
  are labelled`, `Add a placeholder lists the placeholders' labels`, `Tab reaches every control in order`, `the
  arguments hint advises a literal -- and the path placeholders`.
- `app/ui/src/app/screen.test.tsx`, positive `the commands section draws the commands editor after its rows`.

## Checks

- `cargo nextest run -p commander-engine -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/ipc src/logic src/themes/modern src/app src/i18n` (in `app/ui`), `npm run lint:ts`,
  `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (every screenshot unchanged: the settings screens of the screenshots are the fixtures'
  sections, which hold no `commands` editor)

## Docs

- `docs/architecture/README.md`: "Events and commands" — `get_user_commands`, `edit_user_commands`,
  `run_user_command` and the count; "UI" — the kit's `CommandsEditor`, drawn on the commands' section;
  `useUserCommands`.

## Commit

`feat(app): user commands over the IPC and their editor`

## Pre-flight

- The page and the edits that cross the IPC here are 04/04's (commands and placeholders, three command edits); the
  button types, `RunnableView` and the button edits enter the bindings with 05/01, which regenerates them again.
- The command count after this step is twenty-eight (`find_commands`, 05/03, is the twenty-ninth).
- The UI checks no path and no name: every refusal is the core's `invalid-fields`, shown under its field.
