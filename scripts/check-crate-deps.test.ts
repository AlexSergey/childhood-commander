import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { describe, it } from 'node:test';

import {
  bareProgramsOf,
  findBareProgramViolations,
  findDeletionPointViolations,
  findLostBans,
  findModuleViolations,
  findPhoneActViolations,
  findUnsafeViolations,
  findViolations,
  type MetadataDependency,
  type MetadataPackage,
  type MetadataTarget,
  type SourceFile,
  type Violation,
} from './check-crate-deps.ts';

const crate = (name: string, dependencies: readonly MetadataDependency[] = []): MetadataPackage => ({
  dependencies,
  name,
  targets: [],
});

const withTargets = (name: string, targets: readonly MetadataTarget[]): MetadataPackage => ({
  dependencies: [],
  name,
  targets,
});

const target = (kind: string, path: string): MetadataTarget => ({ kind: [kind], path });

const FORBIDDING = '//! A crate.\n\n#![forbid(unsafe_code)]\n\nmod a;\n';

// Every source forbids unsafe code but the ones named in `without`.
const sources =
  (...without: readonly string[]) =>
  (path: string): string =>
    without.includes(path) ? '//! A crate.\n\nmod a;\n' : FORBIDDING;

const normal = (name: string): MetadataDependency => ({ kind: null, name });
const dev = (name: string): MetadataDependency => ({ kind: 'dev', name });
const build = (name: string): MetadataDependency => ({ kind: 'build', name });

const LIBRARIES = ['commander-core', 'commander-macos', 'commander-system', 'commander-store', 'commander-engine'].map(
  (name) => crate(name),
);

const check = (...packages: readonly MetadataPackage[]): Violation[] =>
  findViolations({ packages: [...LIBRARIES, ...packages] });

