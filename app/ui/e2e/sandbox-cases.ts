import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import type {
  ActionView,
  AnswerKey,
  EntryView,
  Event,
  KeyBinding,
  KeyChord,
  Modifier,
  PanelId,
  PanelView,
  QuestionView,
  Refusal,
  SettingValue,
  Snapshot,
  ZoneView,
} from '../src/ipc/bindings.generated';

import { answering, inSequence, type mockCore, refusing, type Scripted, type Sequenced } from './core-mock';
import { browseSnapshot, panelView } from './fixtures/browse';

// The cases the Rust runner played (crates/e2e/tests/it/sandboxes.rs) and wrote as `fixtures/sandboxes/golden/*.json`:
// what the core listed and answered, turned into the answers of the mocked core.

export type SandboxCase = {
  readonly actions: readonly ActionView[];
  readonly folders: Folders;
  readonly keymap: readonly KeyBinding[];
  readonly kind: 'negative' | 'positive';
  readonly name: string;
  readonly steps: readonly SandboxStep[];
  /** The zones at the start, of a case with phones or disks; a step, a listing and a folder name one by its name. */
  readonly zones?: readonly ZoneView[];
};

export type SandboxCases = { readonly cases: readonly SandboxCase[]; readonly feature: string; readonly now: number };

/** The steps about a panel: every one but a setting and an answer. */
export type SandboxPanelStep = Extract<SandboxStep, PanelStep>;

export type SandboxStep = (
  | (PanelStep & { readonly act: 'eject' | 'mount' | 'unmount'; readonly do: 'zone-act'; readonly zone: string })
  | (PanelStep & { readonly action: string; readonly do: 'run' })
  | (PanelStep & { readonly command: string; readonly do: 'command' })
  | (PanelStep & { readonly do: 'activate' })
  | (PanelStep & { readonly do: 'cursor'; readonly name: string })
  | (PanelStep & { readonly do: 'key'; readonly key: string; readonly modifiers: readonly Modifier[] })
  | (PanelStep & { readonly do: 'open'; readonly name: string })
  | (PanelStep & { readonly do: 'open-zone'; readonly zone: string })
  | (PanelStep & { readonly do: 'parent' })
  | (PanelStep & { readonly do: 'run-command'; readonly name: string })
  | (PanelStep & { readonly do: 'select'; readonly names: readonly string[] })
  | (PanelStep & { readonly do: 'select-by-mask' })
  | (PanelStep & { readonly do: 'unselect-by-mask' })
  | {
      readonly answer: AnswerKey;
      readonly do: 'answer';
      readonly 'for-all': boolean;
      readonly values: Readonly<Record<string, boolean | string>>;
    }
  | {
      readonly args: readonly string[];
      readonly do: 'save-command';
      readonly folder: string;
      readonly group: null | string;
      readonly name: string;
      readonly output: 'hidden' | 'shown';
      readonly program: string;
    }
  | { readonly chord: KeyChord; readonly command: string; readonly do: 'bind' }
  | { readonly chord: KeyChord; readonly do: 'unbind' }
  | { readonly disk: string; readonly do: 'plug-disk' | 'unplug-disk' }
  | { readonly do: 'allow-access' | 'plug' | 'unlock' | 'unplug'; readonly phone: string }
  | { readonly do: 'reset-keys' }
  | { readonly do: 'setting'; readonly key: string; readonly value: SettingValue }
) &
  StepCore;

/** The rows of each folder a panel showed, by its segments joined with `/`; off the startup disk `<zone>:` first. */
type Folders = Readonly<Record<string, readonly SandboxEntry[]>>;

/**
 * A golden as the runner writes it: what every case answered alike (the actions, the keymap, each folder every case
 * listed the same) once for the feature, the rest per case.
 */
type GoldenCases = {
  readonly actions: readonly ActionView[];
  readonly cases: readonly Omit<SandboxCase, 'actions' | 'keymap'>[];
  readonly feature: string;
  readonly folders: Folders;
  readonly keymap: readonly KeyBinding[];
  readonly now: number;
};

type PanelStep = { readonly panel: PanelId };

type SandboxEntry = Omit<EntryView, 'id' | 'selected'>;

