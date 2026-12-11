import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { affectedBy, type Crate, rustArguments } from './test-affected.ts';

const CRATES: readonly Crate[] = [
  { dependencies: [], folder: 'crates/core', name: 'commander-core' },
  { dependencies: ['commander-core'], folder: 'crates/testing', name: 'commander-testing' },
  { dependencies: ['commander-core', 'commander-testing'], folder: 'crates/engine', name: 'commander-engine' },
  { dependencies: ['commander-core'], folder: 'crates/store', name: 'commander-store' },
  { dependencies: ['commander-engine'], folder: 'app/tauri', name: 'commander-app' },
  { dependencies: ['commander-core'], folder: 'modules/demo', name: 'commander-module-demo' },
];

describe('test-affected', () => {
  describe('negative cases', () => {
    it('docs_and_scripts_run_no_crate_and_no_ui', () => {
      assert.deepEqual(affectedBy(['docs/plans/README.md', 'scripts/check-locks.ts', 'README.md'], CRATES), {
        rust: [],
        ui: false,
      });
    });

    it('a_folder_that_only_starts_like_a_crate_runs_nothing', () => {
      assert.deepEqual(affectedBy(['crates/core-notes.md', 'crates/coreless/lib.rs'], CRATES).rust, []);
    });

    it('a_crate_nothing_depends_on_runs_alone', () => {
      assert.deepEqual(affectedBy(['modules/demo/src/lib.rs'], CRATES), {
        rust: ['commander-module-demo'],
        ui: false,
      });
    });

    it('a_manifest_of_the_ui_alone_runs_no_crate', () => {
      assert.deepEqual(affectedBy(['app/ui/package.json'], CRATES), { rust: [], ui: true });
    });
  });

  describe('positive cases', () => {
    it('a_changed_crate_runs_with_every_crate_that_depends_on_it', () => {
      assert.deepEqual(affectedBy(['crates/testing/src/lib.rs'], CRATES).rust, [
        'commander-app',
        'commander-engine',
        'commander-testing',
      ]);
    });

    it('the_root_crate_runs_the_whole_workspace', () => {
      assert.equal(affectedBy(['crates/core/src/entry.rs'], CRATES).rust, 'all');
    });

    it('a_workspace_wide_file_runs_every_crate', () => {
      for (const file of ['Cargo.lock', 'Cargo.toml', '.config/nextest.toml', 'fixtures/trees/a.txt']) {
        assert.equal(affectedBy([file], CRATES).rust, 'all', file);
      }
    });

    it('a_ui_source_or_the_npm_lock_runs_the_ui', () => {
      assert.equal(affectedBy(['app/ui/src/panel/Panel.tsx'], CRATES).ui, true);
      assert.equal(affectedBy(['package-lock.json'], CRATES).ui, true);
    });

    it('the_arguments_name_the_crates_or_the_workspace', () => {
      assert.deepEqual(rustArguments(['commander-store']).slice(-2), ['-p', 'commander-store']);
      assert.equal(rustArguments('all').at(-1), '--workspace');
      assert.ok(rustArguments('all').includes('--fail-under-lines'));
    });
  });
});
