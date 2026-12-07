import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { MARKER, type Probe, resolveSandbox } from './dev-sandbox.ts';

const ROOT = '/repo';
const USAGE = 'usage: npm run dev:sandbox -- <feature|path>';

const probe = (files: readonly string[], folders: readonly string[]): Probe => ({
  isFile: (path) => files.includes(path),
  isFolder: (path) => folders.includes(path),
});

describe('dev-sandbox', () => {
  describe('negative cases', () => {
    it('no_argument_is_refused', () => {
      assert.deepEqual(resolveSandbox([], ROOT, probe([], [])), { kind: 'refused', reason: USAGE });
    });

    it('two_arguments_are_refused', () => {
      assert.deepEqual(resolveSandbox(['demo', 'panels'], ROOT, probe([], [])), { kind: 'refused', reason: USAGE });
    });

    it('an_unknown_name_that_is_no_folder_is_refused', () => {
      assert.deepEqual(resolveSandbox(['nothing'], ROOT, probe([], [])), {
        kind: 'refused',
        reason: 'nothing is neither a feature with a case file nor a folder',
      });
    });

    it('a_folder_without_a_marker_is_refused', () => {
      assert.deepEqual(resolveSandbox(['/tmp/plain'], ROOT, probe([], ['/tmp/plain'])), {
        kind: 'refused',
        reason: '/tmp/plain holds no sandbox marker; make one with npm run sandbox',
      });
    });

    it('a_name_that_climbs_out_is_a_path_not_a_feature', () => {
      const result = resolveSandbox(['../demo'], ROOT, probe(['/repo/fixtures/sandboxes/../demo.toml'], []));
      assert.equal(result.kind, 'refused');
    });
  });

  describe('positive cases', () => {
    it('a_feature_opens_its_sandbox_folder', () => {
      const files = ['/repo/fixtures/sandboxes/demo.toml'];
      assert.deepEqual(resolveSandbox(['demo'], ROOT, probe(files, [])), {
        feature: 'demo',
        folder: '/repo/sandbox/demo',
        kind: 'feature',
      });
    });

    it('a_folder_with_a_marker_is_opened', () => {
      assert.deepEqual(resolveSandbox(['/tmp/s'], ROOT, probe([`/tmp/s/${MARKER}`], ['/tmp/s'])), {
        folder: '/tmp/s',
        kind: 'path',
      });
    });

    it('a_relative_path_is_resolved_against_the_root', () => {
      const result = resolveSandbox(
        ['sandbox/demo'],
        ROOT,
        probe([`/repo/sandbox/demo/${MARKER}`], ['/repo/sandbox/demo']),
      );
      assert.deepEqual(result, { folder: '/repo/sandbox/demo', kind: 'path' });
    });
  });
});
