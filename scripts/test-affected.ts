import { execFileSync, spawnSync } from 'node:child_process';
import { dirname, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

// The pre-push hook's tests (docs/quality.md, "Layer 5"): only what the changes since `origin/main` can break. A
// changed crate brings every crate that depends on it, dev-dependencies included; a workspace-wide file brings every
// crate; a change under `app/ui/` or to the npm manifests brings the UI's tests. Each part runs with its coverage
// floor. `npm run pre-push` stays the full run, for the squash-merge and CI.

export type Affected = {
  readonly rust: 'all' | readonly string[];
  readonly ui: boolean;
};

export type Crate = {
  readonly dependencies: readonly string[];
  readonly folder: string;
  readonly name: string;
};

// Files every crate's build or tests read: a change to one of them runs every Rust test.
const RUST_WIDE = [
  'Cargo.toml',
  'Cargo.lock',
  'rust-toolchain.toml',
  'clippy.toml',
  '.config/',
  '.cargo/',
  'fixtures/',
];
const UI_WIDE = ['app/ui/', 'package.json', 'package-lock.json'];

const matches = (file: string, prefixes: readonly string[]): boolean =>
  prefixes.some((prefix) => (prefix.endsWith('/') ? file.startsWith(prefix) : file === prefix));

const owner = (file: string, crates: readonly Crate[]): Crate | undefined =>
  crates.find((crate) => file.startsWith(`${crate.folder}/`));

const withDependents = (changed: ReadonlySet<string>, crates: readonly Crate[]): readonly string[] => {
  const affected = new Set(changed);
  let grew = true;
  while (grew) {
    grew = false;
    for (const crate of crates) {
      if (!affected.has(crate.name) && crate.dependencies.some((name) => affected.has(name))) {
        affected.add(crate.name);
        grew = true;
      }
    }
  }

  return [...affected].sort();
};

export const affectedBy = (files: readonly string[], crates: readonly Crate[]): Affected => {
  const ui = files.some((file) => matches(file, UI_WIDE));
  if (files.some((file) => matches(file, RUST_WIDE))) {
    return { rust: 'all', ui };
  }
  const changed = new Set(files.flatMap((file) => owner(file, crates)?.name ?? []));
  const rust = withDependents(changed, crates);

  return { rust: rust.length === crates.length && rust.length > 0 ? 'all' : rust, ui };
};

const COVERAGE = [
  'llvm-cov',
  'nextest',
  '--locked',
  '--fail-under-lines',
  '90',
  '--ignore-filename-regex',
  '(app/tauri|crates/sandbox)/src/main.rs',
];

export const rustArguments = (rust: Affected['rust']): readonly string[] =>
  rust === 'all' ? [...COVERAGE, '--workspace'] : [...COVERAGE, ...rust.flatMap((name) => ['-p', name])];

type CargoMetadata = {
  readonly packages: readonly {
    readonly dependencies: readonly { readonly name: string; readonly path?: string }[];
    readonly manifest_path: string;
    readonly name: string;
  }[];
};

const git = (args: readonly string[]): string => execFileSync('git', args, { encoding: 'utf8' }).trim();

const lines = (text: string): readonly string[] => text.split('\n').filter((line) => line !== '');

// The base the changes are taken from: `AFFECTED_BASE` when set, else where HEAD left `origin/main`; none means a full
// run.
const findBase = (): string | undefined => {
  const named = process.env.AFFECTED_BASE;
  if (named !== undefined && named !== '') {
    return named;
  }
  try {
    return git(['merge-base', 'HEAD', 'origin/main']);
  } catch {
    return undefined;
  }
};

const readCrates = (root: string): readonly Crate[] => {
  const metadata = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--locked'], {
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    }),
  ) as CargoMetadata;

  return metadata.packages.map((pkg) => ({
    dependencies: pkg.dependencies.flatMap((dependency) => (dependency.path === undefined ? [] : [dependency.name])),
    folder: relative(root, dirname(pkg.manifest_path)),
    name: pkg.name,
  }));
};

const run = (command: string, args: readonly string[]): void => {
  const result = spawnSync(command, args, { stdio: 'inherit' });
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
};

if (import.meta.main) {
  const root = fileURLToPath(new URL('..', import.meta.url));
  const crates = readCrates(root);
  const base = findBase();
  const affected: Affected =
    base === undefined
      ? { rust: 'all', ui: true }
      : affectedBy(
          [...lines(git(['diff', '--name-only', base])), ...lines(git(['ls-files', '--others', '--exclude-standard']))],
          crates,
        );
  const rust = affected.rust === 'all' ? 'all' : affected.rust.join(', ') || 'none';
  process.stdout.write(`test-affected: base ${base ?? 'none (full run)'}; rust: ${rust}; ui: ${String(affected.ui)}\n`);
  if (affected.rust === 'all' || affected.rust.length > 0) {
    run('cargo', rustArguments(affected.rust));
  }
  if (affected.ui) {
    run('npm', ['run', 'test:cov:ui']);
  }
}
