import { ESLint } from 'eslint';
import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

const SRC = 'app/ui/src';
const RULE = '@typescript-eslint/no-restricted-imports';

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
const refused = async (path: string, source: string): Promise<boolean> => {
  const [result] = await eslint.lintText(source, { filePath: `${SRC}/${path}` });

  assert.ok(result, `no lint result for ${path}`);
  assert.deepEqual(
    result.messages.filter((message) => message.fatal === true).map((message) => message.message),
    [],
  );

  return result.messages.some((message) => message.ruleId === RULE);
};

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