/**
 * A panel listed again after the operation a step ended: its folder (segments joined with `/`), its zone when that is
 * not the startup disk, and its rows.
 */
type SandboxListing = { readonly folder: string; readonly rows: readonly SandboxEntry[]; readonly zone?: string };

type StepCore = {
  readonly events: readonly Event[];
  readonly folder: string;
  /** The zone of `folder`, when it is not the startup disk. */
  readonly folderZone?: string;
  readonly listed?: Readonly<Partial<Record<PanelId, SandboxListing>>>;
  readonly refusal: null | Refusal;
};

/**
 * The steps only the core's runner plays: they change the keymap or the settings under the replay's fixed snapshot,
 * run a program of the sandbox (the flow of the user commands on screen is `user-commands.spec.ts`), play a core
 * command from the menu, which is native, or are done to a phone or a disk and its cable, not to the screen. An
 * unmount and a mount are in the native menu of a tab alone: their flow is `eject.spec.ts`.
 */
const CORE_ONLY_STEPS: ReadonlySet<SandboxStep['do']> = new Set([
  'allow-access',
  'bind',
  'command',
  'plug',
  'plug-disk',
  'reset-keys',
  'run-command',
  'save-command',
  'setting',
  'unbind',
  'unlock',
  'unplug',
  'unplug-disk',
]);

/** Whether the case holds a step only the core's runner plays: the UI does not replay it. */
export const coreOnly = (sandboxCase: SandboxCase): boolean =>
  sandboxCase.steps.some((step) => CORE_ONLY_STEPS.has(step.do) || (step.do === 'zone-act' && step.act !== 'eject'));

const GOLDEN = fileURLToPath(new URL('../../../fixtures/sandboxes/golden/', import.meta.url));

/** A golden's cases, each with the feature's actions, keymap and shared folders. */
const expanded = (golden: GoldenCases): SandboxCases => ({
  cases: golden.cases.map((sandboxCase) => ({
    ...sandboxCase,
    actions: golden.actions,
    folders: { ...golden.folders, ...sandboxCase.folders },
    keymap: golden.keymap,
  })),
  feature: golden.feature,
  now: golden.now,
});

