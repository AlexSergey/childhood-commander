import { expect, type Locator, type Page, test } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import type { FieldView, ModuleView, PanelId, QuestionView, Text } from '../src/ipc/bindings.generated';

import { formatDateTime, formatSize } from '../src/i18n/format';
import { translateText } from '../src/i18n/translate';
import { dictionary } from './fixtures/browse';
import { argsOf, commandNames, openBrowse } from './open-browse';
import {
  caseAnswers,
  caseSnapshot,
  questionBefore,
  type SandboxCase,
  sandboxCases,
  type SandboxPanelStep,
  type SandboxStep,
} from './sandbox-cases';

// Every case of fixtures/sandboxes/golden/*.json, played as a person would on the core's own answers.

// The page runs in UTC (playwright.config.ts): the dates formatted here are in UTC too.
process.env.TZ = 'UTC';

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

// The rows of `folder` as the screen shows them: names, sizes and dates, as the UI formats them.
const expectFolder = async (page: Page, sandboxCase: SandboxCase, panel: PanelId, folder: string): Promise<void> => {
  const rows = sandboxCase.folders[folder] ?? [];
  const rowLocator = rowsOf(page, panel);

  await expect(rowLocator.locator('.mk-entry-name')).toHaveText(rows.map((row) => row.name));
  await expect(rowLocator.locator('.mk-cell-size')).toHaveText(
    rows.map((row) => (row.size === null ? '' : formatSize(row.size, 'en'))),
  );
  await expect(rowLocator.locator('.mk-cell-date')).toHaveText(
    rows.map((row) => (row.modified === null ? '' : formatDateTime(row.modified, 'en'))),
  );
};

const expectRows = (page: Page, sandboxCase: SandboxCase, step: SandboxPanelStep): Promise<void> =>
  expectFolder(page, sandboxCase, step.panel, step.folder);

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

// The core's words for why the step failed: its refusal, or the reason of an `open-failed` or `action-failed` event.
const failureOf = (step: SandboxStep): null | Text => {
  if (step.refusal !== null) {
    return step.refusal.text;
  }
  for (const event of step.events) {
    if (event.type === 'open-failed' || event.type === 'action-failed') {
      return event.reason;
    }
  }

  return null;
};

const expectNotice = async (page: Page, failure: null | Text): Promise<void> => {
  if (failure !== null) {
    await expect(page.getByRole('status')).toContainText(translateText(words, 'en', failure));
  }
};

const wordsOf = (text: Text): string => translateText(words, 'en', text);

// The dialog of a question: named by its title.
const dialogOf = (page: Page, question: QuestionView): Locator =>
  page.getByRole('dialog', { name: nameOf(question.title) });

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

  if (shown === undefined) {
    await expect(page.getByRole('dialog')).toHaveCount(0);
  } else {
    await expectView(page, shown.content);
  }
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
    case 'open': {
      await rowNamed(page, step.panel, step.name).dblclick();
      await expectNotice(page, failure);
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
        .getByRole('button', { name: actionLabel(sandboxCase, step.action) })
        .click();
      const shown = step.events.find((event) => event.type === 'module-shows');
      const asked = step.events.find((event) => event.type === 'question-asked');

      if (shown !== undefined) {
        await expectView(page, shown.content);
      }
      if (asked !== undefined) {
        await expect(dialogOf(page, asked.question)).toBeVisible();
      }
      await expectNotice(page, failure);
      break;
    }
    case 'select': {
      for (const name of step.names) {
        await rowNamed(page, step.panel, name).click();
        await page.keyboard.press('Space');
      }
      await expectSent(page, before, 'toggle_select');
      await expectNotice(page, failure);
      // What the core answered is on the screen: no row of the panel is selected.
      await expect(rowsOf(page, step.panel).and(page.locator('[data-selected]'))).toHaveCount(0);
      await expect(regionOf(page, step.panel).getByText(unselected())).toBeVisible();
      await expectRows(page, sandboxCase, step);
      break;
    }
  }
};

for (const { cases, feature } of sandboxCases()) {
  for (const kind of ['negative', 'positive'] as const) {
    test.describe(`${kind} cases`, () => {
      for (const sandboxCase of cases.filter((candidate) => candidate.kind === kind)) {
        test(`${feature}: ${sandboxCase.name}`, async ({ page }) => {
          await openBrowse(page, caseAnswers(sandboxCase), { snapshot: caseSnapshot(sandboxCase) });
          await expect(rowsOf(page, 'left')).not.toHaveCount(0);
          await expectFolder(page, sandboxCase, 'left', 'home');

          for (const step of sandboxCase.steps) {
            await play(page, sandboxCase, step);
          }
        });
      }
    });
  }
}
