import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

// The crate dependency guard (docs/quality.md, "Whole repository"): every edge between workspace crates must be in the
// table of docs/architecture/README.md, "Crates", and only the app and the e2e tests depend on commander-control;
// every crate root but commander-macos's forbids unsafe code; no module's source names `std::process` or `std::env`,
// reaches them another way (an alias of `std`, `extern crate`, `include!`, `#[path]`), depends on a third-party crate
// outside its short list, or has a build script; and no code of `crates/` or `modules/` starts an external program by
// its bare name, which the system would look up in `PATH`; and only the single deletion point and its short allowlist
// silence the ban of clippy.toml's `disallowed-methods`, which names the acts on the files of a zone and of a phone
// too; and nothing but commander-mtp's `acts.rs` sends a request that deletes, renames or moves on a phone.

export type DependencyKind = 'build' | 'dev' | 'normal';

export type Metadata = {
  readonly packages: readonly MetadataPackage[];
};

export type MetadataDependency = {
  readonly kind: 'build' | 'dev' | null;
  readonly name: string;
};

export type MetadataPackage = {
  readonly dependencies: readonly MetadataDependency[];
  readonly name: string;
  readonly targets: readonly MetadataTarget[];
};

// A target of a package: its kinds (`lib`, `bin`, `test`, ...) and its source file (`src_path` in `cargo metadata`).
export type MetadataTarget = {
  readonly kind: readonly string[];
  readonly path: string;
};

export type Violation = {
  readonly crate: string;
  readonly reason: string;
};

type Allowed = 'anything' | readonly string[];

type CargoMetadata = {
  readonly packages: readonly (Omit<MetadataPackage, 'targets'> & {
    readonly targets: readonly { readonly kind: readonly string[]; readonly src_path: string }[];
  })[];
};

const MODULE_PREFIX = 'commander-module-';
// The only crate allowed unsafe code, in its `ffi` module; every other crate root carries FORBID_UNSAFE.
const UNSAFE_CRATE = 'commander-macos';
const FORBID_UNSAFE = '#![forbid(unsafe_code)]';
// The targets whose source file is a crate root; tests, benches, examples and build scripts are not checked.
const ROOT_KINDS: ReadonlySet<string> = new Set(['bin', 'cdylib', 'dylib', 'lib', 'proc-macro', 'rlib', 'staticlib']);
const TESTING = 'commander-testing';
// The control of the running app by an agent: only the app and the e2e tests may depend on it.
const CONTROL = 'commander-control';
const CONTROL_USERS: ReadonlySet<string> = new Set(['commander-app', 'commander-e2e']);

// Who may depend on whom; a crate that does not exist yet keeps its row, so later plans add crates without editing it.
const TABLE: ReadonlyMap<string, Allowed> = new Map<string, Allowed>([
  ['commander-app', 'anything'],
  ['commander-content', ['commander-core']],
  ['commander-control', ['commander-core', 'commander-engine']],
  ['commander-core', []],
  ['commander-e2e', 'anything'],
  ['commander-engine', ['commander-content', 'commander-core', 'commander-html', 'commander-markdown']],
  ['commander-html', ['commander-core']],
  ['commander-macos', ['commander-core']],
  ['commander-markdown', ['commander-core']],
  ['commander-mtp', ['commander-core']],
  ['commander-operations', ['commander-core', 'commander-macos']],
  ['commander-sandbox', ['commander-core', 'commander-macos']],
  ['commander-store', ['commander-core']],
  ['commander-system', ['commander-core', 'commander-macos']],
  ['commander-testing', ['commander-core']],
]);

const MODULE_ALLOWED: Allowed = ['commander-core'];
// The third-party crates a module may use outside its tests: none of them starts a process or reads the environment.
const MODULE_THIRD_PARTY: ReadonlySet<string> = new Set(['serde', 'serde_json', 'thiserror', 'toml', 'tracing']);

const isModule = (name: string): boolean => name.startsWith(MODULE_PREFIX);

const allowedFor = (name: string): Allowed | undefined => (isModule(name) ? MODULE_ALLOWED : TABLE.get(name));