describe('findViolations', () => {
  describe('negative cases', () => {
    it('fails on a module depending on another module', () => {
      const violations = check(
        crate('commander-module-demo'),
        crate('commander-module-viewer', [normal('commander-core'), normal('commander-module-demo')]),
      );

      assert.deepEqual(violations, [
        {
          crate: 'commander-module-viewer',
          reason: 'a module never depends on another module (commander-module-demo)',
        },
      ]);
    });

    it('fails on a module depending on anything but the core', () => {
      assert.equal(check(crate('commander-module-demo', [normal('commander-store')])).length, 1);
    });

    it('fails on the engine depending on the store', () => {
      const violations = findViolations({
        packages: [
          crate('commander-core'),
          crate('commander-store'),
          crate('commander-engine', [normal('commander-store')]),
        ],
      });

      assert.equal(violations.length, 1);
      assert.match(violations[0]?.reason ?? '', /normal dependency on commander-store/);
    });

    it('refuses operations depending on engine', () => {
      assert.equal(check(crate('commander-operations', [normal('commander-engine')])).length, 1);
    });

    it('refuses operations depending on store', () => {
      assert.equal(check(crate('commander-operations', [normal('commander-store')])).length, 1);
    });

    it('refuses the sandbox crate depending on the engine', () => {
      assert.equal(check(crate('commander-sandbox', [normal('commander-engine')])).length, 1);
    });

    it('refuses commander-content depending on commander-engine', () => {
      const violations = check(crate('commander-content', [normal('commander-core'), normal('commander-engine')]));

      assert.equal(violations.length, 1);
      assert.match(violations[0]?.reason ?? '', /normal dependency on commander-engine/);
    });

    it('refuses commander-html depending on commander-engine', () => {
      const violations = check(crate('commander-html', [normal('commander-core'), normal('commander-engine')]));

      assert.equal(violations.length, 1);
      assert.match(violations[0]?.reason ?? '', /normal dependency on commander-engine/);
    });

    it('refuses commander-markdown depending on commander-engine', () => {
      const violations = check(crate('commander-markdown', [normal('commander-core'), normal('commander-engine')]));

      assert.equal(violations.length, 1);
      assert.match(violations[0]?.reason ?? '', /normal dependency on commander-engine/);
    });

    it('refuses engine depending on system', () => {
      assert.equal(check(crate('commander-engine', [normal('commander-system')])).length, 1);
    });

    it('refuses mtp depending on system', () => {
      assert.equal(check(crate('commander-mtp', [normal('commander-system')])).length, 1);
    });

    it('refuses a module depending on engine', () => {
      assert.equal(check(crate('commander-module-demo', [normal('commander-engine')])).length, 1);
    });

    it('fails on the core depending on anything in the workspace', () => {
      const violations = findViolations({
        packages: [
          crate('commander-macos'),
          crate('commander-core', [normal('commander-macos'), { kind: 'build', name: 'commander-macos' }]),
        ],
      });

      assert.equal(violations.length, 2);
    });

    it('fails on an unknown workspace crate', () => {
      const violations = check(crate('commander-misc'));

      assert.equal(violations.length, 1);
      assert.match(violations[0]?.reason ?? '', /not in the dependency table/);
    });

    it('fails on a dev-dependency outside the table', () => {
      const violations = check(crate('commander-store', [dev('commander-engine')]));

      assert.equal(violations.length, 1);
      assert.match(violations[0]?.reason ?? '', /dev dependency on commander-engine/);
    });

    it('fails on commander-testing as a normal dependency of a library', () => {
      assert.equal(
        check(crate('commander-testing'), crate('commander-system', [normal('commander-testing')])).length,
        1,
      );
    });

    it('fails on a module depending on a third-party crate outside its list', () => {
      const viewer = crate('commander-module-viewer', [normal('commander-core'), normal('duct')]);

      assert.deepEqual(check(viewer), [
        {
          crate: 'commander-module-viewer',
          reason: 'a module depends on no third-party crate outside its list (duct, scripts/check-crate-deps.ts)',
        },
      ]);
    });

    it('fails on a module with a build script', () => {
      const viewer = withTargets('commander-module-viewer', [
        target('lib', 'modules/viewer/src/lib.rs'),
        target('custom-build', 'modules/viewer/build.rs'),
      ]);

      assert.deepEqual(check(viewer), [
        { crate: 'commander-module-viewer', reason: 'a module has no build script (modules/viewer/build.rs)' },
      ]);
    });

    it('fails on the store depending on the macOS crate', () => {
      assert.equal(check(crate('commander-store', [normal('commander-macos')])).length, 1);
    });

    it('refuses a crate other than the app and e2e depending on commander-control', () => {
      const control = crate('commander-control', [normal('commander-core'), normal('commander-engine')]);

      for (const dependency of [normal('commander-control'), dev('commander-control'), build('commander-control')]) {
        assert.deepEqual(check(control, crate('commander-sandbox', [dependency])), [
          { crate: 'commander-sandbox', reason: 'only the app and the e2e tests depend on commander-control' },
        ]);
      }
    });

    it('refuses commander-control depending on the store', () => {
      const violations = check(crate('commander-control', [normal('commander-store')]));

      assert.equal(violations.length, 1);
      assert.match(violations[0]?.reason ?? '', /normal dependency on commander-store/);
    });
  });

  describe('positive cases', () => {
    it('passes a workspace shaped like the current one', () => {
      assert.deepEqual(
        findViolations({
          packages: [
            crate('commander-app', [normal('tauri'), { kind: 'build', name: 'tauri-build' }]),
            crate('commander-app', [normal('commander-core')]),
            crate('commander-core', [normal('serde'), dev('proptest')]),
            crate('commander-e2e', [dev('commander-testing')]),
            crate('commander-testing', [normal('commander-core'), normal('tempfile')]),
          ],
        }),
        [],
      );
    });

    it('passes every edge of the table', () => {
      assert.deepEqual(
        check(
          crate('commander-system', [normal('commander-core'), normal('commander-macos')]),
          crate('commander-store', [normal('commander-core')]),
          crate('commander-engine', [normal('commander-core'), normal('commander-html'), normal('commander-markdown')]),
          crate('commander-macos', [normal('commander-core')]),
          crate('commander-module-demo', [normal('commander-core')]),
        ),
        [],
      );
    });

    it('allows operations on core and macos', () => {
      assert.deepEqual(check(crate('commander-operations', [normal('commander-core'), normal('commander-macos')])), []);
    });

    it('allows commander-html on the core', () => {
      assert.deepEqual(check(crate('commander-html', [normal('commander-core'), normal('html5ever')])), []);
    });

    it('allows mtp on core', () => {
      assert.deepEqual(check(crate('commander-mtp', [normal('commander-core')])), []);
    });

    it('allows the sandbox crate on the core and macos', () => {
      assert.deepEqual(check(crate('commander-sandbox', [normal('commander-core'), normal('commander-macos')])), []);
    });

    it('allows commander-testing as a dev-dependency anywhere', () => {
      assert.deepEqual(
        check(
          crate('commander-testing', [normal('commander-core')]),
          crate('commander-module-demo', [dev('commander-testing')]),
        ),
        [],
      );
    });

    it('allows commander-control on the core and the engine', () => {
      assert.deepEqual(
        check(
          crate('commander-control', [normal('commander-core'), normal('commander-engine'), dev('commander-testing')]),
        ),
        [],
      );
    });

    it('allows the app and e2e to depend on commander-control', () => {
      assert.deepEqual(
        check(
          crate('commander-control', [normal('commander-core'), normal('commander-engine')]),
          crate('commander-app', [normal('commander-control')]),
          crate('commander-e2e', [dev('commander-control')]),
        ),
        [],
      );
    });

    it('allows the app and e2e to depend on everything', () => {
      const everything = ['commander-core', 'commander-store', 'commander-engine', 'commander-module-demo'].map(normal);

      assert.deepEqual(
        check(
          crate('commander-module-demo'),
          crate('commander-app', everything),
          crate(
            'commander-e2e',
            everything.map((d) => dev(d.name)),
          ),
        ),
        [],
      );
    });

    it('allows a module its third-party crates, and any crate in its tests', () => {
      const viewer = crate('commander-module-viewer', [
        normal('commander-core'),
        normal('serde'),
        normal('serde_json'),
        normal('thiserror'),
        normal('toml'),
        normal('tracing'),
        dev('proptest'),
      ]);

      assert.deepEqual(check(viewer), []);
    });

    it('ignores dependencies outside the workspace', () => {
      assert.deepEqual(check(crate('commander-module-demo', [normal('serde'), dev('tempfile')])), []);
    });
  });
});

