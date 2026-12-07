import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import type {
  ActionView,
  AnswerKey,
  EntryView,
  Event,
  KeyBinding,
  PanelId,
  PanelView,
  QuestionView,
  Refusal,
  Snapshot,
} from '../src/ipc/bindings.generated';

import { answering, inSequence, type mockCore, refusing, type Scripted, type Sequenced } from './core-mock';
import { browseSnapshot, panelView } from './fixtures/browse';

// The cases the Rust runner played (crates/e2e/tests/sandboxes.rs) and wrote as `fixtures/sandboxes/golden/*.json`:
// what the core listed and answered, turned into the answers of the mocked core.

export type SandboxCase = {
  readonly actions: readonly ActionView[];
  readonly folders: Readonly<Record<string, readonly SandboxEntry[]>>;
  readonly keymap: readonly KeyBinding[];
  readonly kind: 'negative' | 'positive';
  readonly name: string;
  readonly steps: readonly SandboxStep[];
};

export type SandboxCases = { readonly cases: readonly SandboxCase[]; readonly feature: string; readonly now: number };

/** The steps about a panel: every one but an answer. */
export type SandboxPanelStep = Extract<SandboxStep, PanelStep>;

export type SandboxStep = (
  | (PanelStep & { readonly action: string; readonly do: 'run' })
  | (PanelStep & { readonly do: 'activate' })
  | (PanelStep & { readonly do: 'cursor'; readonly name: string })
  | (PanelStep & { readonly do: 'open'; readonly name: string })
  | (PanelStep & { readonly do: 'parent' })
  | (PanelStep & { readonly do: 'select'; readonly names: readonly string[] })
  | {
      readonly answer: AnswerKey;
      readonly do: 'answer';
      readonly 'for-all': boolean;
      readonly values: Readonly<Record<string, boolean | string>>;
    }
) &
  StepCore;

type PanelStep = { readonly panel: PanelId };

type SandboxEntry = Omit<EntryView, 'id' | 'selected'>;

type StepCore = {
  readonly events: readonly Event[];
  readonly folder: string;
  readonly refusal: null | Refusal;
};

const GOLDEN = fileURLToPath(new URL('../../../fixtures/sandboxes/golden/', import.meta.url));

/** Every `fixtures/sandboxes/golden/*.json`, by feature name. */
export const sandboxCases = (): readonly SandboxCases[] => {
  const features = readdirSync(GOLDEN)
    .filter((file) => file.endsWith('.json'))
    .sort()
    .map((file) => JSON.parse(readFileSync(`${GOLDEN}${file}`, 'utf8')) as SandboxCases);

  if (features.length === 0 || features.some((feature) => feature.cases.length === 0)) {
    throw new Error('A sandbox golden is missing or holds no case: run `UPDATE_GOLDEN=1 npm run test:e2e:core`');
  }

  return features;
};

/**
 * A folder's `PanelView`, by `panelView()` of `e2e/fixtures/browse.ts`: `segments` from the key split on `/`, its
 * rows with ids by position (1, 2, …), the cursor on the first row, `parent: false` (the JSON's rows already hold
 * the parent row).
 */
const folderView = (sandboxCase: SandboxCase, folder: string): PanelView => {
  const rows = sandboxCase.folders[folder];

  if (rows === undefined) {
    throw new Error(`The case "${sandboxCase.name}" lists no folder "${folder}"`);
  }

  const entries = rows.map((row, position): EntryView => ({ ...row, id: position + 1, selected: false }));

  return panelView({
    cursor: entries.length === 0 ? null : 1,
    entries,
    parent: false,
    segments: folder === '' ? [] : folder.split('/'),
  });
};

/**
 * The `hello` answer: both panels on `home`, the left active, the case's actions and keymap; zones, locale and theme
 * as `browseSnapshot()`.
 */
export const caseSnapshot = (sandboxCase: SandboxCase): Snapshot => ({
  ...browseSnapshot({
    left: folderView(sandboxCase, 'home'),
    right: folderView(sandboxCase, 'home'),
  }),
  actions: [...sandboxCase.actions],
  keymap: [...sandboxCase.keymap],
});

const scripted = (step: SandboxStep, events: readonly Event[]): Scripted =>
  step.refusal === null ? answering(null, events) : refusing(step.refusal);

const listed = (sandboxCase: SandboxCase, step: SandboxPanelStep): Event => ({
  panel: step.panel,
  type: 'panel-changed',
  view: folderView(sandboxCase, step.folder),
});

/** The question shown before `step`: the last `question-asked` of the case's earlier steps. */
export const questionBefore = (sandboxCase: SandboxCase, step: SandboxStep): QuestionView => {
  const events = sandboxCase.steps.slice(0, sandboxCase.steps.indexOf(step)).flatMap((earlier) => earlier.events);
  const question = events.findLast((event) => event.type === 'question-asked');

  if (question === undefined) {
    throw new Error(`The case "${sandboxCase.name}" shows no question before an answer`);
  }

  return question.question;
};

/**
 * The answers of the case's steps, a sequence per command in step order: `openEntry` (`open`), `openParent`
 * (`parent`), `toggleSelect` (one per name of `select`), `runAction` (`run`) — each a refused step's
 * `refusing(refusal)`, an `open` or `parent` `answering(null, [panel-changed of folderView(step.folder), …events])`,
 * the others `answering(null, events)`; `answerQuestion` (`answer`) the same. `moveCursor` and `activatePanel` are answered `null` every time: a click on a
 * row also sends both.
 */
export const caseAnswers = (sandboxCase: SandboxCase): Parameters<typeof mockCore>[1] => {
  const opened = (step: SandboxStep): Scripted[] =>
    step.do === 'answer' ? [] : [scripted(step, [listed(sandboxCase, step), ...step.events])];
  const ran = (step: SandboxStep): Scripted[] => [scripted(step, step.events)];
  const selected = (step: SandboxStep): Scripted[] =>
    step.do === 'select' ? step.names.map((_name, index) => scripted(step, index === 0 ? step.events : [])) : [];
  const turns = (kind: SandboxStep['do'], answer: (step: SandboxStep) => Scripted[]): Sequenced | undefined => {
    const scripts = sandboxCase.steps.filter((step) => step.do === kind).flatMap(answer);

    return scripts.length === 0 ? undefined : inSequence(...scripts);
  };

  const answered: Parameters<typeof mockCore>[1][] = [];

  for (const [command, sequenced] of [
    ['openEntry', turns('open', opened)],
    ['openParent', turns('parent', opened)],
    ['runAction', turns('run', ran)],
    ['answerQuestion', turns('answer', ran)],
    ['toggleSelect', turns('select', selected)],
  ] as const) {
    if (sequenced !== undefined) {
      answered.push({ [command]: sequenced });
    }
  }

  return Object.assign({ activatePanel: null, moveCursor: null }, ...answered) as Parameters<typeof mockCore>[1];
};