const isAllowed = (allowed: Allowed, dependency: string, kind: DependencyKind): boolean => {
  if (allowed === 'anything') {
    return true;
  }

  return allowed.includes(dependency) || (kind === 'dev' && dependency === TESTING);
};

// A dependency on commander-control (normal, dev or build) of a crate other than the app and the e2e tests.
const isControlOutsideItsUsers = (crate: string, dependency: string): boolean =>
  dependency === CONTROL && !CONTROL_USERS.has(crate);

const checkPackage = (pkg: MetadataPackage, workspace: ReadonlySet<string>): Violation[] => {
  const allowed = allowedFor(pkg.name);

  if (allowed === undefined) {
    return [{ crate: pkg.name, reason: 'the crate is not in the dependency table (scripts/check-crate-deps.ts)' }];
  }

  return pkg.dependencies
    .filter((dependency) => workspace.has(dependency.name))
    .map((dependency) => ({ kind: dependency.kind ?? ('normal' as const), name: dependency.name }))
    .filter(({ kind, name }) => !isAllowed(allowed, name, kind) || isControlOutsideItsUsers(pkg.name, name))
    .map(({ kind, name }) => ({
      crate: pkg.name,
      reason: isControlOutsideItsUsers(pkg.name, name)
        ? 'only the app and the e2e tests depend on commander-control'
        : isModule(pkg.name) && isModule(name)
          ? `a module never depends on another module (${name})`
          : `the ${kind} dependency on ${name} is outside the dependency table`,
    }));
};

const checkModuleExtras = (pkg: MetadataPackage, workspace: ReadonlySet<string>): Violation[] => {
  if (!isModule(pkg.name)) {
    return [];
  }
  const thirdParty = pkg.dependencies
    .filter((dependency) => dependency.kind !== 'dev' && !workspace.has(dependency.name))
    .filter((dependency) => !MODULE_THIRD_PARTY.has(dependency.name))
    .map((dependency) => ({
      crate: pkg.name,
      reason: `a module depends on no third-party crate outside its list (${dependency.name}, scripts/check-crate-deps.ts)`,
    }));
  const buildScripts = pkg.targets
    .filter((target) => target.kind.includes('custom-build'))
    .map((target) => ({ crate: pkg.name, reason: `a module has no build script (${target.path})` }));

  return [...thirdParty, ...buildScripts];
};

export const findViolations = (metadata: Metadata): Violation[] => {
  const workspace = new Set(metadata.packages.map((pkg) => pkg.name));

  return metadata.packages.flatMap((pkg) => [...checkPackage(pkg, workspace), ...checkModuleExtras(pkg, workspace)]);
};

// The inner attributes that open a crate root, comments left out: they come before any item, so a string or a
// commented-out line is never taken for one.
const leadingInnerAttributes = (source: string): string[] => {
  const attributes: string[] = [];
  let rest = withoutComments(source).trimStart();

  while (rest.startsWith('#![')) {
    let depth = 0;
    let end = 2;

    for (; end < rest.length; end += 1) {
      depth += rest[end] === '[' ? 1 : rest[end] === ']' ? -1 : 0;
      if (depth === 0) {
        break;
      }
    }
    attributes.push(rest.slice(0, end + 1).replace(/\s+/g, ''));
    rest = rest.slice(end + 1).trimStart();
  }

  return attributes;
};

const forbidsUnsafe = (source: string): boolean => leadingInnerAttributes(source).includes(FORBID_UNSAFE);

export const findUnsafeViolations = (metadata: Metadata, readSource: (path: string) => string): Violation[] =>
  metadata.packages
    .filter((pkg) => pkg.name !== UNSAFE_CRATE)
    .flatMap((pkg) =>
      pkg.targets
        .filter((target) => target.kind.some((kind) => ROOT_KINDS.has(kind)))
        .filter((target) => !forbidsUnsafe(readSource(target.path)))
        .map((target) => ({ crate: pkg.name, reason: `the crate root ${target.path} lacks ${FORBID_UNSAFE}` })),
    );

