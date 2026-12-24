import { expect, type Locator, type Page, test } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import type {
  Event,
  FieldView,
  Modifier,
  ModuleView,
  PanelId,
  QuestionView,
  Text,
  ZoneView,
} from '../src/ipc/bindings.generated';

import { formatDateTime } from '../src/i18n/format';
import { translate, translateText } from '../src/i18n/translate';
import { COMMANDS } from '../src/ipc';
import { sizeText } from '../src/logic/size-text';
import { unansweredCalls } from './core-mock';
import { dictionary } from './fixtures/browse';
import { argsOf, commandNames, openBrowse } from './open-browse';
import {
  caseAnswers,
  caseSnapshot,
  coreOnly,
  effective,
  keyCall,
  listedAgain,
  playable,
  questionBefore,
  rowsAfter,
  rowsIn,
  type SandboxCase,
  sandboxCases,
  type SandboxPanelStep,
  type SandboxStep,
  zoneNamed,
} from './sandbox-cases';

// Every case of fixtures/sandboxes/golden/*.json, played as a person would on the core's own answers.

// The page runs in UTC (playwright.config.ts): the dates formatted here are in UTC too.
process.env.TZ = 'UTC';

// Tall enough for every row of a case file's `home` (one folder per case) to be drawn and compared.
test.use({ viewport: { height: 1600, width: 1200 } });

const words = dictionary();
const ui = JSON.parse(
  readFileSync(fileURLToPath(new URL('../src/locales/en.json', import.meta.url)), 'utf8'),
) as Record<string, string>;

const regionOf = (page: Page, panel: PanelId): Locator =>
  page.getByRole('region', { name: ui[panel === 'left' ? 'ui.kit.panel-left' : 'ui.kit.panel-right'] ?? panel });

const rowsOf = (page: Page, panel: PanelId): Locator => regionOf(page, panel).getByRole('option');

const escaped = (name: string): string => name.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&');

const rowNamed = (page: Page, panel: PanelId, name: string): Locator =>
  rowsOf(page, panel).filter({
    has: page.locator('.mk-entry-name', { hasText: new RegExp(`^${escaped(name)}$`, 'u') }),
  });

const nameOf = (text: Text): string => {
  const name = text.args.name;

  return name?.kind === 'text' ? name.value : (words[text.key] ?? text.key);
};

type Row = SandboxCase['folders'][string][number];

// The rows of `folder` as the screen shows them: names, sizes and dates, as the UI formats them.
const expectFolder = (page: Page, sandboxCase: SandboxCase, panel: PanelId, folder: string): Promise<void> =>
  expectShown(page, panel, rowsIn(sandboxCase, folder));

const expectShown = async (page: Page, panel: PanelId, rows: readonly Row[]): Promise<void> => {
  const rowLocator = rowsOf(page, panel);

  await expect(rowLocator.locator('.mk-entry-name')).toHaveText(rows.map((row) => row.name));
  await expect(rowLocator.locator('.mk-cell-size')).toHaveText(
    rows.map((row) => sizeText(row.size, { locale: 'en', t: (key, args) => translate(ui, 'en', key, args) })),
  );
  await expect(rowLocator.locator('.mk-cell-date')).toHaveText(
    rows.map((row) => (row.modified === null ? '' : formatDateTime(row.modified, 'en'))),
  );
};

// The rows a step's panel shows after it.
const expectRows = (page: Page, sandboxCase: SandboxCase, step: SandboxPanelStep): Promise<void> =>
  expectShown(page, step.panel, rowsAfter(sandboxCase, step));

// A command the page sent after the `before` ones: an earlier click's command cannot satisfy it.
const expectSent = async (page: Page, before: number, command: string): Promise<void> => {
  await expect.poll(async () => (await commandNames(page)).slice(before)).toContain(command);
};

const unselected = (): RegExp => {
  const forms = ['core.panel.summary.one', 'core.panel.summary.other'].map((key) =>
    escaped(words[key] ?? key)
      .replace('\\{count\\}', '\\d+')
      .replace('\\{selected\\}', '0'),
  );

  return new RegExp(`^(${forms.join('|')})$`, 'u');
};

const actionLabel = (sandboxCase: SandboxCase, action: string): string => {
  const view = sandboxCase.actions.find((candidate) => candidate.id === action);

  if (view === undefined) {
    throw new Error(`The case "${sandboxCase.name}" has no action "${action}"`);
  }

  return words[view.name.key] ?? view.name.key;
};

