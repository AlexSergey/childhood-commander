import type { Linter } from 'eslint';

import eslintReact from '@eslint-react/eslint-plugin';
import js from '@eslint/js';
import json from '@eslint/json';
import vitest from '@vitest/eslint-plugin';
import gitignore from 'eslint-config-flat-gitignore';
import checkFile from 'eslint-plugin-check-file';
import importLite from 'eslint-plugin-import-lite';
import jsxA11y from 'eslint-plugin-jsx-a11y-x';
import noOnlyTests from 'eslint-plugin-no-only-tests';
import packageJsonConfig from 'eslint-plugin-package-json';
import perfectionist from 'eslint-plugin-perfectionist';
import playwright from 'eslint-plugin-playwright';
import prettierRecommended from 'eslint-plugin-prettier/recommended';
import regexpPlugin from 'eslint-plugin-regexp';
import sonar from 'eslint-plugin-sonarjs';
import testingLibrary from 'eslint-plugin-testing-library';
import unicorn from 'eslint-plugin-unicorn';
import globals from 'globals';
import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import tseslint from 'typescript-eslint';

// Strict TypeScript, React and Vitest rules; what each plugin is for is listed in docs/quality.md, "Layer 2".

const rootDir = import.meta.dirname;

const jsFiles = ['**/*.{js,jsx,mjs,cjs}'];
const tsFiles = ['**/*.{ts,tsx,mts,cts}'];
const sourceFiles = ['**/*.{js,jsx,mjs,cjs,ts,tsx,mts,cts}'];
const uiFiles = ['app/ui/src/**/*.{ts,tsx}'];
const unitTestFiles = ['app/ui/**/*.{spec,test}.{ts,tsx}'];
const e2eFiles = ['app/ui/e2e/**/*.ts'];
const configFiles = ['*.config.ts', 'app/ui/*.config.ts', '*.d.ts'];

const recommendedTypescriptConfigs = [
  ...tseslint.configs.strictTypeChecked.map((config) => ({ ...config, files: tsFiles })),
  ...tseslint.configs.stylisticTypeChecked.map((config) => ({ ...config, files: tsFiles })),
] as Linter.Config[];

const perfectionistConfig: Linter.Config = {
  files: sourceFiles,
  ...perfectionist.configs['recommended-natural'],
};

const regexpConfig: Linter.Config = {
  files: sourceFiles,
  ...regexpPlugin.configs['flat/recommended'],
};