describe('findUnsafeViolations', () => {
  describe('negative cases', () => {
    it('fails on a crate root without #![forbid(unsafe_code)]', () => {
      const violations = findUnsafeViolations(
        { packages: [withTargets('commander-store', [target('lib', 'crates/store/src/lib.rs')])] },
        sources('crates/store/src/lib.rs'),
      );

      assert.deepEqual(violations, [
        { crate: 'commander-store', reason: 'the crate root crates/store/src/lib.rs lacks #![forbid(unsafe_code)]' },
      ]);
    });

    it('fails on each root of a crate with a library and a binary', () => {
      const app = withTargets('commander-app', [
        target('staticlib', 'app/tauri/src/lib.rs'),
        target('bin', 'app/tauri/src/main.rs'),
      ]);

      assert.equal(findUnsafeViolations({ packages: [app] }, sources('app/tauri/src/main.rs')).length, 1);
    });

    it('does not take the line in a comment for the attribute', () => {
      const commented = (): string => '// #![forbid(unsafe_code)] is missing\nmod a;\n';

      assert.equal(
        findUnsafeViolations({ packages: [withTargets('commander-core', [target('lib', 'core.rs')])] }, commented)
          .length,
        1,
      );
    });
  });

  describe('negative cases, the attribute hidden', () => {
    const rootOf = (text: string): Violation[] =>
      findUnsafeViolations({ packages: [withTargets('commander-core', [target('lib', 'core.rs')])] }, () => text);

    it('does not take the attribute inside a block comment for it', () => {
      const text = '#![expect(unsafe_code, reason = "x")]\n/*\n#![forbid(unsafe_code)]\n*/\npub fn f() { unsafe {} }\n';

      assert.equal(rootOf(text).length, 1);
    });

    it('does not take the attribute inside a string after an item for it', () => {
      const text = 'mod a;\nconst S: &str = r#"\n#![forbid(unsafe_code)]\n"#;\n';

      assert.equal(rootOf(text).length, 1);
    });
  });

  describe('positive cases', () => {
    it('passes a root whose attribute follows doc comments and other attributes, spaced', () => {
      const text =
        '//! A crate.\n/* a note */\n#![cfg_attr(test, allow(dead_code))]\n#![ forbid( unsafe_code ) ]\nmod a;\n';

      assert.deepEqual(
        findUnsafeViolations({ packages: [withTargets('commander-core', [target('lib', 'core.rs')])] }, () => text),
        [],
      );
    });

    it('passes commander-macos without the line', () => {
      const macos = withTargets('commander-macos', [target('lib', 'crates/macos/src/lib.rs')]);

      assert.deepEqual(findUnsafeViolations({ packages: [macos] }, sources('crates/macos/src/lib.rs')), []);
    });

    it('passes crate roots that forbid unsafe code', () => {
      const packages = [
        withTargets('commander-core', [target('lib', 'crates/core/src/lib.rs')]),
        withTargets('commander-app', [target('rlib', 'app/tauri/src/lib.rs'), target('bin', 'app/tauri/src/main.rs')]),
      ];

      assert.deepEqual(findUnsafeViolations({ packages }, sources()), []);
    });

    it('ignores tests, benches, examples and build scripts', () => {
      const store = withTargets('commander-store', [
        target('lib', 'crates/store/src/lib.rs'),
        target('test', 'crates/store/tests/files.rs'),
        target('bench', 'crates/store/benches/save.rs'),
        target('example', 'crates/store/examples/demo.rs'),
        target('custom-build', 'crates/store/build.rs'),
      ]);

      assert.deepEqual(
        findUnsafeViolations(
          { packages: [store] },
          sources(
            'crates/store/tests/files.rs',
            'crates/store/benches/save.rs',
            'crates/store/examples/demo.rs',
            'crates/store/build.rs',
          ),
        ),
        [],
      );
    });
  });
});