const expectView = async (page: Page, content: ModuleView): Promise<void> => {
  const dialog = page.getByRole('dialog', { name: nameOf(content.title) });

  await expect(dialog).toBeVisible();

  if (content.body.kind === 'text') {
    await expect(dialog).toContainText(words[content.body.text.key] ?? content.body.text.key);
  } else if (content.body.kind === 'list') {
    for (const item of content.body.items) {
      await expect(dialog).toContainText(nameOf(item.text));
    }
  }
};

// The core's words for why the step failed: its refusal, or the reason of an `open-failed`, `action-failed`,
// `zone-act-failed` or `linked-changed` event.
const failureOf = (step: SandboxStep): null | Text => {
  if (step.refusal !== null) {
    return step.refusal.text;
  }
  for (const event of step.events) {
    if (event.type === 'open-failed' || event.type === 'action-failed' || event.type === 'zone-act-failed') {
      return event.reason;
    }
    if (event.type === 'linked-changed' && event.reason !== null) {
      return event.reason;
    }
  }

  return null;
};

const expectNotice = async (page: Page, said: null | Text): Promise<void> => {
  if (said !== null) {
    // Beside the outcome of an operation that ended, which is a status too.
    await expect(page.getByRole('status').filter({ hasText: translateText(words, 'en', said) })).toBeVisible();
  }
};

const wordsOf = (text: Text): string => translateText(words, 'en', text);

// The outcome of the operation a step ended: in the frame's status, its summary, its reason and its lines behind
// Details; or, when the core says so, in a dialog titled by the summary with its lines, closed by Enter as a person
// would, so the next step finds the keys.
const expectOutcome = async (page: Page, finished: Extract<Event, { type: 'operation-finished' }>): Promise<void> => {
  const { display, outcome, summary } = finished;
  const lines = [
    ...(outcome.kind === 'failed' || outcome.kind === 'refused' ? [outcome.reason] : []),
    ...(outcome.kind === 'refused' ? [] : outcome.report.lines.map((line) => line.text)),
  ];

  if (display === 'dialog') {
    const dialog = page.getByRole('alertdialog', { name: wordsOf(summary) });

    await expect(dialog).toBeVisible();
    for (const line of lines) {
      await expect(dialog.getByText(wordsOf(line), { exact: true })).toBeVisible();
    }
    await page.keyboard.press('Enter');
    await expect(dialog).toBeHidden();

    return;
  }

  const shown = page.getByRole('status').filter({ hasText: wordsOf(summary) });

  await expect(shown).toBeVisible();
  if (outcome.kind === 'failed' || outcome.kind === 'refused') {
    await expect(shown).toContainText(wordsOf(outcome.reason));
  }
  if (outcome.kind === 'refused' || outcome.report.lines.length === 0) {
    return;
  }

  const details = shown.locator('details');

  if ((await details.getAttribute('open')) === null) {
    await details.getByText(ui['ui.outcome.lines'] ?? 'ui.outcome.lines', { exact: true }).click();
  }
  for (const line of outcome.report.lines) {
    await expect(details.getByText(wordsOf(line.text), { exact: true })).toBeVisible();
  }
};

// What a tab says under the tabs: what its volume is on, that it is read only, why it cannot be used now.
const describedBy = (zone: ZoneView): string =>
  [
    zone.volume === null ? null : wordsOf(zone.volume.what),
    zone.volume?.readOnly === true ? (ui['ui.zone.read-only'] ?? 'ui.zone.read-only') : null,
    zone.notice === null ? null : wordsOf(zone.notice),
  ]
    .filter((line) => line !== null)
    .join(' ');

// The tabs of both panels, after a step in which a place came, went or changed: the places the core sent last, each
// one that cannot be used now saying why.
const expectZones = async (page: Page, step: SandboxStep): Promise<void> => {
  const changed = step.events.findLast((event) => event.type === 'zones-changed');

  if (changed === undefined) {
    return;
  }
  for (const panel of ['left', 'right'] as const) {
    const tabs = regionOf(page, panel).getByRole('tab').and(page.locator('[data-zone]'));

    await expect(tabs).toHaveCount(changed.zones.length);
    for (const [index, zone] of changed.zones.entries()) {
      await expect(tabs.nth(index)).toHaveAccessibleName(zone.name);
      await expect(tabs.nth(index)).toHaveAccessibleDescription(describedBy(zone));
    }
  }
};