const typescriptConfig: Linter.Config = {
  files: tsFiles,
  languageOptions: {
    ecmaVersion: 2024,
    parser: tseslint.parser,
    parserOptions: {
      projectService: true,
      tsconfigRootDir: rootDir,
    },
    sourceType: 'module',
  },
  plugins: {
    '@check-file': checkFile,
    '@import-lite': importLite,
    '@no-only-tests': noOnlyTests,
    '@sonar': sonar,
    '@typescript-eslint': tseslint.plugin,
    '@unicorn': unicorn,
  },
  rules: {
    '@check-file/filename-naming-convention': [
      'error',
      { 'app/ui/src/**/*.{ts,tsx}': 'KEBAB_CASE', 'scripts/**/*.ts': 'KEBAB_CASE' },
      { ignoreMiddleExtensions: true },
    ],
    '@check-file/folder-naming-convention': ['error', { 'app/ui/src/**/': 'KEBAB_CASE', 'scripts/**/': 'KEBAB_CASE' }],

    '@import-lite/no-default-export': 'error',

    '@no-only-tests/no-only-tests': 'error',

    '@sonar/cognitive-complexity': ['error', 20],
    '@sonar/no-all-duplicated-branches': 'error',
    '@sonar/no-collapsible-if': 'error',
    '@sonar/no-collection-size-mischeck': 'error',
    '@sonar/no-duplicated-branches': 'error',
    '@sonar/no-element-overwrite': 'error',
    '@sonar/no-empty-collection': 'error',
    '@sonar/no-gratuitous-expressions': 'error',
    '@sonar/no-identical-conditions': 'error',
    '@sonar/no-identical-expressions': 'error',
    '@sonar/no-identical-functions': 'error',
    '@sonar/no-ignored-return': 'error',
    '@sonar/no-inverted-boolean-check': 'error',
    '@sonar/no-redundant-boolean': 'error',
    '@sonar/no-small-switch': 'error',
    '@sonar/no-unthrown-error': 'error',
    '@sonar/no-unused-collection': 'error',
    '@sonar/no-use-of-empty-return-value': 'error',
    '@sonar/non-existent-operator': 'error',
    '@sonar/prefer-immediate-return': 'error',
    '@sonar/reduce-initial-value': 'error',

    '@typescript-eslint/ban-ts-comment': 'error',
    '@typescript-eslint/consistent-type-definitions': ['error', 'type'],
    '@typescript-eslint/consistent-type-imports': 'error',
    '@typescript-eslint/explicit-function-return-type': 'error',
    '@typescript-eslint/naming-convention': [
      'error',
      { format: ['PascalCase'], selector: 'typeLike' },
      { format: ['UPPER_CASE', 'StrictPascalCase'], selector: 'class' },
    ],
    '@typescript-eslint/no-confusing-void-expression': ['error', { ignoreArrowShorthand: true }],
    '@typescript-eslint/no-shadow': 'error',
    '@typescript-eslint/no-unused-vars': ['error', { args: 'after-used', ignoreRestSiblings: false, vars: 'all' }],
    // Conflicts with no-non-null-assertion from the strict preset: keep explicit `as` casts.
    '@typescript-eslint/non-nullable-type-assertion-style': 'off',
    '@typescript-eslint/prefer-readonly': 'error',
    '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
    '@typescript-eslint/return-await': 'off',
    '@typescript-eslint/switch-exhaustiveness-check': 'error',

    '@unicorn/error-message': 'error',
    '@unicorn/no-await-in-promise-methods': 'error',
    '@unicorn/no-instanceof-builtins': 'error',
    '@unicorn/no-single-promise-in-promise-methods': 'error',
    '@unicorn/no-thenable': 'error',
    '@unicorn/no-useless-promise-resolve-reject': 'error',
    '@unicorn/no-useless-spread': 'error',
    '@unicorn/no-useless-undefined': ['error', { checkArguments: false, checkArrowFunctionBody: false }],
    '@unicorn/prefer-array-flat': 'error',
    '@unicorn/prefer-modern-dom-apis': 'error',
    '@unicorn/prefer-node-protocol': 'error',
    '@unicorn/prefer-number-properties': 'error',
    '@unicorn/prefer-string-starts-ends-with': 'error',
    '@unicorn/prefer-structured-clone': 'error',
    '@unicorn/prefer-type-error': 'error',
    '@unicorn/throw-new-error': 'error',

    'array-callback-return': ['error', { allowImplicit: true }],
    camelcase: ['error', { properties: 'always' }],
    // `== null` still covers both null and undefined.
    eqeqeq: ['error', 'always', { null: 'ignore' }],
    'getter-return': ['error', { allowImplicit: true }],
    'newline-before-return': 'error',
    'no-alert': 'error',
    'no-console': 'error',
    'no-debugger': 'error',
    'no-unused-vars': 'off',
    'no-warning-comments': 'warn',
  },
};

// The UI: browser globals, React (its preset includes the rules of hooks) and accessibility.
const uiConfigs: Linter.Config[] = [
  {
    files: uiFiles,
    languageOptions: { globals: { ...globals.browser } },
  },
  {
    ...eslintReact.configs['recommended-type-checked'],
    files: uiFiles,
  },
  {
    ...(jsxA11y.configs.recommended as Linter.Config),
    files: uiFiles,
  },
];

// The UI's import boundaries. A later config with the same rule replaces an earlier one, so each folder that gets its
// own boundaries gets one config with its whole list (the Tauri API pattern included). Imports are relative, so a
// folder is matched by its name after the `../` steps.
type Pattern = { allowTypeImports?: true; message: string; regex: string };

const folder = (name: string): string => `^(?:\\.\\./)+${name}(?:/|$)`;
// The generated IPC types are importable everywhere as types; the command functions of ipc/ are not.
const GENERATED = 'ipc/bindings\\.generated';

const tauriApi: Pattern = {
  message: 'Only src/ipc/ talks to the Tauri API.',
  regex: '^@tauri-apps/api(?:/|$)',
};
const generatedTypes: Pattern = {
  allowTypeImports: true,
  message: 'The generated IPC types may be imported as types only.',
  regex: `^(?:\\.\\./)+${GENERATED}$`,
};
const forbid = (name: string, message: string): Pattern => ({
  message,
  regex: name === 'ipc' ? `^(?:\\.\\./)+ipc(?:/(?!bindings\\.generated$)|$)` : folder(name),
});
const logicTypesOnly: Pattern = {
  allowTypeImports: true,
  message: 'Here logic/ is imported as types only: the data comes through props.',
  regex: folder('logic'),
};