const moduleWith = (...files: readonly SourceFile[]): Violation[] =>
  findModuleViolations(
    {
      packages: [
        withTargets('commander-module-demo', [target('lib', '/m/demo/src/lib.rs')]),
        withTargets('commander-core', [target('lib', '/c/src/lib.rs')]),
      ],
    },
    (folder) => (folder === '/m/demo/src' ? files : [{ path: '/c/src/lib.rs', text: 'use std::process::Command;' }]),
  );

describe('findModuleViolations', () => {
  describe('negative cases', () => {
    it('fails on a module naming std::process', () => {
      const text = 'fn run() { std::process::Command::new("x"); }';

      assert.deepEqual(moduleWith({ path: '/m/demo/src/tool.rs', text }), [
        {
          crate: 'commander-module-demo',
          reason: '/m/demo/src/tool.rs names std::process or std::env, or reaches them or other code another way',
        },
      ]);
    });

    it('fails on a module naming std::env', () => {
      assert.equal(moduleWith({ path: '/m/demo/src/a.rs', text: 'let v = std::env::var("HOME");' }).length, 1);
    });

    it('fails on a use that groups std::env or std::process', () => {
      assert.equal(moduleWith({ path: '/m/demo/src/a.rs', text: 'use std::{env, fmt};' }).length, 1);
      assert.equal(moduleWith({ path: '/m/demo/src/b.rs', text: 'use std::{fmt, process::Command};' }).length, 1);
    });

    it('fails on a multi-line and on a nested group', () => {
      assert.equal(moduleWith({ path: '/m/demo/src/a.rs', text: 'use std::{\n    env,\n    fmt,\n};' }).length, 1);
      assert.equal(moduleWith({ path: '/m/demo/src/b.rs', text: 'use std::{path::{Path}, env};' }).length, 1);
    });

    it('fails on an alias of std, an extern crate, include! and #[path]', () => {
      const ways = [
        'use std as s;\nfn f() { s::process::Command::new("sh"); }',
        'extern crate std as host;\nfn f() { host::env::var("HOME"); }',
        'use std::{self as s};',
        'include!("../../outside/run.rs");',
        '#[path = "../../outside/run.rs"]\nmod run;',
        '#![path = "x"]',
      ];

      for (const text of ways) {
        assert.equal(moduleWith({ path: '/m/demo/src/a.rs', text }).length, 1, text);
      }
    });

    it('reports a violation once for a module with a lib and a bin in one folder', () => {
      const both = findModuleViolations(
        {
          packages: [
            withTargets('commander-module-demo', [
              target('lib', '/m/demo/src/lib.rs'),
              target('bin', '/m/demo/src/main.rs'),
            ]),
          ],
        },
        () => [{ path: '/m/demo/src/a.rs', text: 'std::env::args();' }],
      );

      assert.equal(both.length, 1);
    });
  });

  describe('positive cases', () => {
    it('ignores a block comment naming std::process', () => {
      assert.deepEqual(
        moduleWith({ path: '/m/demo/src/a.rs', text: '/* std::process::Command\n std::env */ fn a() {}' }),
        [],
      );
    });

    it("allows include_str! of the module's own data", () => {
      assert.deepEqual(
        moduleWith({ path: '/m/demo/src/a.rs', text: 'const S: &str = include_str!("../a.toml");' }),
        [],
      );
    });

    it('passes a module that names neither, and ignores comments and other crates', () => {
      assert.deepEqual(
        moduleWith(
          { path: '/m/demo/src/a.rs', text: '// never std::process::Command\nuse std::path::Path;\nuse std::fmt;' },
          { path: '/m/demo/src/b.rs', text: 'let environment = 1; // std::envelope' },
        ),
        [],
      );
    });
  });
});

const coreWith = (...files: readonly SourceFile[]): Violation[] =>
  findBareProgramViolations(
    {
      packages: [
        withTargets('commander-system', [target('lib', '/r/crates/system/src/lib.rs')]),
        withTargets('commander-app', [target('lib', '/r/app/tauri/src/lib.rs')]),
      ],
    },
    (folder) =>
      folder === '/r/crates/system/src' ? files : [{ path: '/r/app/tauri/src/a.rs', text: 'Command::new("sh")' }],
  );