// The favourites' tabs of both panels after a step that changed them, and the notice that names the ones removed.
const expectFavourites = async (page: Page, step: SandboxStep): Promise<void> => {
  const changed = step.events.findLast((event) => event.type === 'favourites-changed');

  if (changed === undefined) {
    return;
  }
  for (const panel of ['left', 'right'] as const) {
    const tabs = regionOf(page, panel).getByRole('tab').and(page.locator('[data-favourite]'));

    await expect(tabs).toHaveText(changed.favourites.tabs.map((tab) => tab.name));
  }
  await expectNotice(page, changed.removed);
};

// The tab of the place each panel shows: the one named `zone`, or the startup disk, the first.
const expectCurrent = async (page: Page, panel: PanelId, zone: string | undefined): Promise<void> => {
  const tabs = regionOf(page, panel).getByRole('tab');

  await expect(
    zone === undefined ? tabs.first() : tabs.and(page.getByRole('tab', { exact: true, name: zone })),
  ).toHaveAttribute('aria-selected', 'true');
};

// What a run or an answer brought: the operation's outcome when it ended, the places, the rows of each panel listed
// again.
const expectEnded = async (page: Page, step: SandboxStep): Promise<void> => {
  const finished = step.events.find(
    (event): event is Extract<Event, { type: 'operation-finished' }> => event.type === 'operation-finished',
  );

  if (finished !== undefined) {
    await expectOutcome(page, finished);
  }
  await expectZones(page, step);
  await expectFavourites(page, step);
  for (const [panel, listing] of listedAgain(step)) {
    await expectShown(page, panel, listing.rows);
    await expectCurrent(page, panel, listing.zone);
  }
};

// The dialog of a question: named by its title, an `alertdialog` when it states a danger.
const dialogOf = (page: Page, question: QuestionView): Locator =>
  page.getByRole(question.danger === null ? 'dialog' : 'alertdialog', { name: wordsOf(question.title) });

// A question's dialog on the screen with the core's words, the notes and the two names of a conflict among them, and
// its fields, each found by its label.
const expectQuestion = async (page: Page, question: QuestionView): Promise<void> => {
  const dialog = dialogOf(page, question);
  const { body } = question;
  const notes = body.kind === 'delete' || body.kind === 'transfer' ? body.notes : [];
  const names = body.kind === 'conflict' ? [body.existing.name, body.incoming.name] : [];

  await expect(dialog).toBeVisible();
  for (const said of [...(question.message === null ? [] : [question.message]), ...notes].map(wordsOf)) {
    await expect(dialog.getByText(said, { exact: true })).toBeVisible();
  }
  for (const name of names) {
    await expect(dialog.getByText(name, { exact: true }).first()).toBeVisible();
  }
  for (const field of question.fields) {
    const label = wordsOf(field.label);

    if (field.kind.kind === 'check') {
      await expect(dialog.getByRole('switch', { name: label })).toBeVisible();
    } else if (field.kind.kind === 'choice') {
      for (const option of field.kind.options) {
        await expect(dialog.getByRole('radio', { exact: true, name: wordsOf(option.label) })).toBeVisible();
      }
    } else {
      await expect(dialog.getByLabel(label, { exact: true })).toBeVisible();
    }
  }
};

const askedIn = (step: SandboxStep): null | QuestionView =>
  step.events.findLast((event) => event.type === 'question-asked')?.question ?? null;

const fieldOf = (question: QuestionView, id: string): FieldView => {
  const field = question.fields.find((candidate) => candidate.id === id);

  if (field === undefined) {
    throw new Error(`The question has no field "${id}"`);
  }

  return field;
};

// A value put into its field by the keyboard: the field found by its label, as a person finds it.
const fill = async (
  page: Page,
  dialog: Locator,
  question: QuestionView,
  id: string,
  value: boolean | string,
): Promise<void> => {
  const field = fieldOf(question, id);
  const label = wordsOf(field.label);

  if (field.kind.kind === 'text' || field.kind.kind === 'secret') {
    const input = dialog.getByLabel(label, { exact: true });

    await input.focus();
    await input.selectText();
    await (value === '' ? page.keyboard.press('Backspace') : input.pressSequentially(String(value)));
  } else if (field.kind.kind === 'choice') {
    const option = field.kind.options.find((candidate) => candidate.value === value);

    if (option === undefined) {
      throw new Error(`The field "${id}" has no option "${String(value)}"`);
    }
    await dialog.getByRole('radio', { exact: true, name: wordsOf(option.label) }).focus();
    await page.keyboard.press('Space');
  } else if (field.kind.on !== value) {
    await dialog.getByRole('switch', { name: label }).focus();
    await page.keyboard.press('Space');
  }
};