const boundaryConfig = (files: string[], patterns: Pattern[]): Linter.Config => ({
  files,
  rules: {
    '@typescript-eslint/no-restricted-imports': ['error', { patterns: [tauriApi, generatedTypes, ...patterns] }],
  },
});

const src = 'app/ui/src';
const drawing = [
  forbid('ipc', 'Drawing code does not call the core.'),
  forbid('state', 'Drawing code does not read the state.'),
  forbid('app', 'Drawing code does not import the app.'),
  logicTypesOnly,
];
const themeNames = readdirSync(join(rootDir, src, 'themes'), { withFileTypes: true })
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name);

const boundaries: Linter.Config[] = [
  // Everywhere but ipc/; the unit tests' setup clears the Tauri mocks after each test.
  { ...boundaryConfig([`${src}/**/*.{ts,tsx}`], []), ignores: [`${src}/ipc/**`, `${src}/test/setup.ts`] },
  // A theme only draws: the kit, the i18n, the logic's types. Another theme is a sibling folder (`../<other>`).
  ...themeNames.map((theme) =>
    boundaryConfig(
      [`${src}/themes/${theme}/**/*.{ts,tsx}`],
      [
        ...drawing,
        {
          message: 'A theme does not import another theme.',
          regex: `^\\.\\./(?!\\.\\./)(?!${theme}(?:/|$))`,
        },
        forbid('themes', 'A theme does not import another theme.'),
      ],
    ),
  ),
  boundaryConfig([`${src}/kit/**/*.{ts,tsx}`], [...drawing, forbid('themes', 'The kit does not know the themes.')]),
  boundaryConfig(
    [`${src}/logic/**/*.{ts,tsx}`, `${src}/state/**/*.{ts,tsx}`],
    [
      forbid('themes', 'The logic and the state never depend on a theme.'),
      forbid('app', 'Only the app wires the layers.'),
    ],
  ),
  boundaryConfig(
    [`${src}/i18n/**/*.{ts,tsx}`],
    ['ipc', 'state', 'logic', 'kit', 'themes', 'app'].map((name) =>
      forbid(name, 'i18n depends on nothing but the generated types.'),
    ),
  ),
];

// Tooling: configs and repository scripts run on Node.
const nodeConfig: Linter.Config = {
  files: [...configFiles, 'scripts/**/*.ts', ...jsFiles],
  languageOptions: { globals: { ...globals.node } },
};

const jsonCustomConfig: Linter.Config = {
  ...json.configs.recommended,
  files: ['**/*.json'],
  ignores: ['**/*-lock.json', '**/package.json', '**/tsconfig*.json'],
  language: 'json/json',
};

// tsconfig files allow comments and trailing commas.
const jsoncConfig: Linter.Config = {
  ...json.configs.recommended,
  files: ['**/tsconfig*.json'],
  language: 'json/jsonc',
};

const customPackageJsonConfig: Linter.Config = {
  files: ['**/package.json'],
  rules: {
    'package-json/require-exports': 'off',
    'package-json/require-files': 'off',
    'package-json/require-repository': 'off',
    'package-json/require-sideEffects': 'off',
  },
};

const customJsConfig: Linter.Config = {
  files: jsFiles,
  ...js.configs.recommended,
};

const defaultExportAllowed: Linter.Config = {
  files: [...configFiles, '**/*.d.ts'],
  rules: {
    '@import-lite/no-default-export': 'off',
  },
};

const unitTestOverrides: Linter.Config[] = [
  {
    files: unitTestFiles,
    plugins: { vitest },
    rules: {
      ...vitest.configs.recommended.rules,
      '@typescript-eslint/no-empty-function': 'off',
      '@typescript-eslint/unbound-method': 'off',
      'vitest/no-alias-methods': 'error',
      'vitest/no-conditional-expect': 'error',
      'vitest/no-disabled-tests': 'error',
      'vitest/no-focused-tests': 'error',
      'vitest/no-identical-title': 'error',
      'vitest/no-interpolation-in-snapshots': 'error',
      'vitest/no-mocks-import': 'error',
      'vitest/no-standalone-expect': 'error',
      'vitest/no-test-prefixes': 'error',
      'vitest/prefer-to-have-length': 'error',
      'vitest/valid-describe-callback': 'error',
      'vitest/valid-expect': 'error',
      'vitest/valid-title': 'error',
    },
  },
  {
    ...testingLibrary.configs['flat/react'],
    files: ['app/ui/src/**/*.test.tsx'],
  },
];