// A module starts no process and reads no environment: it runs a tool through `CommandRunner` and gets its places from
// the context. Comment lines are skipped, so a doc may name them.
const FORBIDDEN_PATH = /\bstd::\s*(?:process|env)\b/;
const FORBIDDEN_NAME = /\b(?:process|env)\b/;

const withoutComments = (source: string): string => source.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/\/\/.*$/gm, '');

// The text of every `std::{ ... }` group, nested groups included.
const stdGroups = (source: string): string[] => {
  const groups: string[] = [];

  for (const match of source.matchAll(/\bstd::\s*\{/g)) {
    let depth = 1;
    let end = match.index + match[0].length;

    while (depth > 0 && end < source.length) {
      depth += source[end] === '{' ? 1 : source[end] === '}' ? -1 : 0;
      end += 1;
    }
    groups.push(source.slice(match.index + match[0].length, end));
  }

  return groups;
};

// Other ways to reach `std::process` or `std::env`, or code from outside the module's `src`: an alias of `std`
// (`use std as s;`, `extern crate std as s;`, `use std::{self as s}`), any `extern crate`, `include!` and `#[path]`.
const FORBIDDEN_WAYS: readonly RegExp[] = [
  /\bstd\s+as\b/,
  /\bextern\s+crate\b/,
  /\binclude\s*!/,
  /#\s*(?:!\s*)?\[\s*path\b/,
];

const namesForbidden = (source: string): boolean => {
  const code = withoutComments(source);

  return (
    FORBIDDEN_PATH.test(code) ||
    FORBIDDEN_WAYS.some((way) => way.test(code)) ||
    stdGroups(code).some((group) => FORBIDDEN_NAME.test(group) || /\bself\s+as\b/.test(group))
  );
};

// `sourcesOf` lists a module's `src` folder: every `.rs` file, as its path and its text.
export type SourceFile = { readonly path: string; readonly text: string };

export const findModuleViolations = (
  metadata: Metadata,
  sourcesOf: (srcFolder: string) => readonly SourceFile[],
): Violation[] =>
  metadata.packages
    .filter((pkg) => isModule(pkg.name))
    .flatMap((pkg) =>
      [
        ...new Set(
          pkg.targets.filter((target) => target.kind.some((kind) => ROOT_KINDS.has(kind))).map((t) => dirname(t.path)),
        ),
      ]
        .flatMap((folder) => sourcesOf(folder))
        .filter((file) => namesForbidden(file.text))
        .map((file) => ({
          crate: pkg.name,
          reason: `${file.path} names std::process or std::env, or reaches them or other code another way`,
        })),
    );

// The program of `Command::new(...)` or of the command port's `.run(...)`: a string, or a constant of the same file.
const PROGRAM_CALL = /(?:\bCommand::new|\.run)\(\s*(?:"([^"]*)"|([A-Z][A-Z0-9_]*))\s*[,)]/g;
const STR_CONSTANT = /\bconst\s+([A-Z][A-Z0-9_]*)\s*:\s*&\s*(?:'static\s+)?str\s*=\s*"([^"]*)"/g;
const TEST_MODULE = /#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{/g;

// The code without its `#[cfg(test)] mod … { … }` blocks: tests may run a program by name.
const withoutTestModules = (code: string): string => {
  let kept = '';
  let from = 0;

  for (const match of code.matchAll(TEST_MODULE)) {
    if (match.index < from) {
      continue;
    }
    let depth = 1;
    let end = match.index + match[0].length;

    while (depth > 0 && end < code.length) {
      depth += code[end] === '{' ? 1 : code[end] === '}' ? -1 : 0;
      end += 1;
    }
    kept += code.slice(from, match.index);
    from = end;
  }

  return kept + code.slice(from);
};

const isTestFile = (path: string): boolean => /(?:^|\/)tests(?:\.rs$|\/)/.test(path);

// The programs a source starts by their bare name.
export const bareProgramsOf = (source: string): string[] => {
  const code = withoutTestModules(withoutComments(source));
  const constants = new Map([...code.matchAll(STR_CONSTANT)].map((match) => [match[1] ?? '', match[2] ?? '']));

  return [...code.matchAll(PROGRAM_CALL)]
    .map((match) => match[1] ?? constants.get(match[2] ?? ''))
    .filter((program): program is string => program !== undefined && !program.startsWith('/'));
};

const isCoreOrModule = (path: string): boolean => /(?:^|\/)(?:crates|modules)\/[^/]+\/src\//.test(path);

export const findBareProgramViolations = (
  metadata: Metadata,
  sourcesOf: (srcFolder: string) => readonly SourceFile[],
): Violation[] =>
  metadata.packages.flatMap((pkg) =>
    [
      ...new Set(
        pkg.targets
          .filter((target) => target.kind.some((kind) => ROOT_KINDS.has(kind)) && isCoreOrModule(target.path))
          .map((target) => dirname(target.path)),
      ),
    ]
      .flatMap((folder) => sourcesOf(folder))
      .filter((file) => !isTestFile(file.path))
      .flatMap((file) =>
        bareProgramsOf(file.text).map((program) => ({
          crate: pkg.name,
          reason: `${file.path} starts \`${program}\` by its bare name, looked up in PATH: give its absolute path`,
        })),
      ),
  );

// The only files that may silence the ban of clippy.toml's disallowed-methods, each with how many `expect`s it holds:
// one per banned call, so a second call never rides on an existing one.
const DELETION_POINT_ALLOWLIST: ReadonlyMap<string, number> = new Map([
  ['app/tauri/src/control/socket.rs', 1],
  ['app/tauri/src/lib.rs', 1],
  ['crates/macos/src/ffi.rs', 1],
  ['crates/macos/src/ffi/acts.rs', 2],
  ['crates/macos/src/trash.rs', 1],
  ['crates/mtp/src/files.rs', 3],
  ['crates/mtp/src/files/within.rs', 3],
  ['crates/mtp/src/files/writing.rs', 2],
  ['crates/mtp/src/probe/writing.rs', 3],
  ['crates/operations/src/deletion.rs', 9],
  ['crates/operations/src/volume_probe/ground.rs', 1],
  ['crates/store/src/aside.rs', 1],
  ['crates/store/src/atomic.rs', 1],
  ['crates/store/src/journal/rotate.rs', 1],
  ['crates/testing/src/fixture_tree.rs', 1],
  ['crates/testing/src/zone_acts.rs', 4],
]);
// The lint itself, which only an allowlisted file may expect, and the groups that hold it (`clippy::style`, which
// `clippy::all` holds, and `warnings`), which no file may silence.
const DISALLOWED_METHODS = /\bclippy\s*::\s*disallowed_methods\b/;
const HOLDING_GROUPS = /\bclippy\s*::\s*(?:all|style)\b|\bwarnings\b/;
const ATTRIBUTE_START = /#\s*(?:!\s*)?\[/g;
const LINT_LEVEL = /\b(allow|expect)\s*\(/g;
// A comment, a string or a char literal: blanked, so neither a comment nor a reason's text is taken for code.
const NOT_CODE = /\/\/.*$|\/\*[\s\S]*?\*\/|'(?:[^'\\\n]|\\[^'\n]{1,10})'|"(?:[^"\\]|\\[\s\S])*"/gm;

const blankNotCode = (source: string): string =>
  source.replace(NOT_CODE, (match) => (match.startsWith('"') ? '""' : match.startsWith("'") ? "' '" : ' '));

// The text between the opening bracket at `start - 1` and its match.
const balanced = (code: string, start: number, open: string, close: string): string => {
  let depth = 1;
  let end = start;

  while (depth > 0 && end < code.length) {
    depth += code[end] === open ? 1 : code[end] === close ? -1 : 0;
    end += 1;
  }

  return code.slice(start, end - 1);
};

type LintLevel = { readonly inner: boolean; readonly level: string; readonly lints: string };

// Every `allow(...)` and `expect(...)` of every attribute, `cfg_attr`'s included: whether its attribute is inner
// (`#![...]`, the whole module or crate), its level and its lints.
const lintLevels = (code: string): LintLevel[] =>
  [...code.matchAll(ATTRIBUTE_START)].flatMap((match) => {
    const attribute = balanced(code, match.index + match[0].length, '[', ']');
    const inner = match[0].includes('!');

    return [...attribute.matchAll(LINT_LEVEL)].map((level) => ({
      inner,
      level: level[1] ?? '',
      lints: balanced(attribute, level.index + level[0].length, '(', ')'),
    }));
  });

// A group that holds the lint anywhere, the lint in an inner attribute or allowed, or more `expect`s of it than the
// file's count.
const silences = (code: string, expects: number): boolean => {
  const levels = lintLevels(code);
  const named = levels.filter(({ lints }) => DISALLOWED_METHODS.test(lints));

  return (
    levels.some(({ lints }) => HOLDING_GROUPS.test(lints)) ||
    named.some(({ inner, level }) => inner || level === 'allow') ||
    named.length > expects
  );
};

/** Every `allow(clippy::disallowed_methods`, every inner `#![...]` naming it, every `expect` of it past the allowlist's
 * count for its file (none outside the allowlist), and every `allow` or `expect` of a group that holds the lint
 * (`clippy::all`, `clippy::style`, `warnings`) anywhere, `cfg_attr` included, in a Rust file of the workspace (paths
 * relative to the repository root); a comment or a string is not code. */
export const findDeletionPointViolations = (files: readonly SourceFile[]): Violation[] =>
  files
    .filter((file) => silences(blankNotCode(file.text), DELETION_POINT_ALLOWLIST.get(file.path) ?? 0))
    .map((file) => ({
      crate: 'workspace',
      reason: `${file.path} silences clippy::disallowed_methods: only the single deletion point may (docs/restrictions/deletion-safety.md)`,
    }));

// The acts on the files of a zone that only the single deletion point calls, the requests behind them on a phone, and the
// two that make an object there, as the phone would put it over another case of its name in silence, and the three that
// write into one: an edit changes whatever its handle means.
// Clippy says nothing of a ban that is gone.
const ACT_BANS = [
  ...['remove', 'rename', 'move_to', 'swap'].map((act) => `commander_core::ZoneFiles::${act}`),
  ...[
    'delete_object',
    'set_file_name',
    'move_object',
    'announce',
    'send_object',
    'begin_edit',
    'send_part',
    'end_edit',
  ].map((act) => `commander_mtp::acts::${act}`),
];

// Every one of `ACT_BANS` that the text of `clippy.toml` does not ban, a commented line counted as none.
export const findLostBans = (clippy: string): Violation[] => {
  const bans = clippy.split('\n').filter((line) => !line.trimStart().startsWith('#'));

  return ACT_BANS.filter((path) => !bans.some((line) => line.includes(`path = "${path}"`))).map((path) => ({
    crate: 'workspace',
    reason: `clippy.toml does not ban ${path}: only the files of the allowlist may call it (docs/restrictions/deletion-safety.md)`,
  }));
};

const MTP_SOURCES = 'crates/mtp/src/';
const PHONE_ACTS = `${MTP_SOURCES}acts.rs`;
const PHONE_CODES = `${MTP_SOURCES}codes.rs`;
// The body of `Op::changes` up to the end of its arm for `true`: the one list of what changes a phone.
const CHANGING_ARM = /\bfn\s+changes\s*\([^)]*\)[^{]*\{\s*match\s+self\s*\{([^}]*?)=>\s*true\b/;
// Called on a turn, or with it as the first argument: so the operation is one of the first two.
const SENDS_AN_OPERATION =
  /(?:\.|::)\s*(?:act|act_with|ask|ask_plainly|command|read|read_all|read_as|read_at_most|write|write_plainly)\s*\(\s*(?:(?:&\s*(?:mut\s+)?)?(\w+)\s*,\s*)?(?:\w+\s*::\s*)*(\w+)\b/g;
// What makes an object or writes into one: the writing probe, behind its fence, and the session's own tests, on a phone
// in memory, send these themselves.
const PHONE_WRITES: ReadonlySet<string> = new Set([
  'BeginEditObject',
  'EndEditObject',
  'SendObject',
  'SendObjectInfo',
  'SendPartialObject',
  'TruncateObject',
]);
// The sources that name an operation that changes a phone without sending it: the operations themselves, the questions
// about them, the probe's words and its phone in memory. Tests name them too.
const PHONE_ACT_NAMERS: ReadonlySet<string> = new Set(
  ['abilities', 'codes', 'probe/reading', 'probe/writable_phone', 'session/act', 'session/limits'].map(
    (name) => `${MTP_SOURCES}${name}.rs`,
  ),
);
const PHONE_WRITERS = /^crates\/mtp\/src\/(?:probe\/writing|session\/(?:testing|turn\/tests|tests\/\w+))\.rs$/;

const changingOperations = (codes: string): ReadonlySet<string> => {
  const arm = CHANGING_ARM.exec(blankNotCode(codes))?.[1] ?? '';

  return new Set([...arm.matchAll(/\b(?:Self|Op)\s*::\s*(\w+)/g)].map((match) => match[1] ?? ''));
};

/** Every request that changes a phone, by `Op::changes` of `crates/mtp/src/codes.rs`, named in a call of a turn outside
 * `crates/mtp/src/acts.rs`, and every mention of one outside `PHONE_ACT_NAMERS` and the tests, so that it cannot be
 * handed on in a variable; the writes of `PHONE_WRITERS` left out. Clippy sees the calls of `acts.rs`, not the same
 * request sent by hand. */
export const findPhoneActViolations = (files: readonly SourceFile[]): Violation[] => {
  const changing = changingOperations(files.find((file) => file.path === PHONE_CODES)?.text ?? '');

  if (changing.size === 0) {
    return [
      {
        crate: 'commander-mtp',
        reason: `${PHONE_CODES} does not say which operations change a phone (\`Op::changes\`)`,
      },
    ];
  }

  return files
    .filter((file) => file.path.startsWith(MTP_SOURCES) && file.path !== PHONE_ACTS)
    .flatMap((file) => {
      const code = blankNotCode(file.text);
      const sent = [...code.matchAll(SENDS_AN_OPERATION)].flatMap((match) => [match[1] ?? '', match[2] ?? '']);
      const mayName = PHONE_ACT_NAMERS.has(file.path) || isTestFile(file.path);
      const words = mayName ? [] : [...code.matchAll(/\b[A-Z]\w+/g)].map((match) => match[0]);
      const mayWrite = PHONE_WRITERS.test(file.path);

      return [...new Set([...sent, ...words])]
        .filter((operation) => changing.has(operation) && !(mayWrite && PHONE_WRITES.has(operation)))
        .map((operation) => ({
          crate: 'commander-mtp',
          reason: `${file.path} sends or names ${operation}: only ${PHONE_ACTS} may (docs/restrictions/deletion-safety.md)`,
        }));
    });
};

const rustFiles = (folder: string): SourceFile[] =>
  readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const path = join(folder, entry.name);

    if (entry.isDirectory()) {
      return rustFiles(path);
    }

    return entry.name.endsWith('.rs') ? [{ path, text: readFileSync(path, 'utf8') }] : [];
  });

const readMetadata = (): Metadata => {
  const cargo = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--locked'], {
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    }),
  ) as CargoMetadata;

  return {
    packages: cargo.packages.map((pkg) => ({
      ...pkg,
      targets: pkg.targets.map((target) => ({ kind: target.kind, path: target.src_path })),
    })),
  };
};

if (import.meta.main) {
  const metadata = readMetadata();
  const sources = ['crates', 'modules', 'app/tauri/src'].flatMap((folder) => rustFiles(folder));
  const violations = [
    ...findViolations(metadata),
    ...findUnsafeViolations(metadata, (path) => readFileSync(path, 'utf8')),
    ...findModuleViolations(metadata, rustFiles),
    ...findBareProgramViolations(metadata, rustFiles),
    ...findDeletionPointViolations(sources),
    ...findPhoneActViolations(sources),
    ...findLostBans(readFileSync('clippy.toml', 'utf8')),
  ];

  for (const violation of violations) {
    process.stderr.write(`check-crate-deps: ${violation.crate}: ${violation.reason}\n`);
  }

  process.exitCode = violations.length > 0 ? 1 : 0;
}
