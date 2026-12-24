import { expect, test } from '@playwright/test';

import { coreOnly, type SandboxCase, type SandboxStep } from './sandbox-cases';

// Which cases the replay leaves to the core's runner.

const step = { events: [], folder: 'home', panel: 'left', refusal: null } as const;

const caseOf = (steps: readonly SandboxStep[], expectsViewer?: boolean): SandboxCase => ({
  actions: [],
  folders: {},
  keymap: [],
  kind: 'positive',
  name: 'a case',
  steps,
  ...(expectsViewer === undefined ? {} : { expectsViewer }),
});

test.describe('negative cases', () => {
  test('a view step is the core’s', () => {
    expect(coreOnly(caseOf([{ ...step, do: 'view', name: 'a.txt' }]))).toBe(true);
  });

  test('a case that expects something of a viewer is the core’s', () => {
    expect(coreOnly(caseOf([{ ...step, do: 'activate' }], true))).toBe(true);
  });
});

test.describe('positive cases', () => {
  test('a case without either is replayed', () => {
    expect(coreOnly(caseOf([{ ...step, do: 'activate' }]))).toBe(false);
  });
});
