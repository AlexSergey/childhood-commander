import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { bridgeTarget, hostTriple } from './build-bridge.ts';

const RUSTC = [
  'rustc 1.95.0 (abcdef 2026-01-01)',
  'binary: rustc',
  'host: aarch64-apple-darwin',
  'release: 1.95.0',
].join('\n');

describe('build-bridge', () => {
  describe('negative cases', () => {
    it('no host line is no triple', () => {
      assert.equal(hostTriple('rustc 1.95.0\nrelease: 1.95.0\n'), null);
    });
  });

  describe('positive cases', () => {
    it("names the binary with the host's triple", () => {
      assert.equal(
        bridgeTarget('/repo', 'aarch64-apple-darwin'),
        '/repo/app/tauri/binaries/commander-control-bridge-aarch64-apple-darwin',
      );
    });

    it('reads the host line among the others', () => {
      assert.equal(hostTriple(RUSTC), 'aarch64-apple-darwin');
    });
  });
});