describe('findBareProgramViolations', () => {
  describe('negative cases', () => {
    it('fails on Command::new with a bare name', () => {
      assert.deepEqual(coreWith({ path: '/r/crates/system/src/a.rs', text: 'let c = Command::new("mdfind");' }), [
        {
          crate: 'commander-system',
          reason:
            '/r/crates/system/src/a.rs starts `mdfind` by its bare name, looked up in PATH: give its absolute path',
        },
      ]);
    });

    it('fails on a constant with a bare name given to Command::new or to the command port', () => {
      const text =
        'const MDFIND: &str = "mdfind";\nconst MDUTIL: &\'static str = "mdutil";\n' +
        'fn a() { Command::new(MDFIND); }\nfn b(r: &dyn CommandRunner) { r.run(MDUTIL, &["-s"], &c); }\n';

      assert.deepEqual(bareProgramsOf(text), ['mdfind', 'mdutil']);
      assert.equal(coreWith({ path: '/r/crates/system/src/a.rs', text }).length, 2);
    });

    it('fails on a module too', () => {
      const violations = findBareProgramViolations(
        { packages: [withTargets('commander-module-viewer', [target('lib', '/r/modules/viewer/src/lib.rs')])] },
        () => [{ path: '/r/modules/viewer/src/lib.rs', text: 'runner.run("viewer", &[], &c)' }],
      );

      assert.equal(violations.length, 1);
    });
  });

  describe('positive cases', () => {
    it('passes absolute programs, as strings and as constants', () => {
      const text =
        'const ID: &str = "/usr/bin/id";\nfn a() { Command::new("/usr/bin/open"); runner.run(ID, &["-G"], &c); }';

      assert.deepEqual(coreWith({ path: '/r/crates/system/src/a.rs', text }), []);
    });

    it('ignores test modules, test files, comments, unknown names and the app', () => {
      assert.deepEqual(
        coreWith(
          {
            path: '/r/crates/system/src/a.rs',
            text: 'fn a() {}\n#[cfg(test)]\nmod tests {\n fn t() { Command::new("mkfifo"); }\n}\n',
          },
          { path: '/r/crates/system/src/b/tests.rs', text: 'Command::new("mkfifo");' },
          {
            path: '/r/crates/system/src/c.rs',
            text: '// Command::new("mdfind")\nfn run(p: &str) { Command::new(program); }',
          },
        ),
        [],
      );
    });

    it('checks the code after a test module', () => {
      const text = '#[cfg(test)]\nmod tests { fn t() { let s = format!("{x}"); } }\nfn a() { Command::new("ls"); }';

      assert.deepEqual(bareProgramsOf(text), ['ls']);
    });
  });
});