// The repository scripts are tested with node:test, whose describe() and it() return promises the runner awaits.
const scriptTestOverrides: Linter.Config = {
  files: ['scripts/**/*.test.ts'],
  rules: {
    '@typescript-eslint/no-floating-promises': 'off',
  },
};

// The recommended preset only warns on these; a test without an assertion, or one that waits on a clock or asserts
// conditionally, passes while proving nothing.
const e2eOverrides: Linter.Config[] = [
  {
    ...playwright.configs['flat/recommended'],
    files: e2eFiles,
  },
  {
    files: e2eFiles,
    rules: {
      'playwright/expect-expect': 'error',
      'playwright/no-conditional-expect': 'error',
      'playwright/no-conditional-in-test': 'error',
      'playwright/no-force-option': 'error',
      'playwright/no-useless-not': 'error',
      'playwright/no-wait-for-timeout': 'error',
    },
  },
];

// Nothing in the UI navigates the main frame: no policy holds it there, and an address of a shown file it went to would
// stand in the app's place. An address goes to the browser through the core alone.
const NO_NAVIGATION = 'The window never navigates: an address is opened by the core.';
const windows = ['document', 'frames', 'globalThis', 'parent', 'self', 'top', 'window'];
const navigationSyntax = [
  // Inside the page alone: `href="#part"`.
  "JSXOpeningElement[name.name=/^(a|area|base|form)$/] > JSXAttribute[name.name=/^(action|href|xlinkHref)$/]:not([value.type='Literal'][value.value=/^#/])",
  'JSXOpeningElement[name.name=/^(a|area|base)$/] > JSXSpreadAttribute',
  "JSXAttribute[name.name='httpEquiv']",
  "CallExpression[callee.property.name='createElement'] > Literal[value=/^(a|area|base)$/i]",
  "CallExpression[callee.property.name='setAttribute'] > Literal[value=/^(xlink:)?href$/i]",
  "AssignmentExpression[left.property.name='href']",
  "MemberExpression[object.property.name='defaultView'][property.name=/^(location|navigation|open)$/]",
].map((selector) => ({ message: NO_NAVIGATION, selector }));

const navigationConfig: Linter.Config = {
  files: uiFiles,
  rules: {
    'no-restricted-globals': [
      'error',
      ...['location', 'navigation', 'open'].map((name) => ({ message: NO_NAVIGATION, name })),
    ],
    'no-restricted-properties': [
      'error',
      ...windows.flatMap((object) =>
        ['location', 'navigation', 'open'].map((property) => ({ message: NO_NAVIGATION, object, property })),
      ),
    ],
    'no-restricted-syntax': ['error', ...navigationSyntax],
  },
};

// Every text the UI shows comes from the dictionary (`t()`): no words written into JSX or into the attributes a
// person reads or hears. It replaces the rule of `navigationConfig` for these files, so it repeats its list.
const uiTextConfig: Linter.Config = {
  files: ['app/ui/src/**/*.tsx'],
  ignores: ['app/ui/src/**/*.test.tsx', 'app/ui/src/test/**'],
  rules: {
    'no-restricted-syntax': [
      'error',
      ...navigationSyntax,
      { message: 'UI text comes from the dictionary: use t().', selector: 'JSXText[value=/\\p{L}/u]' },
      {
        message: 'UI text comes from the dictionary: use t().',
        selector: 'JSXAttribute[name.name=/^(alt|aria-description|aria-label|placeholder|title)$/] > Literal',
      },
    ],
  },
};

export default [
  gitignore({ strict: false }),
  { ignores: ['app/tauri/gen/**', 'fixtures/**', '**/*.generated.ts'] },
  ...recommendedTypescriptConfigs,
  prettierRecommended,
  perfectionistConfig,
  regexpConfig,
  typescriptConfig,
  ...uiConfigs,
  ...boundaries,
  navigationConfig,
  uiTextConfig,
  nodeConfig,
  jsonCustomConfig,
  jsoncConfig,
  packageJsonConfig.configs.recommended,
  customPackageJsonConfig,
  packageJsonConfig.configs.stylistic,
  customJsConfig,
  defaultExportAllowed,
  ...unitTestOverrides,
  scriptTestOverrides,
  ...e2eOverrides,
] satisfies Linter.Config[];
