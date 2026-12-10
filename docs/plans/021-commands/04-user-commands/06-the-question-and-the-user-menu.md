# 021/04/06 — The question and the user menu

**Status:** ✅ approved · **Version:** 0.1.0 · **Date:** 2026-12-10 · **Modules:** ui, e2e, docs

F2 (classic) and ⇧⌘U pop the user menu up at the active panel, through plan 02's native popup; a chosen command runs
as its key would (`runCommand` → `run_user_command`). The program question, drawn by every kit since 04/01, gets its
screenshot, and the whole flow is played end to end with the keyboard: a command made on the commands' section, F2,
the first run's question, a second run without it. The design: [`../00-design.md`](../00-design.md), "User commands
and the user menu", "Implementation" ("The UI": `use-keymap.ts`; "End to end": `user-commands.spec.ts`,
`screens.spec.ts`); agent's calls 13, 18.

## Consumes

- 04/01: the program question's body in the bindings and its drawing in both kits; `programQuestion()`
  (`app/ui/src/test/questions.ts`).
- 04/03: `snapshot.menu.user` (the user menu's items, `RunUserCommand` each, a group as a submenu).
- 04/05: `runUserCommand`, `getUserCommands`, `editUserCommands`, `useUserCommands`, the kit's `CommandsEditor` on
  the commands' section, `commandFor`'s `run-user-command`.
- 02/03 and 02/04: `useKeymap`'s `menu: NativeMenuApi` (`menu.popup(items, point: MenuPoint)`), `menu-activated`
  through `runCommand`; `panelAnchor(panel)` (`logic/panel-anchor.ts`), the anchor F9 (`show-menu`) uses; the
  placeholder case `commandFor` has for `user-menu` (01/02).
- 01/04: F2 and ⇧⌘U bound to `user-menu` in the classic preset, ⇧⌘U in the Mac preset (the e2e fixtures' `KEYMAP`).
- The e2e as built: `core-mock.ts` (`answering`, `refusing`, `coreCalls`, `pushEvent`), `open-browse.ts`,
  `fixtures/browse.ts`, `fixtures/questions.ts` (`asked`, `closed`, `questions`, `titles`), `screens.spec.ts`'s
  "questions" list, the settings screen's e2e helpers (`settings.spec.ts`).

## Files

- `app/ui/src/logic/use-keymap.ts` — `case 'user-menu'`; `app/ui/src/logic/use-keymap.test.tsx`.
- `app/ui/e2e/fixtures/questions.ts` — `questions.program` (`programQuestion()`), `titles.program: 'Run “Write
  args”?'`, its words in the asking dictionary.
- `app/ui/e2e/fixtures/browse.ts` — a `menu` of the snapshot with a user menu of two commands (`Write args`, and
  `Note` in the submenu `Tools`), for the specs that need it (`browseSnapshot`'s option).
- `app/ui/e2e/user-commands.spec.ts` (new) — below.
- `app/ui/e2e/screens.spec.ts` — `['question-program', 'program', titles.program]` in the "questions" list;
  `app/ui/e2e/screenshots/screens.spec.ts/modern/question-program-{chromium,webkit}.png` (new, looked at before the
  commit).

## Produces

```ts
// app/ui/src/logic/use-keymap.ts, commandFor
case 'user-menu': {
  const items = snapshot.menu.user;

  return items.length === 0
    ? null
    : (): Promise<void> => {
        menu.popup(items, panelAnchor(active));

        return Promise.resolve();
      };
}
```

`panelAnchor` is the anchor F9 pops the bar up at (02/04). An empty user menu pops nothing up: the
key does nothing, as a key with nothing to act on does.

## Tests

- `app/ui/src/logic/use-keymap.test.tsx`, negative `F2 with no user command pops nothing up`, `F2 while paused does
  nothing`; positive `F2 pops the user menu up at the active panel` (`popup_menu` with the resolved items: `Write
  args`, then the submenu `Tools`).
- `app/ui/e2e/user-commands.spec.ts` (the snapshot's user menu from `fixtures/browse.ts`; `runUserCommand` answered
  per test), `describe('negative cases')`: `Escape at the first run's question runs nothing` (the program question
  shown, Escape → `answer_question` with `cancel`, the dialog gone, no second `run_user_command`), `a command that
  cannot run here is said in the core's words` (`runUserCommand` refused `command-not-applicable` → the notice line
  says “Write args” needs an item that is not here.), `the question's default is Cancel` (Enter → `cancel`);
  `describe('positive cases')`: `a command is made on the commands' section with the keyboard only` (⌘, opens the
  settings, the Commands section reached by the keyboard, New command, Name `Write args`, Program
  `/Users/me/bin/write-args.sh`, Add a placeholder → The path under the cursor, Save → `edit_user_commands` with
  `{ kind: 'save-command', command: { id: null, name: 'Write args', program: '/Users/me/bin/write-args.sh', args:
  [{ kind: 'placeholder', placeholder: { kind: 'cursor-path' } }], folder: { kind: 'active-folder' }, output:
  'hidden', group: null } }`), `F2 pops the user menu up` (`popup_menu` with `Write args` and the submenu `Tools`),
  `choosing a command asks the first run's question` (the mock pushes `menu-activated` with the `p:` id of that command
  → `run_user_command`
  with `{ command: 1, panel: 'left' }`, answered by `asked(questions.program)` → the dialog titled “Run “Write
  args”?”, the program, each argument on its line, the folder; R → `answer_question` with `confirm`), `the second
  run asks nothing` (`run_user_command` answered with no event → no dialog).
- `app/ui/e2e/screens.spec.ts`: `question-program looks the same`.

## Checks

- `npx vitest run src/logic` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:update --workspace app/ui` for the new screenshot only (look at both images), then
  `npm run test:e2e:ui` (every other screenshot unchanged)

## Docs

- `docs/architecture/README.md`, "UI": F2 pops the user menu up natively from the snapshot's `menu.user`; the
  program question's body; "Menus": the user menu's place in Commands.
- `docs/testing.md`: the e2e `user-commands.spec.ts` and the screenshot `question-program`.

## Commit

`feat(ui): F2 pops the user menu up, a user command played end to end`