// The answer by the keyboard: the values typed, then Escape for Cancel or Enter on the default answer's button.
const answer = async (
  page: Page,
  sandboxCase: SandboxCase,
  step: Extract<SandboxStep, { readonly do: 'answer' }>,
): Promise<void> => {
  const question = questionBefore(sandboxCase, step);
  const dialog = dialogOf(page, question);
  const before = (await commandNames(page)).length;

  if (!playable(sandboxCase, step)) {
    // The core refused an answer the question does not offer: the screen has no button for it, and the question
    // stays.
    expect(step.refusal).not.toBeNull();
    await expect(dialog).toBeVisible();

    return;
  }

  for (const [id, value] of Object.entries(step.values)) {
    await fill(page, dialog, question, id, value);
  }
  if (step['for-all'] && question.forAll !== null) {
    await dialog.getByRole('checkbox', { name: wordsOf(question.forAll.label) }).focus();
    await page.keyboard.press('Space');
  }
  if (step.answer === 'cancel') {
    await page.keyboard.press('Escape');
  } else {
    const offered = question.answers.find((candidate) => candidate.key === step.answer);

    if (offered === undefined) {
      throw new Error(`The question does not offer "${step.answer}"`);
    }
    await dialog.getByRole('button', { exact: true, name: wordsOf(offered.label) }).focus();
    await page.keyboard.press('Enter');
  }
  await expectSent(page, before, 'answer_question');
  const sent = (await argsOf(page, 'answer_question')).at(-1);

  expect(sent).toMatchObject({ answer: step.answer, forAll: step['for-all'] });
  if (step.answer !== 'cancel') {
    // What was typed is what went to the core, field by field.
    for (const [id, value] of Object.entries(step.values)) {
      expect((sent as { values: unknown[] }).values).toContainEqual(
        expect.objectContaining({ field: id, value: expect.objectContaining({ value }) }),
      );
    }
  }

  if (step.refusal !== null) {
    for (const problem of step.refusal.fields) {
      const input = dialog.getByLabel(wordsOf(fieldOf(question, problem.field).label), { exact: true });

      await expect(input).toHaveAttribute('aria-invalid', 'true');
      await expect(dialog.getByText(wordsOf(problem.text))).toBeVisible();
    }
    await expect(dialog).toBeVisible();

    return;
  }
  const shown = step.events.find((event) => event.type === 'module-shows');
  const asked = askedIn(step);

  if (asked !== null) {
    await expectQuestion(page, asked);
  } else if (shown === undefined) {
    // The end of an operation may come in a dialog of its own, which `expectEnded` reads and closes.
    const isToldInDialog = step.events.some(
      (event) => event.type === 'operation-finished' && event.display === 'dialog',
    );

    await expect(isToldInDialog ? dialog : page.getByRole('dialog').or(page.getByRole('alertdialog'))).toHaveCount(0);
  } else {
    await expectView(page, shown.content);
  }
  await expectEnded(page, step);
};

// What the core answered to a mask key: the mask dialog it asked.
const expectMask = async (page: Page, before: number, step: SandboxStep): Promise<void> => {
  await expectSent(page, before, 'select_by_mask');
  await expectNotice(page, failureOf(step));
  const asked = askedIn(step);

  if (asked !== null) {
    await expectQuestion(page, asked);
  }
};

// `+` or `-` as a person presses it, then what the core answered.
const pressMask = async (page: Page, key: string, before: number, step: SandboxStep): Promise<void> => {
  await page.keyboard.press(key);
  await expectMask(page, before, step);
};

// What a run brought: the module's view or the question shown, the failure, the operation's end.
const expectRan = async (page: Page, step: SandboxStep): Promise<void> => {
  const shown = step.events.find((event) => event.type === 'module-shows');
  const asked = askedIn(step);

  if (shown !== undefined) {
    await expectView(page, shown.content);
  }
  if (asked !== null) {
    await expectQuestion(page, asked);
  }
  await expectNotice(page, failureOf(step));
  await expectEnded(page, step);
};

const MODIFIER_KEYS: Readonly<Record<Modifier, string>> = {
  command: 'Meta',
  control: 'Control',
  option: 'Alt',
  shift: 'Shift',
};