describe('findDeletionPointViolations', () => {
  const silencing = (path: string): Violation => ({
    crate: 'workspace',
    reason: `${path} silences clippy::disallowed_methods: only the single deletion point may (docs/restrictions/deletion-safety.md)`,
  });

  describe('negative cases', () => {
    it('fails on an expect of disallowed_methods outside the deletion point', () => {
      const text = 'fn a() {\n    #[expect(clippy::disallowed_methods, reason = "x")]\n    fs::rename(a, b);\n}\n';

      assert.deepEqual(findDeletionPointViolations([{ path: 'crates/engine/src/panels.rs', text }]), [
        silencing('crates/engine/src/panels.rs'),
      ]);
    });

    it('fails on an allow of disallowed_methods even in an allowlisted file', () => {
      const files: SourceFile[] = [
        { path: 'crates/operations/src/deletion.rs', text: '#[allow(clippy::disallowed_methods)]\nfn a() {}\n' },
        { path: 'crates/engine/src/lib.rs', text: '#![allow(dead_code, clippy::disallowed_methods)]\n' },
      ];

      assert.deepEqual(findDeletionPointViolations(files), [
        silencing('crates/operations/src/deletion.rs'),
        silencing('crates/engine/src/lib.rs'),
      ]);
    });
    it('fails on an allow or expect of the lint inside cfg_attr, even in an allowlisted file', () => {
      const files: SourceFile[] = [
        {
          path: 'crates/engine/src/a.rs',
          text: '#[cfg_attr(not(test), allow(clippy::disallowed_methods))]\nfn a() {}\n',
        },
        {
          path: 'crates/engine/src/b.rs',
          text: '#[cfg_attr(test, expect(clippy::disallowed_methods, reason = "x"))]\nfn b() {}\n',
        },
        { path: 'crates/operations/src/deletion.rs', text: '#[cfg_attr(test, allow(clippy::disallowed_methods))]\n' },
      ];

      assert.deepEqual(
        findDeletionPointViolations(files),
        files.map((file) => silencing(file.path)),
      );
    });

    it('fails on the groups that hold the lint, even in an allowlisted file', () => {
      const files: SourceFile[] = [
        { path: 'crates/engine/src/a.rs', text: '#[allow(clippy::style)]\nfn a() {}\n' },
        { path: 'crates/engine/src/b.rs', text: '#![allow(clippy::all)]\n' },
        { path: 'crates/engine/src/c.rs', text: '#[allow(warnings)]\nfn c() {}\n' },
        { path: 'crates/operations/src/deletion.rs', text: '#[expect(clippy::all, reason = "x")]\nfn d() {}\n' },
        { path: 'crates/store/src/aside.rs', text: '#[cfg_attr(test, expect(clippy::style))]\nfn e() {}\n' },
      ];

      assert.deepEqual(
        findDeletionPointViolations(files),
        files.map((file) => silencing(file.path)),
      );
    });

    it('fails on an inner attribute that silences the lint for a whole crate, even in an allowlisted file', () => {
      const files: SourceFile[] = [
        { path: 'app/tauri/src/lib.rs', text: '#![expect(clippy::disallowed_methods, reason = "x")]\nfn a() {}\n' },
        { path: 'crates/operations/src/deletion.rs', text: '#![cfg_attr(test, expect(clippy::disallowed_methods))]\n' },
        { path: 'crates/store/src/atomic.rs', text: '#![expect(clippy::all, reason = "x")]\n' },
        { path: 'crates/macos/src/ffi.rs', text: '#![allow(warnings)]\n' },
      ];

      assert.deepEqual(
        findDeletionPointViolations(files),
        files.map((file) => silencing(file.path)),
      );
    });

    it('fails on more expects of the lint than an allowlisted file holds', () => {
      const one = '#[expect(clippy::disallowed_methods, reason = "x")]\nlet r = f();\n';
      const files: SourceFile[] = [
        { path: 'crates/store/src/aside.rs', text: one.repeat(2) },
        { path: 'crates/testing/src/zone_acts.rs', text: one.repeat(5) },
      ];

      assert.deepEqual(
        findDeletionPointViolations(files),
        files.map((file) => silencing(file.path)),
      );
    });

    it('refuses a tenth expect in the deletion point', () => {
      const text = '#[expect(clippy::disallowed_methods, reason = "x")]\nlet r = f();\n';
      const path = 'crates/operations/src/deletion.rs';

      assert.deepEqual(findDeletionPointViolations([{ path, text: text.repeat(9) }]), []);
      assert.deepEqual(findDeletionPointViolations([{ path, text: text.repeat(10) }]), [silencing(path)]);
    });

    it('refuses one more expect than the files of a phone hold', () => {
      const text = '#[expect(clippy::disallowed_methods, reason = "x")]\nlet r = f();\n';

      for (const [path, count] of [
        ['crates/mtp/src/files.rs', 3],
        ['crates/mtp/src/files/within.rs', 3],
        ['crates/mtp/src/files/writing.rs', 2],
      ] as const) {
        assert.deepEqual(findDeletionPointViolations([{ path, text: text.repeat(count) }]), []);
        assert.deepEqual(findDeletionPointViolations([{ path, text: text.repeat(count + 1) }]), [silencing(path)]);
      }
    });

    it('refuses a second expect in the system calls and a third in the calls that unmount and mount', () => {
      const text = '#[expect(clippy::disallowed_methods, reason = "x")]\nlet r = f();\n';

      for (const [path, count] of [
        ['crates/macos/src/ffi.rs', 1],
        ['crates/macos/src/ffi/acts.rs', 2],
      ] as const) {
        assert.deepEqual(findDeletionPointViolations([{ path, text: text.repeat(count) }]), []);
        assert.deepEqual(findDeletionPointViolations([{ path, text: text.repeat(count + 1) }]), [silencing(path)]);
      }
    });

    it('refuses a second expect in the ground of the disks probe', () => {
      const text = '#[expect(clippy::disallowed_methods, reason = "x")]\nlet r = f();\n';
      const path = 'crates/operations/src/volume_probe/ground.rs';

      assert.deepEqual(findDeletionPointViolations([{ path, text }]), []);
      assert.deepEqual(findDeletionPointViolations([{ path, text: text.repeat(2) }]), [silencing(path)]);
    });

    it('refuses a second expect in the socket of the agent control', () => {
      const text = '#[expect(clippy::disallowed_methods, reason = "x")]\nlet r = f();\n';
      const path = 'app/tauri/src/control/socket.rs';

      assert.deepEqual(findDeletionPointViolations([{ path, text: text.repeat(2) }]), [silencing(path)]);
    });

    it('fails on the lint named after a reason that holds a bracket', () => {
      const text = '#[expect(dead_code, reason = "a ] b", clippy::disallowed_methods)]\nfn a() {}\n';

      assert.deepEqual(findDeletionPointViolations([{ path: 'crates/engine/src/a.rs', text }]), [
        silencing('crates/engine/src/a.rs'),
      ]);
    });
  });

  describe('positive cases', () => {
    it('passes the allowlisted files', () => {
      const text = '#[expect(clippy::disallowed_methods, reason = "the single deletion point")]\nlet r = f();\n';
      const files = [
        'crates/operations/src/deletion.rs',
        'crates/macos/src/trash.rs',
        'crates/testing/src/fixture_tree.rs',
        'crates/store/src/aside.rs',
        'app/tauri/src/lib.rs',
      ].map((path) => ({ path, text }));

      assert.deepEqual(findDeletionPointViolations(files), []);
    });

    it("allows the one removal of the agent control's socket", () => {
      const text = '#[expect(clippy::disallowed_methods, reason = "the one removal of the socket")]\nlet r = f();\n';

      assert.deepEqual(findDeletionPointViolations([{ path: 'app/tauri/src/control/socket.rs', text }]), []);
    });

    it('passes the deletion point with its nine expects', () => {
      const text = '#[expect(clippy::disallowed_methods, reason = "the single deletion point")]\nlet r = f();\n'.repeat(
        9,
      );

      assert.deepEqual(findDeletionPointViolations([{ path: 'crates/operations/src/deletion.rs', text }]), []);
    });

    it('ignores a string and a char that look like the lint', () => {
      const text =
        'const A: &str = "#[allow(clippy::all)]";\nconst Q: char = \'"\';\n' +
        'const B: &str = "https://x"; #[expect(dead_code, reason = "x")]\nfn a() {}\n';

      assert.deepEqual(findDeletionPointViolations([{ path: 'crates/engine/src/panels.rs', text }]), []);
    });

    it('ignores a comment that names the lint', () => {
      const text =
        '// #[expect(clippy::disallowed_methods, reason = "x")]\n/* #[allow(clippy::disallowed_methods)] */\n' +
        '/// Never `#[expect(clippy::disallowed_methods)]` here.\nfn a() {}\n';

      assert.deepEqual(findDeletionPointViolations([{ path: 'crates/engine/src/panels.rs', text }]), []);
    });
  });
});

