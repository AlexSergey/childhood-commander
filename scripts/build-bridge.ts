import { execFileSync, spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// `node scripts/build-bridge.ts`, run by `npm run build` before `tauri build` (docs/plans/029-agent-control, 03/03):
// builds the bridge an agent starts and puts it where Tauri's `externalBin` looks for it, named with the host's triple.

const HOST = /^host: (\S+)$/mu;

/** The host's triple from the output of `rustc -vV` (its `host: ` line); `null` without one. */
export const hostTriple = (rustcVersion: string): null | string => HOST.exec(rustcVersion)?.[1] ?? null;

/** `app/tauri/binaries/commander-control-bridge-<triple>` under `root`, the name Tauri's `externalBin` looks for. */
export const bridgeTarget = (root: string, triple: string): string =>
  join(root, 'app', 'tauri', 'binaries', `commander-control-bridge-${triple}`);

if (import.meta.main) {
  const root = fileURLToPath(new URL('..', import.meta.url)).replace(/\/$/u, '');
  const triple = hostTriple(execFileSync('rustc', ['-vV'], { encoding: 'utf8' }));
  if (triple === null) {
    process.stderr.write('build-bridge: rustc -vV names no host.\n');
    process.exit(1);
  }
  const built = spawnSync(
    'cargo',
    ['build', '--release', '--locked', '-p', 'commander-control', '--bin', 'commander-control-bridge'],
    { cwd: root, stdio: 'inherit' },
  );
  if (built.status !== 0) {
    process.exit(built.status ?? 1);
  }
  const target = bridgeTarget(root, triple);
  mkdirSync(dirname(target), { recursive: true });
  copyFileSync(join(root, 'target', 'release', 'commander-control-bridge'), target);
  chmodSync(target, 0o755);
}