// The chord as Playwright writes it: `Shift+Meta+n`.
const chordOf = (key: string, modifiers: readonly Modifier[]): string =>
  [...modifiers.map((modifier) => MODIFIER_KEYS[modifier]), key].join('+');

// What the core answered to a chord whose command has no step of its own: the call was sent, and its folder, its
// question, its link or its failure is on the screen.
const expectKeyCall = async (
  page: Page,
  sandboxCase: SandboxCase,
  step: Extract<SandboxStep, { readonly do: 'key' }>,
  before: number,
): Promise<void> => {
  const called = keyCall(sandboxCase, step);

  if (called === undefined) {
    return;
  }

  await expectSent(page, before, COMMANDS[called.call]);
  await expectNotice(page, failureOf(step));
  if (called.lists) {
    await expectRows(page, sandboxCase, step);
  }
  const asked = askedIn(step);

  if (asked !== null) {
    await expectQuestion(page, asked);
  }
  const link = step.events.findLast((event) => event.type === 'linked-changed');

  if (link !== undefined) {
    for (const panel of ['left', 'right'] as const) {
      await expect(regionOf(page, panel).getByText(ui['ui.panel.linked'] ?? 'ui.panel.linked')).toHaveCount(
        link.linked ? 1 : 0,
      );
    }
  }
};

// What the core answered to the chord, as the screen shows it, by the step of the command the chord is bound to.
const expectKey = async (
  page: Page,
  sandboxCase: SandboxCase,
  step: Extract<SandboxStep, { readonly do: 'key' }>,
  before: number,
): Promise<void> => {
  const effect = effective(sandboxCase, step);

  if (effect === null) {
    await expectKeyCall(page, sandboxCase, step, before);

    return;
  }

  switch (effect.do) {
    case 'activate': {
      await expectSent(page, before, 'activate_panel');
      break;
    }
    case 'allow-access':
    case 'answer':
    case 'bind':
    case 'command':
    case 'filter':
    case 'key':
    case 'open-zone':
    case 'pick':
    case 'plug':
    case 'plug-disk':
    case 'quick-search':
    case 'reset-keys':
    case 'run-command':
    case 'save-command':
    case 'setting':
    case 'unbind':
    case 'unlock':
    case 'unplug':
    case 'unplug-disk':
    case 'view':
    case 'zone-act': {
      break;
    }
    case 'cursor': {
      await expectSent(page, before, 'move_cursor');
      break;
    }
    case 'open':
    case 'parent': {
      await expectNotice(page, failureOf(effect));
      await expectRows(page, sandboxCase, effect);
      break;
    }
    case 'run': {
      await expectRan(page, effect);
      break;
    }
    case 'select': {
      await expectSent(page, before, 'select');
      await expectNotice(page, failureOf(effect));
      break;
    }
    case 'select-by-mask':
    case 'unselect-by-mask': {
      await expectMask(page, before, effect);
      break;
    }
  }
};

// An eject as a person gives it: the key `⌘E` when the panel shows the zone and is the one the mocked core keeps active
// (the left one), else the tab's own button. The zone is the one the core sent, and the failure or the places it sent
// after are on the screen. A question that is shown is modal: nothing can be pressed.
const ejectZone = async (
  page: Page,
  sandboxCase: SandboxCase,
  step: Extract<SandboxStep, { readonly do: 'zone-act' }>,
): Promise<void> => {
  if (!playable(sandboxCase, step)) {
    await expect(page.getByRole('dialog').or(page.getByRole('alertdialog'))).toBeVisible();

    return;
  }
  const before = (await commandNames(page)).length;
  const tab = regionOf(page, step.panel).getByRole('tab', { exact: true, name: step.zone });
  const isShown = (await tab.getAttribute('aria-selected')) === 'true';

  if (isShown && step.panel === 'left') {
    await page.keyboard.press('Meta+e');
  } else {
    await regionOf(page, step.panel)
      .getByTitle(translate(ui, 'en', 'ui.zone.eject', { name: { kind: 'text', value: step.zone } }))
      .click();
  }
  await expectSent(page, before, 'act_on_zone');
  expect((await argsOf(page, 'act_on_zone')).at(-1)).toEqual({
    act: step.act,
    zone: zoneNamed(sandboxCase, step.zone).id,
  });
  await expectNotice(page, failureOf(step));
  await expectEnded(page, step);
  await expectCurrent(page, step.panel, step.folderZone);
  await expectRows(page, sandboxCase, step);
};

