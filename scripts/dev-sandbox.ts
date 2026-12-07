import { spawnSync } from 'node:child_process';
import { realpathSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

// `npm run dev:sandbox -- <feature|path>`: the development build inside a sandbox (docs/testing.md, "Sandboxes").
// A feature's name tops its sandbox up first; a path must be a folder holding the marker. The app is given the
// canonical path in `COMMANDER_SANDBOX`. The script itself writes nothing.

export const MARKER = '.commander-sandbox';
const FEATURE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/u;
const USAGE = 'usage: npm run dev:sandbox -- <feature|path>';

export type Probe = {
  readonly isFile: (path: string) => boolean;
  readonly isFolder: (path: string) => boolean;
};

export type Resolved =
  | { readonly feature: string; readonly folder: string; readonly kind: 'feature' }
  | { readonly folder: string; readonly kind: 'path' }
  | { readonly kind: 'refused'; readonly reason: string };

export const resolveSandbox = (args: readonly string[], root: string, probe: Probe): Resolved => {
  const [name, ...rest] = args;
  if (name === undefined || rest.length > 0) {
    return { kind: 'refused', reason: USAGE };
  }
  if (FEATURE.test(name) && probe.isFile(join(root, 'fixtures', 'sandboxes', `${name}.toml`))) {
    return { feature: name, folder: join(root, 'sandbox', name), kind: 'feature' };
  }
  const folder = resolve(root, name);
  if (!probe.isFolder(folder)) {
    return { kind: 'refused', reason: `${name} is neither a feature with a case file nor a folder` };
  }
  if (!probe.isFile(join(folder, MARKER))) {
    return { kind: 'refused', reason: `${name} holds no sandbox marker; make one with npm run sandbox` };
  }

  return { folder, kind: 'path' };
};

if (import.meta.main) {
  const root = fileURLToPath(new URL('..', import.meta.url));
  const stat = (path: string): ReturnType<typeof statSync> => statSync(path, { throwIfNoEntry: false });
  const resolved = resolveSandbox(process.argv.slice(2), root, {
    isFile: (path) => stat(path)?.isFile() === true,
    isFolder: (path) => stat(path)?.isDirectory() === true,
  });
  if (resolved.kind === 'refused') {
    process.stderr.write(`dev-sandbox: ${resolved.reason}\n`);
    process.exit(1);
  }
  if (resolved.kind === 'feature') {
    const made = spawnSync('npm', ['run', 'sandbox', '--', resolved.feature], { cwd: root, stdio: 'inherit' });
    if (made.status !== 0) {
      process.exit(made.status ?? 1);
    }
  }
  const run = spawnSync('npm', ['run', 'dev'], {
    cwd: root,
    env: { ...process.env, COMMANDER_SANDBOX: realpathSync(resolved.folder) },
    stdio: 'inherit',
  });
  process.exit(run.status ?? 1);
}