describe('findLostBans', () => {
  const clippy = readFileSync('clippy.toml', 'utf8');
  const lost = (path: string): Violation => ({
    crate: 'workspace',
    reason: `clippy.toml does not ban ${path}: only the files of the allowlist may call it (docs/restrictions/deletion-safety.md)`,
  });

  describe('negative cases', () => {
    it('refuses a lost ban', () => {
      const onAZone = ['remove', 'rename', 'move_to', 'swap'].map((act) => `commander_core::ZoneFiles::${act}`);
      const onAPhone = [
        'delete_object',
        'set_file_name',
        'move_object',
        'announce',
        'send_object',
        'begin_edit',
        'send_part',
        'end_edit',
      ].map((act) => `commander_mtp::acts::${act}`);

      for (const path of [...onAZone, ...onAPhone]) {
        const line = `  { path = "${path}"`;

        assert.ok(clippy.includes(line));
        assert.deepEqual(findLostBans(clippy.replace(line, '  { path = "x"')), [lost(path)]);
        assert.deepEqual(findLostBans(clippy.replace(line, `  # ${line}`)), [lost(path)]);
      }
    });
  });

  describe('positive cases', () => {
    it('finds all twelve bans in the real clippy.toml', () => {
      assert.deepEqual(findLostBans(clippy), []);
    });
  });
});