const play = async (page: Page, sandboxCase: SandboxCase, step: SandboxStep): Promise<void> => {
  const before = (await commandNames(page)).length;
  const failure = failureOf(step);

  switch (step.do) {
    case 'activate': {
      await regionOf(page, step.panel).click();
      await expectSent(page, before, 'activate_panel');
      break;
    }
    case 'allow-access':
    case 'bind':
    case 'command':
    case 'filter':
    case 'pick':
    case 'plug':
    case 'plug-disk':
    case 'quick-search':
    case 'reset-keys':
    case 'run-command':
    case 'save-command':
    case 'setting':
    case 'unbind':
    case 'unlock':
    case 'unplug':
    case 'unplug-disk':
    case 'view': {
      throw new Error('A step only the core can play: the case is not replayed');
    }
    case 'unselect-by-mask': {
      await pressMask(page, 'Minus', before, step);
      break;
    }
    case 'answer': {
      await answer(page, sandboxCase, step);
      break;
    }
    case 'cursor': {
      await rowNamed(page, step.panel, step.name).click();
      await expectSent(page, before, 'move_cursor');
      await expectRows(page, sandboxCase, step);
      break;
    }
    case 'key': {
      await page.keyboard.press(chordOf(step.key, step.modifiers));
      await expectKey(page, sandboxCase, step, before);
      break;
    }
    case 'open': {
      await rowNamed(page, step.panel, step.name).dblclick();
      await expectNotice(page, failure);
      await expectRows(page, sandboxCase, step);
      break;
    }
    case 'open-zone': {
      const zone = zoneNamed(sandboxCase, step.zone);
      const { id } = zone;
      const tab = regionOf(page, step.panel).getByRole('tab', { exact: true, name: step.zone });

      await expect(tab).toHaveAccessibleDescription(describedBy(zone));
      await tab.click();
      await expectSent(page, before, 'open_zone');
      expect((await argsOf(page, 'open_zone')).at(-1)).toEqual({ panel: step.panel, zone: id });
      await expectNotice(page, failure);
      await expectZones(page, step);
      await expectCurrent(page, step.panel, step.folderZone);
      await expectRows(page, sandboxCase, step);
      break;
    }
    case 'parent': {
      await page.keyboard.press('Backspace');
      await expectRows(page, sandboxCase, step);
      break;
    }
    case 'run': {
      await page
        .getByRole('toolbar')
        // The button's name is its key, then its label: `Copy` is not `Copy as`.
        .getByRole('button', { name: new RegExp(`(^|\\s)${escaped(actionLabel(sandboxCase, step.action))}$`, 'u') })
        .click();
      await expectRan(page, step);
      break;
    }
    case 'select': {
      for (const name of step.names) {
        await rowNamed(page, step.panel, name).click();
        await page.keyboard.press('Space');
      }
      await expectSent(page, before, 'select');
      await expectNotice(page, failure);
      // What the core answered is on the screen: no row of the panel is selected.
      await expect(rowsOf(page, step.panel).and(page.locator('[data-selected]'))).toHaveCount(0);
      await expect(regionOf(page, step.panel).getByText(unselected())).toBeVisible();
      await expectRows(page, sandboxCase, step);
      break;
    }
    case 'select-by-mask': {
      // Playwright reads a bare `+` as its chord separator: `Shift+Equal` is the key `+`.
      await pressMask(page, 'Shift+Equal', before, step);
      break;
    }
    case 'zone-act': {
      await ejectZone(page, sandboxCase, step);
      break;
    }
  }
};

for (const { cases, feature } of sandboxCases()) {
  for (const kind of ['negative', 'positive'] as const) {
    test.describe(`${kind} cases`, () => {
      for (const sandboxCase of cases.filter((candidate) => candidate.kind === kind)) {
        test(`${feature}: ${sandboxCase.name}`, async ({ page }) => {
          // eslint-disable-next-line playwright/no-skipped-test -- a case the UI cannot replay is reported, not dropped
          test.skip(coreOnly(sandboxCase), "a step only the core's runner plays");
          await openBrowse(page, caseAnswers(sandboxCase), { snapshot: caseSnapshot(sandboxCase) });
          await expect(rowsOf(page, 'left')).not.toHaveCount(0);
          await expectFolder(page, sandboxCase, 'left', 'home');

          for (const step of sandboxCase.steps) {
            await play(page, sandboxCase, step);
          }
          // A call with no answer is refused quietly: the case would else pass on a core that never answered.
          expect(await unansweredCalls(page)).toEqual([]);
        });
      }
    });
  }
}