/** Every `fixtures/sandboxes/golden/*.json`, by feature name. */
export const sandboxCases = (): readonly SandboxCases[] => {
  const features = readdirSync(GOLDEN)
    .filter((file) => file.endsWith('.json'))
    .sort()
    .map((file) => expanded(JSON.parse(readFileSync(`${GOLDEN}${file}`, 'utf8')) as GoldenCases));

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
const folderView = (sandboxCase: SandboxCase, folder: string, zone?: string): PanelView => {
  const rows = sandboxCase.folders[folderKey(folder, zone)];

  if (rows === undefined) {
    throw new Error(`The case "${sandboxCase.name}" lists no folder "${folderKey(folder, zone)}"`);
  }

  return rowsView(sandboxCase, { folder, rows, ...(zone === undefined ? {} : { zone }) });
};

/** The key of `folder` among the case's folders. */
export const folderKey = (folder: string, zone?: string): string => (zone === undefined ? folder : `${zone}:${folder}`);

/** The zone of the case named `name`, as the core showed it at the start. */
export const zoneNamed = (sandboxCase: SandboxCase, name: string): ZoneView => {
  const zone = sandboxCase.zones?.find((candidate) => candidate.name === name);

  if (zone === undefined) {
    throw new Error(`The case "${sandboxCase.name}" has no zone "${name}"`);
  }

  return zone;
};

/** The `PanelView` of `rows` in `folder`, as `folderView` builds it. */
const rowsView = (sandboxCase: SandboxCase, { folder, rows, zone }: SandboxListing): PanelView => {
  const entries = rows.map((row, position): EntryView => ({ ...row, id: position + 1, selected: false }));

  const view = panelView({
    cursor: entries.length === 0 ? null : 1,
    entries,
    // A sandbox's home is `home` below its root, the startup disk's root in a sandbox.
    home: ['home'],
    parent: false,
    segments: folder === '' ? [] : folder.split('/'),
    ...(zone === undefined ? {} : { zone: zoneNamed(sandboxCase, zone).id }),
  });

  return zone === undefined ? view : { ...view, space: zoneNamed(sandboxCase, zone).space };
};

/** The panels the operation a step ended listed again, left first, as the core sent them. */
export const listedAgain = (step: SandboxStep): readonly (readonly [PanelId, SandboxListing])[] =>
  (['left', 'right'] as const).flatMap((panel) => {
    const listing = step.listed?.[panel];

    return listing === undefined ? [] : [[panel, listing] as const];
  });

const relisted = (sandboxCase: SandboxCase, step: SandboxStep): Event[] =>
  listedAgain(step).map(([panel, listing]) => ({
    panel,
    type: 'panel-changed',
    view: rowsView(sandboxCase, listing),
  }));

/**
 * The `hello` answer: both panels on `home`, the left active, the case's actions, keymap and zones (those of
 * `browseSnapshot()` for a case without phones); locale and theme as `browseSnapshot()`.
 */
export const caseSnapshot = (sandboxCase: SandboxCase): Snapshot => ({
  ...browseSnapshot({
    left: folderView(sandboxCase, 'home'),
    right: folderView(sandboxCase, 'home'),
  }),
  actions: [...sandboxCase.actions],
  keymap: [...sandboxCase.keymap],
  ...(sandboxCase.zones === undefined ? {} : { zones: [...sandboxCase.zones] }),
});

const scripted = (step: SandboxStep, events: readonly Event[]): Scripted =>
  step.refusal === null ? answering(null, events) : refusing(step.refusal);

const listed = (sandboxCase: SandboxCase, step: SandboxPanelStep): Event => ({
  panel: step.panel,
  type: 'panel-changed',
  view: folderView(sandboxCase, step.folder, step.folderZone),
});

/**
 * Whether a person can give `step`: every step but an answer the shown question does not offer (the core refused it;
 * the screen has no button for it) and a zone act while a question is shown (its dialog is modal).
 */
export const playable = (sandboxCase: SandboxCase, step: SandboxStep): boolean => {
  if (step.do === 'zone-act') {
    return !isAsking(sandboxCase, step);
  }

  return (
    step.do !== 'answer' ||
    step.answer === 'cancel' ||
    questionBefore(sandboxCase, step).answers.some((offered) => offered.key === step.answer)
  );
};

/** Whether a question is shown before `step`: the last event about one in the case's earlier steps asked it. */
const isAsking = (sandboxCase: SandboxCase, step: SandboxStep): boolean =>
  sandboxCase.steps
    .slice(0, sandboxCase.steps.indexOf(step))
    .flatMap((earlier) => earlier.events)
    .reduce(
      (asking, event) => (event.type === 'question-asked' ? true : event.type === 'question-closed' ? false : asking),
      false,
    );

/** The question shown before `step`: the last `question-asked` of the case's earlier steps. */
export const questionBefore = (sandboxCase: SandboxCase, step: SandboxStep): QuestionView => {
  const events = sandboxCase.steps.slice(0, sandboxCase.steps.indexOf(step)).flatMap((earlier) => earlier.events);
  const question = events.findLast((event) => event.type === 'question-asked');

  if (question === undefined) {
    throw new Error(`The case "${sandboxCase.name}" shows no question before an answer`);
  }

  return question.question;
};

const sameChord = (chord: KeyChord, key: string, modifiers: readonly Modifier[]): boolean =>
  chord.key.toLowerCase() === key.toLowerCase() &&
  chord.modifiers.length === modifiers.length &&
  modifiers.every((modifier) => chord.modifiers.includes(modifier));

/**
 * The step a `key` step stands for: the step of the command its chord is bound to in the case's keymap, with the
 * `key` step's own folder, events, listings and refusal; `null` when no binding has the chord or its command is one
 * only the UI handles. Any other step is its own.
 */
export const effective = (sandboxCase: SandboxCase, step: SandboxStep): null | SandboxStep => {
  if (step.do !== 'key') {
    return step;
  }

  const command = sandboxCase.keymap.find((binding) => sameChord(binding.chord, step.key, step.modifiers))?.command;

  switch (command?.kind) {
    case 'cancel-sizing':
    case 'compare-panels':
    case 'context-menu':
    case 'count-entries':
    case 'eject-zone':
    case 'load-selection':
    case 'open-palette':
    case 'open-settings':
    case 'quit':
    case 'run-user-command':
    case 'save-selection':
    case 'show-breakdown':
    case 'show-keys':
    case 'show-menu':
    case 'size-folders':
    case 'sort-by':
    case 'toggle-agent-control':
    case 'toggle-button-bar':
    case 'toggle-debug-journal':
    case 'toggle-folders-first':
    case undefined:
    case 'user-menu': {
      return null;
    }
    case 'move-cursor': {
      return { ...step, do: 'cursor', name: '' };
    }
    case 'open': {
      return { ...step, do: 'open', name: '' };
    }
    case 'open-parent': {
      return { ...step, do: 'parent' };
    }
    case 'run-action': {
      return { ...step, action: command.action, do: 'run' };
    }
    case 'select':
    case 'toggle-select': {
      return { ...step, do: 'select', names: [''] };
    }
    case 'select-by-mask': {
      return { ...step, do: command.mode === 'add' ? 'select-by-mask' : 'unselect-by-mask' };
    }
    case 'switch-panel': {
      return { ...step, do: 'activate' };
    }
  }
};

/**
 * The answers of the case's steps, a sequence per command in step order: `openEntry` (`open`), `openParent`
 * (`parent`), `openZone` (`open-zone`), `select` (one per name of `select`), `runAction` (`run`) — each a refused step's
 * `refusing(refusal)`, an `open`, `parent` or `open-zone` `answering(null, [panel-changed of folderView(step.folder), …events])`,
 * the others `answering(null, events)`, a `run` followed by the `panel-changed` of each panel its operation listed
 * again; `answerQuestion` (`answer`) the same, but for an answer the question does not offer, which no one can give.
 * `selectByMask` (`select-by-mask` and `unselect-by-mask`, in step order) answers as `run` does: the question it asks.
 * `actOnZone` (`zone-act`) answers as `run` does, but for a zone act the shown question forbids, which no one can give.
 * `moveCursor` and `activatePanel` are answered `null` every time: a click on a row also sends both. A `key` step
 * answers as the step of its binding's command (`effective`).
 */
export const caseAnswers = (sandboxCase: SandboxCase): Parameters<typeof mockCore>[1] => {
  const opened = (step: SandboxStep): Scripted[] =>
    'panel' in step ? [scripted(step, [listed(sandboxCase, step), ...step.events])] : [];
  const ran = (step: SandboxStep): Scripted[] =>
    playable(sandboxCase, step) ? [scripted(step, [...step.events, ...relisted(sandboxCase, step)])] : [];
  const selected = (step: SandboxStep): Scripted[] =>
    step.do === 'select' ? step.names.map((_name, index) => scripted(step, index === 0 ? step.events : [])) : [];
  const turns = (
    kinds: readonly SandboxStep['do'][],
    answer: (step: SandboxStep) => Scripted[],
  ): Sequenced | undefined => {
    const scripts = effects.filter((step) => kinds.includes(step.do)).flatMap(answer);

    return scripts.length === 0 ? undefined : inSequence(...scripts);
  };

  const effects = sandboxCase.steps.flatMap((step) => effective(sandboxCase, step) ?? []);
  const answered: Parameters<typeof mockCore>[1][] = [];

  for (const [command, sequenced] of [
    ['openEntry', turns(['open'], opened)],
    ['openParent', turns(['parent'], opened)],
    ['openZone', turns(['open-zone'], opened)],
    ['runAction', turns(['run'], ran)],
    ['answerQuestion', turns(['answer'], ran)],
    ['select', turns(['select'], selected)],
    ['selectByMask', turns(['select-by-mask', 'unselect-by-mask'], ran)],
    ['actOnZone', turns(['zone-act'], ran)],
  ] as const) {
    if (sequenced !== undefined) {
      answered.push({ [command]: sequenced });
    }
  }

  return Object.assign({ activatePanel: null, moveCursor: null }, ...answered) as Parameters<typeof mockCore>[1];
};
