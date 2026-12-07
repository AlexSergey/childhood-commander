# 004/03/02 — The build's mode in the IPC

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-07 · **Modules:** core, app, ui, docs

`app_info` says which build answers: the release, a dry run, or a sandbox with its path. `AppInfo` gains
`build: BuildMode`; the composition names its mode and `setup` hands it to Tauri as state for `app_info`. No command is
added or renamed. The plan's one IPC change: the core, the app, the regenerated bindings, the UI's fixtures and every
typed `AppInfo` of the tests change in this commit; nothing drawn changes. The design:
[`../00-design.md`](../00-design.md), "Implementation" ("The build in the IPC"); agent's call 20 of the design; agent's
call 2 of [the plan](./readme.md).

## Consumes

Step 03/01: `compose`, `Mode`, `Composition`, `compose_choice`, `setup`. Plan 02: `SandboxRoot::path`. Plan 002:
`AppInfo` (`crates/core/src/app_info.rs`), `commands::app_info`, the bindings test (`app/tauri/tests/bindings.rs`,
`listed_types`), `appInfo` of `app/ui/src/test/fixtures.ts`.

## Files

- `crates/core/src/app_info.rs` — `BuildMode`; `AppInfo` + `build`; `AppInfo::new` takes it.
- `crates/core/src/lib.rs` — `pub use app_info::{AppInfo, BuildMode};`.
- `app/tauri/src/compose.rs` — `Composition` + `build: BuildMode`, set by `compose` from the mode.
- `app/tauri/src/lib.rs` — `setup` also does `app.manage(composition.build)` (before the engine is moved).
- `app/tauri/src/commands.rs` — `app_info(build: State<'_, BuildMode>) -> AppInfo`.
- `app/tauri/tests/bindings.rs` — `BuildMode` imported and listed right after `AppInfo` in `listed_types()`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated.
- `app/ui/src/test/fixtures.ts` — `appInfo` gains `build: { kind: 'release' }`.
- `app/ui/src/state/connect.test.tsx` — its literal `AppInfo` gains `build: { kind: 'release' }`.
- `app/ui/src/ipc/index.test.ts` — its `appInfo` answer gains `build: { kind: 'release' }`.
- `app/ui/src/state/` — nothing: `CoreState.appInfo` holds the `AppInfo` as given.
- The e2e fixtures (`app/ui/e2e/fixtures/browse.ts`, `demo.ts`, `smoke.spec.ts`) re-export the shared `appInfo`, so
  they follow without an edit.

## Produces

```rust
// app_info.rs
/// How this build reaches the disk, as the window's banner says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BuildMode {
    /// A release build: the real disk.
    Release,
    /// A development build outside a sandbox: every operation is checked and logged, nothing is done.
    DryRun,
    /// A development build inside the sandbox at `path`.
    Sandbox {
        /// The sandbox's canonical folder.
        path: String,
    },
}

pub struct AppInfo { pub name: String, pub version: String,
    /// How this build reaches the disk.
    pub build: BuildMode }
impl AppInfo {
    pub fn new(name: impl Into<String>, version: impl Into<String>, build: BuildMode) -> Self;
}

// compose.rs
pub struct Composition { pub engine: Engine, pub operations: Arc<dyn Operations>, pub build: BuildMode }
// compose: DryRun → BuildMode::DryRun; Sandbox { root } → BuildMode::Sandbox { path: root.path().display().to_string() }
// (taken before `root` moves into the reach); Release → BuildMode::Release.

// commands.rs
#[tauri::command]
pub(crate) fn app_info(build: State<'_, BuildMode>) -> AppInfo {
    AppInfo::new(PRODUCT_NAME, env!("CARGO_PKG_VERSION"), build.inner().clone())
}
```

The TypeScript the bindings give:

<!-- prettier-ignore -->
```ts
export type BuildMode = { "kind": "release" } | { "kind": "dry-run" } | { "kind": "sandbox", path: string };
export type AppInfo = { name: string, version: string, build: BuildMode, };
```

## Tests

- `app_info.rs`, positive: `serializes_its_name_and_version` grows to
  `{"name":"Childhood Commander","version":"1.2.3","build":{"kind":"release"}}`;
  `serializes_each_build_mode_by_its_kind` (`{"kind":"release"}`, `{"kind":"dry-run"}`,
  `{"kind":"sandbox","path":"/s"}`).
- `compose.rs`, positive: `each_mode_names_its_build` (`Mode::DryRun { log: None }` → `BuildMode::DryRun`; a
  sandbox → `BuildMode::Sandbox { path }` with the canonical root).
- `commands.rs`, positive: `app_info_carries_the_build_mode` (a mocked app managing
  `BuildMode::Sandbox { path: "/s".into() }`: `app_info(app.state())` carries it, the name and the version).
- `tests/bindings.rs`: the file regenerated, the byte-for-byte test passes.
- `ui`: every test passes on the grown fixture (`src/state`, `src/ipc`, `src/logic`, `src/app`, `src/themes`).

## Checks

- `cargo nextest run -p commander-core -p commander-app`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read (only `BuildMode` and
  `AppInfo.build`), then `cargo nextest run -p commander-app`
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo clippy -p commander-app --release -- -D warnings`,
  `cargo fmt --all --check`
- `npx vitest run src` (in `app/ui`), `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (no screenshot changes)

## Docs

`docs/architecture/README.md`: "Development builds and sandboxes" (owned by 03/01) — `AppInfo.build` (`BuildMode`:
`release`, `dry-run`, `sandbox` with its path) tells the UI which build answers; "Events and commands" — `app_info`
answers `AppInfo { name, version, build }`, the build being Tauri state the setup manages.

## Commit

`feat(core): the app's info says which build answers`
