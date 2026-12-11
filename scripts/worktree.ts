import { execFileSync } from 'node:child_process';
import { existsSync, symlinkSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// `npm run worktree -- add <NNN> <name>` and `npm run worktree -- remove <NNN>` (docs/workflow.md, "Worktrees"): a
// global plan's sibling worktree, ready for the hooks, and its removal after the squash-merge. `add` makes the branch
// `feat/NNN-<name>` and the worktree `../<repo>-NNN`, links the main checkout's `node_modules` and installs the hooks
// there; `remove` unlocks the sandboxes' locked copies, then lets git remove the worktree, which it refuses while the
// worktree has changes. The branch is kept.

const NUMBER = /^\d{3}$/u;
const NAME = /^[a-z0-9]+(?:-[a-z0-9]+)*$/u;
const USAGE = 'usage: npm run worktree -- add <NNN> <name> | remove <NNN>';

export type Request =
  | { readonly branch: string; readonly kind: 'add'; readonly path: string }
  | { readonly kind: 'refused'; readonly reason: string }
  | { readonly kind: 'remove'; readonly path: string };

export const parseRequest = (args: readonly string[], root: string): Request => {
  const [verb, number, name, ...rest] = args;
  if (rest.length > 0 || number === undefined || !NUMBER.test(number)) {
    return { kind: 'refused', reason: USAGE };
  }
  const path = join(dirname(root), `${basename(root)}-${number}`);
  if (verb === 'add' && name !== undefined && NAME.test(name)) {
    return { branch: `feat/${number}-${name}`, kind: 'add', path };
  }
  if (verb === 'remove' && name === undefined) {
    return { kind: 'remove', path };
  }

  return { kind: 'refused', reason: USAGE };
};

const run = (command: string, args: readonly string[], cwd: string): void => {
  execFileSync(command, args, { cwd, stdio: 'inherit' });
};

if (import.meta.main) {
  const root = fileURLToPath(new URL('..', import.meta.url)).replace(/\/$/u, '');
  const request = parseRequest(process.argv.slice(2), root);
  if (request.kind === 'refused') {
    process.stderr.write(`worktree: ${request.reason}\n`);
    process.exit(2);
  }
  if (request.kind === 'add') {
    run('git', ['worktree', 'add', request.path, '-b', request.branch], root);
    symlinkSync(join(root, 'node_modules'), join(request.path, 'node_modules'));
    run(join(root, 'node_modules', '.bin', 'husky'), [], request.path);
    process.stdout.write(
      `worktree: ${request.path} on ${request.branch}, hooks installed.\n` +
        `worktree: to build into the main checkout's target while nothing else builds there:\n` +
        `  export CARGO_TARGET_DIR=${join(root, 'target')}\n`,
    );
  } else {
    if (existsSync(join(request.path, 'sandbox'))) {
      run('chflags', ['-R', 'nouchg', join(request.path, 'sandbox')], root);
    }
    run('git', ['worktree', 'remove', request.path], root);
    process.stdout.write(`worktree: ${request.path} removed; its branch is kept.\n`);
  }
}