describe('findPhoneActViolations', () => {
  const codes: SourceFile = {
    path: 'crates/mtp/src/codes.rs',
    text: readFileSync('crates/mtp/src/codes.rs', 'utf8'),
  };
  const files = 'crates/mtp/src/files.rs';
  const sent = (path: string, op: string): Violation => ({
    crate: 'commander-mtp',
    reason: `${path} sends or names ${op}: only crates/mtp/src/acts.rs may (docs/restrictions/deletion-safety.md)`,
  });
  const found = (path: string, text: string): Violation[] => findPhoneActViolations([codes, { path, text }]);

  describe('negative cases', () => {
    it('refuses a phone act sent outside its file', () => {
      for (const op of ['DeleteObject', 'SetObjectPropValue', 'MoveObject']) {
        for (const method of ['act', 'act_with', 'ask', 'ask_plainly', 'read', 'read_all', 'write', 'write_plainly']) {
          for (const call of [
            `turn.${method}(Op::${op}, &[1])`,
            `turn.${method}(${op}, &[1])`,
            `turn\n    .${method} (\n        crate::codes::Op::${op},\n        &[1],\n    )`,
          ]) {
            // In the probe and in the session's own tests too.
            for (const path of [files, 'crates/mtp/src/probe/writing.rs', 'crates/mtp/src/session/tests/turns.rs']) {
              assert.deepEqual(found(path, `fn a() { ${call}; }`), [sent(path, op)], call);
            }
          }
        }
      }
    });

    it('refuses every operation that changes the phone by its own word', () => {
      for (const op of ['SendObjectInfo', 'SendObject', 'SendPartialObject', 'TruncateObject', 'EndEditObject']) {
        assert.deepEqual(found(files, `turn.act_with(Op::${op}, &[], 0, data, written)`), [sent(files, op)]);
      }
      // One that is new there is known here at once.
      const more = {
        ...codes,
        text: codes.text.replace('Self::DeleteObject\n', 'Self::FormatStore\n | Self::DeleteObject\n'),
      };

      assert.notEqual(more.text, codes.text);
      assert.deepEqual(
        findPhoneActViolations([
          more,
          { path: 'crates/mtp/src/probe/writing.rs', text: 'turn.ask(Op::FormatStore, &[])' },
        ]),
        [sent('crates/mtp/src/probe/writing.rs', 'FormatStore')],
      );
    });

    it('refuses a phone act however it is written', () => {
      for (const code of [
        'Turn::act(turn, Op::MoveObject, &[1])',
        'let op = Op::MoveObject; turn.act(op, &[1])',
        'use crate::codes::Op::MoveObject as M;',
        'turn.act({ Op::MoveObject }, &[1])',
        'turn.act(if a { Op::MoveObject } else { b }, &[1])',
        'all(&[Op::MoveObject])',
      ]) {
        assert.deepEqual(found(files, code), [sent(files, 'MoveObject')], code);
      }
      // What makes an object or writes into one is no exception: a variable hides it from the call.
      for (const op of ['SendObject', 'SendObjectInfo', 'SendPartialObject', 'TruncateObject', 'EndEditObject']) {
        for (const code of [
          `let op = Op::${op}; turn.act(op, &[1])`,
          `turn.act(if a { Op::${op} } else { b }, &[1])`,
          `const ACTS: [Op; 1] = [Op::${op}];`,
        ]) {
          assert.deepEqual(found(files, code), [sent(files, op)], code);
        }
      }
      // Where they may be named, a call is refused all the same.
      const limits = 'crates/mtp/src/session/limits.rs';

      for (const call of [
        'self.command(Op::MoveObject, p, l)',
        'self.read_at_most(Op::MoveObject, p)',
        'Turn::act(turn, Op::MoveObject, p)',
        'Turn::ask(&mut turn, Op::MoveObject, p)',
      ]) {
        assert.deepEqual(found(limits, call), [sent(limits, 'MoveObject')], call);
      }
    });

    it('refuses a bare operation before another argument', () => {
      for (const op of ['TruncateObject', 'SendObject']) {
        assert.deepEqual(found(files, `turn.act(${op}, params)`), [sent(files, op)]);
        assert.deepEqual(found(files, `Turn::ask(&mut turn, ${op}, params)`), [sent(files, op)]);
      }
      const limits = 'crates/mtp/src/session/limits.rs';

      assert.deepEqual(found(limits, 'turn.act(MoveObject, params)'), [sent(limits, 'MoveObject')]);
    });

    it('names each act of a file once', () => {
      const text = 'turn.act(Op::MoveObject, a); turn.act(Op::MoveObject, b); turn.act(Op::DeleteObject, c);';

      assert.deepEqual(found(files, text), [sent(files, 'MoveObject'), sent(files, 'DeleteObject')]);
    });

    it('fails when it cannot read which operations change the phone', () => {
      const unread: Violation = {
        crate: 'commander-mtp',
        reason: 'crates/mtp/src/codes.rs does not say which operations change a phone (`Op::changes`)',
      };

      assert.deepEqual(findPhoneActViolations([]), [unread]);
      assert.deepEqual(findPhoneActViolations([{ ...codes, text: 'enum Op { DeleteObject }' }]), [unread]);
    });
  });

  describe('positive cases', () => {
    it('accepts the file of the acts', () => {
      assert.deepEqual(found('crates/mtp/src/acts.rs', 'turn.act(Op::DeleteObject, &[handle.get(), 0])'), []);
    });

    it('accepts what the probe and the tests of the session send beside the three', () => {
      const text = 'turn.write(Op::SendObject, &[]); turn.ask(Op::BeginEditObject, &[2]);';

      for (const path of [
        'probe/writing.rs',
        'session/testing.rs',
        'session/turn/tests.rs',
        'session/tests/turns.rs',
      ]) {
        assert.deepEqual(found(`crates/mtp/src/${path}`, text), [], path);
      }
    });

    it('accepts asking the abilities about an act', () => {
      const text =
        'let renames = all(&[Op::SetObjectPropValue]); says(Op::DeleteObject); turn.ask(Op::GetObject, &[1]);';

      for (const path of ['abilities.rs', 'session/act.rs', 'session/limits.rs', 'zones/keeper/tests/acts.rs']) {
        assert.deepEqual(found(`crates/mtp/src/${path}`, text), [], path);
      }
      assert.deepEqual(found('crates/mtp/src/abilities.rs', 'all(&[Op::SendObject, Op::TruncateObject])'), []);
      assert.deepEqual(found(files, 'turn.ask(Op::GetObject, &[1]);'), []);
    });

    it('accepts a comment that names an act', () => {
      const text =
        '// turn.act(Op::DeleteObject, &[1])\n/* turn.ask(Op::MoveObject) */ const A: &str = ".act(Op::MoveObject)";';

      assert.deepEqual(found(files, text), []);
    });

    it('asks nothing of other crates', () => {
      assert.deepEqual(found('crates/testing/src/fake_phone.rs', 'state.act(Op::DeleteObject, &[1])'), []);
    });
  });
});
