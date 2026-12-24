import { ESLint } from 'eslint';
import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

const SRC = 'app/ui/src';
const RULE = '@typescript-eslint/no-restricted-imports';
const NAVIGATION_RULES = ['no-restricted-globals', 'no-restricted-properties', 'no-restricted-syntax'];

// Typed linting cannot see a file that is not on disk, so the in-memory sources are linted without it: the rules of
// the type-aware plugins are turned off, the boundary rule stays.
const lintWithoutTypes = async (): Promise<ESLint> => {
  const calculated = (await new ESLint().calculateConfigForFile(`app/ui/src/logic/x.ts`)) as {
    rules?: Record<string, unknown>;
  };
  const off = Object.keys(calculated.rules ?? {})
    .filter((id) => /^(?:@typescript-eslint|@eslint-react)\//u.test(id) && id !== RULE)
    .map((id) => [id, 'off']);

  return new ESLint({
    overrideConfig: [
      {
        files: ['**/*.{ts,tsx}'],
        languageOptions: { parserOptions: { projectService: false } },
        rules: Object.fromEntries(off) as Record<string, 'off'>,
      },
    ],
  });
};

const eslint = await lintWithoutTypes();

// A snippet that does not parse has no boundary message either: a parse error fails the case instead of passing it.
const refused = async (path: string, source: string, rules: readonly string[] = [RULE]): Promise<boolean> => {
  const [result] = await eslint.lintText(source, { filePath: `${SRC}/${path}` });

  assert.ok(result, `no lint result for ${path}`);
  assert.deepEqual(
    result.messages.filter((message) => message.fatal === true).map((message) => message.message),
    [],
  );

  return result.messages.some((message) => rules.includes(message.ruleId ?? ''));
};

const navigates = async (path: string, source: string): Promise<boolean> => refused(path, source, NAVIGATION_RULES);

describe('eslint boundaries', () => {
  describe('negative cases', () => {
    it('a snippet that does not parse fails instead of passing', async () => {
      await assert.rejects(refused('app/x.ts', 'export const = ;\n'), assert.AssertionError);
    });

    it('a theme importing ipc is refused', async () => {
      assert.equal(await refused('themes/modern/x.tsx', "import { x } from '../../ipc';\nexport const y = x;\n"), true);
    });

    it('a theme importing state is refused', async () => {
      assert.equal(
        await refused('themes/modern/x.tsx', "import { x } from '../../state/store';\nexport const y = x;\n"),
        true,
      );
    });

    it('a theme importing another theme is refused', async () => {
      assert.equal(
        await refused('themes/modern/x.tsx', "import { x } from '../classic/frame';\nexport const y = x;\n"),
        true,
      );
    });

    it('a theme importing a logic hook value is refused', async () => {
      assert.equal(
        await refused('themes/modern/x.tsx', "import { usePanel } from '../../logic';\nexport const y = usePanel;\n"),
        true,
      );
    });

    it('logic importing a theme is refused', async () => {
      assert.equal(await refused('logic/x.ts', "import { x } from '../themes/modern';\nexport const y = x;\n"), true);
    });

    it('i18n importing state is refused', async () => {
      assert.equal(await refused('i18n/x.ts', "import { x } from '../state/store';\nexport const y = x;\n"), true);
    });

    it('a theme importing an ipc command function is refused', async () => {
      assert.equal(
        await refused('themes/modern/x.tsx', "import { send } from '../../ipc/commands';\nexport const y = send;\n"),
        true,
      );
    });

    it('a theme importing a generated type as a value is refused', async () => {
      assert.equal(
        await refused(
          'themes/modern/x.tsx',
          "import { Tone } from '../../ipc/bindings.generated';\nexport const y = Tone;\n",
        ),
        true,
      );
    });
  });

  describe('positive cases', () => {
    it('a theme importing kit, i18n and logic types is allowed', async () => {
      const source =
        "import type { Model } from '../../logic';\nimport { useKit } from '../../kit';\nimport { t } from '../../i18n';\nexport const y = [useKit, t];\nexport type Z = Model;\n";
      assert.equal(await refused('themes/modern/x.tsx', source), false);
    });

    it('i18n importing a generated type is allowed', async () => {
      assert.equal(
        await refused('i18n/x.ts', "import type { Text } from '../ipc/bindings.generated';\nexport type Y = Text;\n"),
        false,
      );
    });

    it('a theme importing a generated type is allowed', async () => {
      assert.equal(
        await refused(
          'themes/modern/x.tsx',
          "import type { Tone } from '../../ipc/bindings.generated';\nexport type Y = Tone;\n",
        ),
        false,
      );
    });

    it('app importing a theme is allowed', async () => {
      assert.equal(await refused('app/x.ts', "import { x } from '../themes/modern';\nexport const y = x;\n"), false);
    });
  });
});

// The main frame is held by no policy: an address of a file it went to would stand in the app's place.
describe('eslint navigation', () => {
  describe('negative cases', () => {
    const statements = [
      "location.href = 'https://example.com/';",
      "location = 'https://example.com/';",
      "location.assign('https://example.com/');",
      "window.location.replace('https://example.com/');",
      "window['location'].href = 'https://example.com/';",
      "document.location = 'https://example.com/';",
      "globalThis.location.href = 'https://example.com/';",
      "top.location.href = 'https://example.com/';",
      "document.defaultView.location.href = 'https://example.com/';",
      "const { location: place } = window; place.assign('https://example.com/');",
      "open('https://example.com/');",
      "window.open('https://example.com/');",
      "document.open('https://example.com/', '', '');",
      "navigation.navigate('https://example.com/');",
      "window.navigation.navigate('https://example.com/');",
      "document.createElement('a');",
      "field.href = 'https://example.com/';",
      "field.setAttribute('href', 'https://example.com/');",
    ];

    for (const statement of statements) {
      it(`${statement} is refused`, async () => {
        assert.equal(await navigates('logic/x.ts', `${statement}\n`), true);
      });
    }

    const elements = [
      '<a href="https://example.com/" />',
      '<a href={address} />',
      '<a {...rest} />',
      '<svg><a xlinkHref={address} /></svg>',
      '<area href={address} />',
      '<form action={address} />',
      '<base href={address} />',
      '<meta httpEquiv="refresh" />',
    ];

    for (const element of elements) {
      it(`${element} is refused`, async () => {
        assert.equal(await navigates('themes/modern/x.tsx', `export const y = ${element};\n`), true);
      });
    }
  });

  describe('positive cases', () => {
    it('the location of an entry and a jump inside the page are allowed', async () => {
      const source =
        'export const path = (entry: { location: { path: string } }): string => entry.location.path;\nexport const y = <a href="#part" />;\n';
      assert.equal(await navigates('themes/modern/x.tsx', source), false);
    });

    it('a component still takes its texts from the dictionary', async () => {
      assert.equal(await navigates('themes/modern/x.tsx', 'export const y = <p>Words</p>;\n'), true);
    });
  });
});
