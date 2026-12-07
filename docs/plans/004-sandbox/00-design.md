# 004 — Sandbox mode: design

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** testing, sandbox, operations, core,
app, ui, scripts, e2e, docs

## Intent

The user's task (translated): "Draft plan 004, sandbox mode — look at the reference project — so that we do not break
our file system. In dev mode we pass a folder inside the repository, ignored by git, with given fixtures (every module
extends the fixtures if it needs to), and work in it. The same approach can serve the e2e tests; the reference project
has all of this."

It is the deferred item "Sandbox mode" (its file was removed when this plan took it), due before the first plan that
deletes, moves or overwrites files: plan [005](../005-first-operations/readme.md).

## Goals

1. **One description of a feature's cases** — a case file — serves the folder the developer opens the app on, the
   autotests and the checklist of a run by hand.
2. **A development build lives inside the sandbox**: its home, both panels' start folders, its data folder and its
   Trash are the sandbox's; `commander-operations` acts only inside it.
3. **Every case checked automatically**, through the app's own composition, with fakes only where the world outside
   the disk comes in (the clock).
4. **The real disk is safe by construction**: a development build outside a sandbox cannot write at all.

## Non-goals

- Anything of this in a release build.
- The world outside the disk (running apps, volumes) simulated per case: later, when a feature needs it.

## Design

As the reference project's sandbox, re-designed for a file manager.

### The case file

`fixtures/sandboxes/<feature>.toml`, one per feature (a module's id, or a core feature such as `panels`):

```toml
feature = "operations-copy"

[[case]]                                   # negative cases first
name = "a copy onto an existing file never replaces it without asking"
kind = "negative"
[[case.file]]
path = "home/left/report.txt"
text = "new"
[[case.file]]
path = "home/right/report.txt"
text = "old"
[case.expect]
after = [{ path = "home/right/report.txt", text = "old" }]

[[case]]
name = "a folder is copied with its contents"
kind = "positive"
[[case.dir]]
path = "home/pictures/photos"
[[case.file]]
path = "home/pictures/photos/a.jpg"
size = 2048
[case.expect]
after = [{ path = "home/right/photos/a.jpg", size = 2048 }]
```

- The files use the fixture tree's vocabulary (`commander-testing`), extended: text content, sizes as sparse files,
  ages relative to the sandbox's "now", links. Checked when read: names unique, negatives first, every path relative
  and inside the sandbox, no two cases writing one path.
- A case states the steps a test runs (the action, the answers to the dialogs of plan 006) and the tree after.
- **Every plan that adds or changes a module ships its case file**, negatives first, with its golden report: a rule
  added to [`../../rules.md`](../../rules.md) and checked by a test (a registered module without a case file fails).

### The sandbox folder

```
sandbox/<feature>/                 at the repository's root; `sandbox/` is ignored by git
  .commander-sandbox               the marker: a signature, then the case files it was made from
  home/                            the fake home: both panels start here
    .Trash/                        the sandbox's Trash
  .commander-data/                 the app's data folder in sandbox mode
  EXPECTED.md                      the checklist of a run by hand, negatives first
```

### The generator

`npm run sandbox -- <feature|all>` (a dev-only crate `commander-sandbox` and its binary): writes the sandbox, tops up a
folder it made before, refuses a folder that is not empty and holds no marker, never removes anything.

### Sandbox mode of the app

`npm run dev:sandbox -- <feature|path>` runs the development build with `COMMANDER_SANDBOX=<path>`, read once in the
app's setup in a debug build only:

| Port / input       | Development build outside a sandbox    | Sandbox mode                     |
| ------------------ | -------------------------------------- | -------------------------------- |
| Home, start folder | the real home                          | `<sandbox>/home`                 |
| Data folder        | the development build's own            | `<sandbox>/.commander-data`      |
| Trash              | a Trash that refuses every call        | a fake Trash into `home/.Trash`  |
| Operations' reach  | **dry run: checked, logged, not done** | only inside the sandbox's `home` |

- **Reach** is a token of `commander-operations`: `Sandbox(<folder>)` admits a path only strictly inside the `home` of a
  folder that still holds a valid marker, checked right before each act; `DryRun` checks everything, acts on nothing and
  writes each would-be act to the run's log; the real disk's token is made only in a release build's composition.
- **A banner** in every development build: "Sandbox · <path>", or "Development build · nothing is written outside a
  sandbox".
- A separate identity for development builds (already `tauri.dev.conf.json` since plan 001); a debug build with the
  release identifier refuses to start.

### Autotests and e2e

- `app/tauri/tests/sandboxes.rs`: for each case file, generate it into a temporary folder, run its steps through the
  app's sandbox composition, compare the tree after with the expectation and the golden report; negatives byte for
  byte unchanged; nothing outside the sandbox changed.
- The UI e2e stay on the mocked core; the same case files can feed the mock's answers, so a screen and its Rust side
  are tested on one set of cases (open question 2).

### Repository

The commit scope `sandbox` is added to `.commitlintrc.cjs` and `docs/quality.md`.

## Implementation

Written on 2026-12-07, from what plans 002, 003 and 008 built (`main` at `37cea31`). Every contract below is exact: a
step that needs a change to it changes it here first, in the same commit, and names it in its plan's conclusions.

### What exists and this plan changes

- `commander-operations`, `commander-macos` and `commander-sandbox` do not exist. The app plugs `NoOperations`
  (`app/tauri/src/adapters.rs`) into the engine's operations port; nothing in the code writes to a user's file, and
  `clippy.toml` forbids every removal.
- `compose::engine(Paths)` (`app/tauri/src/compose.rs`) is `pub(crate)` and wires `SystemClock` and `SystemProbe`
  itself; the composition cannot be driven from outside the crate, and its zones' names and space depend on the Mac.
- `setup` (`app/tauri/src/lib.rs`) reads the data folder and the home from Tauri; no environment variable is read; a
  debug build started without `tauri.dev.conf.json` runs under the release identifier.
- `AppInfo { name, version }` says nothing about the build; the window draws no banner.
- The e2e mocks are written by hand (`app/ui/e2e/fixtures/`); `core-mock.ts` answers a command with one answer.

This plan creates three crates' worth of code and changes no behaviour of a release build: the release composition
only gains the reach to the real disk in front of `NoOperations`.

### The crates

| Crate                  | Folder              | Built by this plan                                  | May depend on |
| ---------------------- | ------------------- | --------------------------------------------------- | ------------- |
| `commander-sandbox`    | `crates/sandbox`    | case files, their checks, the generator; dev only   | core          |
| `commander-operations` | `crates/operations` | the reach, the dry run, the `Trash` port, the guard | core, macos   |

- `scripts/check-crate-deps.ts`: `TABLE` gains `['commander-sandbox', ['commander-core']]`; the `operations` row is
  already there. Both crate roots carry `#![forbid(unsafe_code)]`.
- `commander-sandbox` is never a dependency of the app: only `commander-e2e` takes it, as a dev-dependency. The app
  takes `commander-operations` as a normal dependency.
- New workspace dependency: `toml = "=1.2.3"` (MIT OR Apache-2.0), used by `commander-sandbox` only. It is already in
  `Cargo.lock` (Tauri's build and config crates take it), so the lock gains no package; `docs/dependencies.md` gains
  its row. `serde`, `serde_json` and `thiserror` are the workspace's.

### The marker (`commander-core`, `sandbox_marker.rs`)

The format is a contract between the generator, which writes it, and the reach, which reads it before each act, so
it lives in the core as pure text, with no IO.

```rust
/// The marker file's name at a sandbox's top.
pub const SANDBOX_MARKER: &str = ".commander-sandbox";
/// The marker's first line.
pub const SANDBOX_SIGNATURE: &str = "childhood-commander sandbox 1";
/// The most bytes a marker may hold; a bigger file is not a marker.
pub const SANDBOX_MARKER_LIMIT: u64 = 4096;

/// What a sandbox's marker says: the moment its ages count back from and the case files it was made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxMarker { now: Timestamp, features: BTreeSet<String> }
impl SandboxMarker {
    pub fn new(now: Timestamp, features: impl IntoIterator<Item = String>) -> Result<Self, MarkerError>;
    pub fn parse(text: &str) -> Result<Self, MarkerError>;
    pub fn render(&self) -> String;                    // parse(render(m)) == m, byte for byte stable
    pub fn now(&self) -> Timestamp;
    pub fn features(&self) -> impl Iterator<Item = &str>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MarkerError {
    #[error("the marker does not start with the signature")]           Signature,
    #[error("the marker has no `now` line")]                            NoNow,
    #[error("the marker names no case file")]                           NoCaseFile,
    #[error("line {number} of the marker is not understood: {line}")]   Line { number: usize, line: String },
    #[error("`{feature}` is not a feature's name")]                    BadFeature { feature: String },
    #[error("`{feature}` is named twice")]                              Duplicate { feature: String },
}
```

The text, LF line ends, nothing else allowed (no blank line, no comment, no trailing space):

```
childhood-commander sandbox 1
now 1700000000
case-file demo.toml
```

`now` comes once, second; one `case-file <feature>.toml` line per feature, sorted, at least one. A feature's name is
kebab-case ASCII (`[a-z0-9]+(-[a-z0-9]+)*`), checked by `pub fn is_feature_name(name: &str) -> bool`, which the case
file uses too. Exported from `lib.rs` with `SandboxMarker`, `MarkerError`, `is_feature_name` and the three constants.

### The case file (`commander-sandbox`, `case_file.rs`)

`fixtures/sandboxes/<feature>.toml`, read with `toml` into these types; every struct is
`#[serde(deny_unknown_fields)]` and `kebab-case`, so a misspelt key is an error, never ignored.

```rust
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct CaseFile {
    pub feature: String,                          // == the file's stem
    #[serde(rename = "case")] pub cases: Vec<Case>,
}
pub struct Case {
    pub name: String,
    pub kind: CaseKind,
    #[serde(default, rename = "dir")]  pub dirs: Vec<DirSpec>,
    #[serde(default, rename = "file")] pub files: Vec<FileSpec>,
    #[serde(default, rename = "link")] pub links: Vec<LinkSpec>,
    #[serde(default, rename = "step")] pub steps: Vec<Step>,
    pub expect: Expect,
}
#[serde(rename_all = "kebab-case")] pub enum CaseKind { Negative, Positive }
pub struct DirSpec  { pub path: String, pub mode: Option<u32>, pub age: Option<String> }
pub struct FileSpec { pub path: String, pub text: Option<String>, pub size: Option<u64>,
                      pub mode: Option<u32>, pub age: Option<String> }   // neither text nor size: an empty file
pub struct LinkSpec { pub path: String, pub target: String }             // a symbolic link, never followed
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Step {
    Open     { panel: Side, name: String },       // open the entry `name` of the panel's listing
    Parent   { panel: Side },                     // go up
    Cursor   { panel: Side, name: String },       // the cursor to `name`
    Select   { panel: Side, names: Vec<String> }, // toggle each name's selection, in order
    Activate { panel: Side },
    Run      { panel: Side, action: String },     // an action id, `<module>.<name>`
}                                                 // plan 006 adds `Answer { choice }`
#[serde(rename_all = "kebab-case")] pub enum Side { Left, Right }
pub struct Expect {
    #[serde(default)] pub after: Vec<Expected>,
}
pub struct Expected {                             // exactly one of the five
    pub path: String,
    pub text: Option<String>, pub size: Option<u64>, pub folder: Option<bool>,
    pub link: Option<String>, pub absent: Option<bool>,
}

impl CaseFile {
    /// Reads and checks `<folder>/<feature>.toml`.
    pub fn read(folder: &Path, feature: &str) -> Result<CaseFile, CaseFileError>;
    /// Parses and checks `text` as the case file of `feature`.
    pub fn parse(feature: &str, text: &str) -> Result<CaseFile, CaseFileError>;
    /// Every feature with a case file in `folder`, sorted.
    pub fn features(folder: &Path) -> Result<Vec<String>, CaseFileError>;
}
```

- **Paths** are relative to the sandbox's folder, `/`-separated, and start with `home/`: plain names only (no `.`,
  `..`, empty segment or absolute path). `home/.Trash` and everything below it is refused (the Trash starts empty).
- **Ages** are `<n><unit>` with the unit `s`, `m`, `h`, `d` (`"90s"`, `"3d"`), counted back from the sandbox's `now`;
  without an age an entry gets `now`. **Modes** are TOML octal integers up to `0o777` (`mode = 0o000`).
- **A link's target** is relative and, resolved from the link's folder by its names alone, stays inside the sandbox's
  folder; a `..` comes only before the first name (`../a`, never `a/..`, which goes up from wherever `a` leads); it may
  be dangling. So a bug that follows a link still lands in the sandbox.
- **An expectation's** path follows the path rule; a `link` is a target as above.

```rust
#[derive(Debug, thiserror::Error)]
pub enum CaseFileError {
    #[error("cannot read {path}: {source}")]                    Read { path: PathBuf, source: std::io::Error },
    #[error("{feature}.toml is not a case file: {message}")]    Parse { feature: String, message: String },
    #[error("`{feature}` is not a feature's name")]            BadFeature { feature: String },
    #[error("{file}.toml names the feature `{feature}`")]      FeatureMismatch { file: String, feature: String },
    #[error("the case file holds no case")]                     NoCases,
    #[error("two cases are named `{name}`")]                    DuplicateName { name: String },
    #[error("the negative case `{name}` comes after a positive one")] NegativeAfterPositive { name: String },
    #[error("`{case}`: `{path}` is not a plain path under home/")]    BadPath { case: String, path: String },
    #[error("`{case}`: `{path}` is in the sandbox's Trash")]          InTrash { case: String, path: String },
    #[error("`{path}` is written by `{first}` and by `{second}`")]    PathTwice { path: String, first: String, second: String },
    #[error("`{case}`: `{path}` is below the file `{file}`")]          UnderAFile { case: String, path: String, file: String },
    #[error("`{case}`: `{path}` has both a text and a size")]        TextAndSize { case: String, path: String },
    #[error("`{case}`: `{age}` is not an age")]                       BadAge { case: String, age: String },
    #[error("`{case}`: mode {mode:o} is more than 0o777")]           BadMode { case: String, mode: u32 },
    #[error("`{case}`: the link `{path}` points out of the sandbox")] LinkOutside { case: String, path: String },
    #[error("`{case}`: the expectation of `{path}` must say one thing")] ExpectationShape { case: String, path: String },
}
```

`read` checks the feature's name (`BadFeature`) before it builds a path from it; then the checks run in the order of
the enum; the first failure is returned. An expectation's `folder` and `absent` must be `true` (`false` says nothing:
`ExpectationShape`). "Two cases writing one path" is checked over
every `dir`, `file` and `link` of the file, a folder made implicitly as a parent included, so every case of a file
lays out into one sandbox without a clash.

### The generator (`commander-sandbox`, `generate.rs`, `checklist.rs`, `main.rs`)

```rust
/// Writes `case_file` into `folder`: makes a new sandbox or tops up one it made before. Never removes, never
/// overwrites, never writes through a link.
pub fn generate(case_file: &CaseFile, folder: &Path, now: Timestamp) -> Result<Generated, GenerateError>;

#[derive(Debug, PartialEq, Eq)]
pub struct Generated {
    pub fresh: bool,              // the folder was empty or missing
    pub written: Vec<PathBuf>,    // relative to `folder`, in the order written
    pub kept: Vec<PathBuf>,       // already there, left as they were (a changed EXPECTED.md included)
}

#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    #[error("{folder} is not empty and holds no sandbox marker; nothing was written")] NotASandbox { folder: PathBuf },
    #[error("the marker of {folder} is damaged: {error}")]  Marker { folder: PathBuf, error: MarkerError },
    #[error("{folder} was made from {features:?}, not `{feature}`")] OtherFeature { folder: PathBuf, feature: String, features: Vec<String> },
    #[error("{path} is a link; nothing is written through it")]  ThroughLink { path: PathBuf },
    #[error("{path} is in the way: it is not a folder")]          NotAFolder { path: PathBuf },
    #[error("cannot write {path}: {source}")]                     Write { path: PathBuf, source: std::io::Error },
}

/// The checklist of a run by hand: `EXPECTED.md`.
pub fn checklist(case_file: &CaseFile) -> String;
```

- **The layout**: `<folder>/.commander-sandbox`, `home/`, `home/.Trash/`, `EXPECTED.md`, then every case's entries;
  `.commander-data/` is left to the app, whose `DataFolder::open` makes it with mode `0700` on the first start. Folders
  are made one by one (never `create_dir_all` on a path it has not checked), each existing component checked with
  `symlink_metadata`: a link is `ThroughLink`, a file where a folder goes is `NotAFolder`. `folder` itself may be
  missing (its parent is then made the same way) but never a link; links above it (`/var` → `/private/var`) are resolved
  once, and the generator works on the canonical path from then on.
- **Writing**: every file is opened with `create_new`, so an existing one is kept and listed in `kept`; a text is
  written, a size is `set_len` (sparse); links by `std::os::unix::fs::symlink`. Then the times (`File::set_times`,
  deepest first, `now − age`), then the modes (deepest first, so a `0o000` folder is made last). The marker is written
  first in a fresh folder and never rewritten; topping up keeps the marker's `now` for the new entries, so the ages of
  one sandbox agree.
- **Top-up**: a folder with a valid marker naming the same feature gets what is missing; a marker naming another
  feature is `OtherFeature`; nothing is ever removed or replaced. A fresh start is the developer's own
  `rm -rf sandbox/<feature>` (a `0o000` folder needs `chmod -R u+rwx` first; `EXPECTED.md` says so).
- **`EXPECTED.md`**: `# Sandbox: <feature>`, a line "Negative cases first. Nothing outside this folder may change.",
  then one `- [ ] **<n>. <name>** (<kind>)` per case with its steps and its expectations as sentences: "In the left
  panel, open `left`.", "In the right panel, go up.", "In the left panel, put the cursor on `a.txt`.", "In the left
  panel, select `a`, `b`.", "Make the right panel active.", "In the left panel, run `demo.peek`.";
  "`home/right/report.txt` still holds “old”.", "… is 2 048 bytes.", "… is a folder.", "… is a link to `../x`.",
  "… is gone."; a negative case ends "Nothing in the sandbox changed." Written with `create_new` like the rest: an
  older one is kept and the binary says it differs.
- **The binary** `commander-sandbox` (`src/main.rs`, the only place that reads the wall clock and the arguments):
  `npm run sandbox -- <feature|all>` (`cargo run --quiet --locked -p commander-sandbox --`). It must run at the
  repository's root (npm runs scripts there): a working folder without `fixtures/sandboxes/` is refused. It writes
  `sandbox/<feature>/` for one feature or for every case file (`all`), one folder each; it prints one line per written
  or kept path and ends with `sandbox/<feature>: made` or `topped up`. Refusals: no argument or more than one
  (`usage: npm run sandbox -- <feature|all>`), an unknown feature (the known ones listed), any `CaseFileError` or
  `GenerateError`; each exits with status 1 and writes nothing more. `main` returns `ExitCode`, prints through one
  `#[expect(clippy::print_stdout, clippy::print_stderr, reason = "the generator's output")]` function.
- **`.gitignore`**: `/sandbox/` (under a comment "Sandboxes made by `npm run sandbox`, never committed").

### The reach (`commander-operations`, `reach.rs`, `sandbox_root.rs`)

```rust
/// A sandbox's folder, opened once: canonical, a folder, not a link, holding a valid marker.
#[derive(Clone, Debug)]
pub struct SandboxRoot { root: PathBuf }
impl SandboxRoot {
    pub fn open(path: &Path) -> Result<SandboxRoot, SandboxError>;
    pub fn path(&self) -> &Path;
    pub fn home(&self) -> PathBuf;          // <root>/home
    pub fn data_folder(&self) -> PathBuf;   // <root>/.commander-data
    pub fn trash(&self) -> PathBuf;         // <root>/home/.Trash
    /// Reads the marker again: a regular file (not a link) of at most `SANDBOX_MARKER_LIMIT` bytes that parses.
    pub fn check_marker(&self) -> Result<SandboxMarker, SandboxError>;
}
#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    #[error("{path} is not an absolute path")]  NotAbsolute { path: PathBuf },
    #[error("{path} is not a folder")]          NotAFolder { path: PathBuf },
    #[error("{path} is a link")]                IsALink { path: PathBuf },
    #[error("{path} holds no sandbox marker")]  NoMarker { path: PathBuf },
    #[error("the marker of {path} is damaged: {error}")] Marker { path: PathBuf, error: MarkerError },
    #[error("cannot read {path}: {source}")]    Unreadable { path: PathBuf, source: std::io::Error },
}

/// How far the file operations may reach. Made once, in the app's composition.
#[derive(Clone, Debug)]
pub enum Reach {
    /// Strictly inside a sandbox whose marker is still valid, checked again before each act.
    Sandbox(SandboxRoot),
    /// Everything is checked, nothing is done; each would-be act is logged.
    DryRun(DryRun),
    /// The real disk. The variant exists only in a release build.
    #[cfg(not(debug_assertions))]
    RealDisk,
}

/// What an act is about to do to its path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role { Existing, New }     // an item that must be there; a path to be made (its folder must be there)

/// A path admitted for one act: the only way to reach `path()` for a change. Never made by a dry run.
#[derive(Debug, PartialEq, Eq)]
pub struct Admitted { path: PathBuf }
impl Admitted { pub fn path(&self) -> &Path; }

impl Reach {
    /// The checks of every reach: a plain absolute path, no link on the way, there (or its folder, for `New`).
    pub fn check(&self, path: &Path, role: Role) -> Result<(), ReachError>;
    /// `Sandbox`: plain, the marker again, strictly inside the root, strictly inside `<root>/home` and not
    /// `home/.Trash` itself, no link on the way, there; `DryRun` `check`, then always `Err(ReachError::DryRun)`;
    /// `RealDisk` `check`, then the path.
    pub fn admit(&self, path: &Path, role: Role) -> Result<Admitted, ReachError>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReachError {
    #[error("{path} is not a plain absolute path")]       NotPlain { path: PathBuf },
    #[error("{path} is outside the sandbox")]              OutsideSandbox { path: PathBuf },
    #[error("{path} belongs to the sandbox itself")]       SandboxOwn { path: PathBuf },
    #[error("{path} is reached through the link {link}")]  ThroughLink { path: PathBuf, link: PathBuf },
    #[error("{path} is not there")]                        Missing { path: PathBuf },
    #[error("{path} could not be checked")]                Unreadable { path: PathBuf, kind: std::io::ErrorKind },
    #[error("the sandbox's marker is missing or damaged")] Marker,
    #[error("a dry run acts on nothing")]                  DryRun,
}
impl ReachError {
    pub fn code(&self) -> &'static str;   // "not-plain", "outside-sandbox", "sandbox-own", "through-link",
                                          // "missing", "unreadable", "sandbox-marker", "dry-run"
    pub fn text(&self) -> Text;           // core.operation.refused.<code>, with `path` where it has one;
                                          // `DryRun`: core.operation.dry-run
}
```

- **Plain**: absolute, no `..`, and equal to its own components joined again (so `a/./b`, `a//b` and a trailing `/`
  are not plain).
- **"Strictly inside"** is by names, on the canonical root: the path starts with the root and is not the root. A path
  to the sandbox through another spelling (`/var/…` for `/private/var/…`) is refused as outside: the safe side.
- **No link on the way**: every component from the root (from `/` in a dry run) down to the path's folder is read
  with `symlink_metadata`; a link there is `ThroughLink`. The path itself may be a link: an act on a link acts on the
  link (deletion-safety, "Never follow a link out").
- **The sandbox's own**: a path inside the root is admitted only strictly inside `<root>/home`; `home` itself, the
  marker, `EXPECTED.md`, `.commander-data` and everything below it, anything else at the sandbox's top level, and
  `home/.Trash` itself are `SandboxOwn`; an item inside the Trash may be acted on. The own-path names are compared
  ignoring ASCII case (the volume may be case-insensitive), and a name in `home` that is the Trash's own file (same
  device and inode, a Unicode case fold) is refused too.
- **The order** of `admit` in a sandbox: plain → the marker → inside → own → no link on the way → there, so a look-alike
  path is refused as outside before any of its components is read and a lost marker stops every act. `check` alone:
  plain → no link on the way (from the root for a path strictly inside it, from `/` otherwise) → there.
- **The marker** is read before each `admit` in a sandbox: gone or damaged is `Marker`, and every act stops.
- `RealDisk` is a `#[cfg(not(debug_assertions))]` variant: in a debug build it does not exist, so no debug code can
  make it, and every `match` on `Reach` has its arm under the same `cfg`. CI's `npm run build` compiles it.

### The dry run and its log (`commander-operations`, `dry_run.rs`, `run_log.rs`)

```rust
/// A dry run: shares its log and its sequence between clones.
#[derive(Clone, Debug)]
pub struct DryRun(Arc<DryRunInner>);  // { log: Option<JsonlRunLog>, seq: AtomicU64, failed: AtomicBool, log_stopped }
impl DryRun {
    /// `log_stopped` is the composition's: it is handed the error of the append that stopped the log, once.
    pub fn new(log: Option<JsonlRunLog>, log_stopped: fn(&RunLogError)) -> DryRun;
    /// The next record's number: 1, 2, …, shared by every clone.
    pub fn next_seq(&self) -> u64;
    /// Logs one operation's would-be acts; the first append that fails stops the log and goes to `log_stopped`.
    pub fn record(&self, record: &DryRunRecord);
}

/// The name of one development run's log: `run-<seconds>-<pid>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunId(String);
impl RunId {
    pub fn new(started: Timestamp, process: u32) -> RunId;
    pub fn as_str(&self) -> &str;
}

/// An append-only log of one run: `<folder>/<run>.jsonl`, made with `create_new`, one JSON object per line.
#[derive(Debug)]
pub struct JsonlRunLog { file: Mutex<File>, path: PathBuf }
impl JsonlRunLog {
    pub fn create(folder: &Path, run: &RunId) -> Result<JsonlRunLog, RunLogError>;   // makes `folder` if missing
    pub fn path(&self) -> &Path;
    /// Appends `record` as one line of JSON and flushes it.
    pub fn append(&self, record: &DryRunRecord) -> Result<(), RunLogError>;
}
#[derive(Debug, thiserror::Error)]
pub enum RunLogError {
    #[error("cannot write the run's log {path}: {source}")] Write { path: PathBuf, source: std::io::Error },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct DryRunRecord { pub seq: u64, pub operation: OperationKind, pub acts: Vec<ActRecord> }
#[serde(rename_all = "kebab-case")] pub enum OperationKind { MakeFolder, Copy, Move, Trash, DeletePermanently }
pub struct ActRecord {
    pub act: OperationKind,
    #[serde(skip_serializing_if = "Option::is_none")] pub from: Option<String>,
    pub to: Option<String>,            // skipped when none, as `from`
    pub check: Check,                  // "ok" | "refused"
    #[serde(skip_serializing_if = "Option::is_none")] pub reason: Option<String>,   // ReachError::code
}

/// The would-be acts of `operation`, one per item, with the role of each path.
pub fn would_be_acts(operation: &Operation) -> Vec<WouldBe>;
pub struct WouldBe { pub act: OperationKind, pub from: Option<PathBuf>, pub to: Option<PathBuf> }
```

- **One line per operation**:
  `{"seq":1,"operation":"copy","acts":[{"act":"copy","from":"/Users/me/a.txt","to":"/Users/me/b/a.txt","check":"ok"}]}`.
  The acts: `MakeFolder` → `make-folder` to `<parent>/<name>` (`New`); `Copy` and `Move` → one act per item, from it
  (`Existing`) to `<to>/<item's name>` (`New`); `Delete` → `trash` or `delete-permanently`, from each item
  (`Existing`). Real paths, never a file's contents ([`../../restrictions/privacy.md`](../../restrictions/privacy.md)).
- **Where**: `NO_COMMIT/dev-runs/<run>.jsonl` at the repository's root (`NO_COMMIT/` is already git-ignored). The app
  finds the root at compile time in a debug build only: `Path::new(env!("CARGO_MANIFEST_DIR"))` two folders up. The
  run id comes from the composition (`SystemClock` and `std::process::id()` in the app;
  `RunId::new(Timestamp::from_secs(1), 1)` in tests), never from a clock inside the crate.
- A log that cannot be made (a read-only checkout) does not stop the app: the dry run goes on without one. A log that
  stops later is handed to `log_stopped` once and no longer written. `commander-operations` never prints: both are
  told on stderr by the app's composition, through its one output function. The dry run's safety never depends on
  its log.

### The Trash (`commander-operations`, `trash.rs`)

```rust
/// Moves an item to a Trash. Only an admitted path goes in.
pub trait Trash: Send + Sync {
    /// Where the item went.
    fn trash(&self, item: &Admitted) -> Result<PathBuf, TrashError>;
}
/// A sandbox's Trash, `home/.Trash`: the item is renamed into it as `<name>`, else `<stem> 2.<ext>`, …
#[derive(Clone, Debug)] pub struct SandboxTrash { root: SandboxRoot }
impl SandboxTrash { pub fn new(root: SandboxRoot) -> SandboxTrash; }
/// The Trash of a development build outside a sandbox: refuses every call.
#[derive(Clone, Copy, Debug, Default)] pub struct RefusingTrash;

#[derive(Debug, thiserror::Error)]
pub enum TrashError {
    #[error("this build has no Trash")]                     Refused,
    #[error("{path} is not inside the sandbox")]            OutsideSandbox { path: PathBuf },
    #[error("{path} is already in the Trash")]              InTrash { path: PathBuf },
    #[error("the Trash {path} is a link or not a folder")]  BadTrash { path: PathBuf },
    #[error("cannot move {path} to the Trash: {source}")]   Move { path: PathBuf, source: std::io::Error },
}
```

`SandboxTrash` takes only an item strictly inside `<root>/home` (else `OutsideSandbox`) and not in its Trash (else
`InTrash`), makes `home/.Trash` when missing (a link or a file there is `BadTrash`), picks the first free name
(checked with `symlink_metadata`) and renames into it: a move inside the sandbox, never a delete and never onto an
existing name (one process writes a sandbox; the check and the rename are not atomic, held by review). Nothing calls
the Trash in this plan; plan 005's delete does, and adds the real one behind the same trait.

### The guard (`commander-operations`, `guarded.rs`)

```rust
/// The operations port of every composition: each item checked by the reach before the executor sees it.
pub struct GuardedOperations { reach: Reach, executor: Arc<dyn Operations> }
impl GuardedOperations { pub fn new(reach: Reach, executor: Arc<dyn Operations>) -> GuardedOperations; }
impl Operations for GuardedOperations { … }
```

- `Sandbox` and `RealDisk`: every would-be act's paths are admitted first; the first refusal ends the run with
  `Err(OperationError::Refused { reason: error.text() })` and the executor is not called; otherwise the executor runs
  the operation (in this plan `NoOperations`, so `Unavailable`). Plan 005's executor holds a clone of the reach and
  admits each path again right before each act.
- `DryRun`: every act is checked (`Reach::check`), one `DryRunRecord` is logged, the executor is never called, and
  the run ends `Ok(OperationReport { items_done: 0, failures: <each refusal's text, in order>, dry_run: true })`.

**The core changes** (`crates/core/src/operation.rs`, `texts.rs`, `locales/en.json`), one IPC change:

```rust
pub struct OperationReport { pub items_done: u64, pub failures: Vec<Text>,
                             pub dry_run: bool }            // + checked and logged, nothing done ("dryRun")
pub enum OperationError { …, Refused { reason: Text } }    // + never started; becomes OperationOutcome::Refused
```

| Key                                      | English                                                       |
| ---------------------------------------- | ------------------------------------------------------------- |
| `core.operation.dry-run`                 | A dry run: everything was checked and nothing was changed.    |
| `core.operation.refused.not-plain`       | {path} is not a plain path; nothing was done.                 |
| `core.operation.refused.outside-sandbox` | {path} is outside the sandbox; nothing was done.              |
| `core.operation.refused.sandbox-own`     | {path} belongs to the sandbox itself; nothing was done.       |
| `core.operation.refused.through-link`    | {path} is reached through a link; nothing was done.           |
| `core.operation.refused.missing`         | {path} is not there; nothing was done.                        |
| `core.operation.refused.unreadable`      | {path} could not be checked; nothing was done.                |
| `core.operation.refused.sandbox-marker`  | The sandbox's marker is missing or damaged; nothing was done. |

Nothing draws an operation's outcome yet (deferred [Showing an operation's outcome in the
UI](../../deferred/operation-outcome-in-ui.md), due at plan 005); that item gains the line "a report with `dryRun`
ends with `core.operation.dry-run`", which makes decision 1's "the report in the window ends 'a dry run'" true when it
is drawn. Every `OperationReport { … }` of the engine, `commander-testing` and the tests gains `dry_run: false`; the
bindings are regenerated and the UI's fixtures follow.

### The app (`commander-app`)

```rust
// compose.rs — the crate's public API grows by these items, re-exported from lib.rs
/// The places on the system the app reads and writes.
#[derive(Debug)] pub struct Paths { pub data_folder: DataFolder, pub home: PathBuf, pub volumes: PathBuf,
                                    pub startup_root: PathBuf }
/// The system's answers a test replaces: the volumes' probe and the clock.
pub struct Host { pub probe: Arc<dyn VolumeProbe>, pub clock: Arc<dyn Clock> }
impl Host { pub fn system() -> Host; }                     // SystemProbe, SystemClock
/// How the composition reaches the disk.
pub enum Mode {
    DryRun { log: Option<JsonlRunLog> },
    Sandbox { root: SandboxRoot },
    #[cfg(not(debug_assertions))] Release,
}
/// The composed app (`build` comes with `BuildMode`, step 03/02).
pub struct Composition { pub engine: Engine, pub operations: Arc<dyn Operations>, pub build: BuildMode }
pub fn compose(paths: Paths, host: Host, mode: Mode) -> Result<Composition, ComposeError>;
/// The ids of the modules the registry of this build registers, in order.
pub fn module_ids() -> Result<Vec<ModuleId>, ComposeError>;

// mode.rs (private)
#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub(crate) enum Build { Debug, Release }
impl Build { pub(crate) const CURRENT: Build; }            // by cfg!(debug_assertions)
#[derive(Debug, PartialEq, Eq)] pub(crate) enum Choice { Release, DryRun, Sandbox(PathBuf) }
/// The variable is read only by a debug build; a release build ignores it whatever it holds.
pub(crate) fn choose(build: Build, sandbox: Option<OsString>) -> Choice;
/// A debug build under the release identifier refuses to start.
pub(crate) fn check_identity(build: Build, identifier: &str) -> Result<(), ComposeError>;
pub(crate) const RELEASE_IDENTIFIER: &str = "io.github.alexsergey.childhood-commander";
#[cfg(debug_assertions)] pub(crate) const SANDBOX_VARIABLE: &str = "COMMANDER_SANDBOX";
```

`ComposeError` gains `Sandbox(#[from] SandboxError)` ("the sandbox was refused: …"), `ReleaseIdentity` ("a
development build may not run as the released app; start it with `npm run dev`") and, in a debug build,
`ReleaseInDebug` (the `Release` choice cannot be composed). `Choice::Sandbox` with an empty value is `DryRun`.

**`setup`** (`lib.rs`): `check_identity(Build::CURRENT, &app.config().identifier)`; then
`choose(Build::CURRENT, std::env::var_os(SANDBOX_VARIABLE))`, read in `#[cfg(debug_assertions)]` code only (a
release build passes `None`); then `compose_choice(choice, places, Host::system())`, a crate-private function of
`compose.rs` over `Places { data_folder, home, volumes, startup_root, dev_runs: Option<PathBuf> }` (made by
`Places::macos`, which takes over `Paths::macos`'s `/Volumes` and `/`; `dev_runs` is `None` in a release build),
composes each mode:

| Choice    | `Paths`                                                  | `Mode` → reach                 | `BuildMode` |
| --------- | -------------------------------------------------------- | ------------------------------ | ----------- |
| `Release` | the data folder, the home, `/Volumes`, `/`               | `Release` → `RealDisk`         | `release`   |
| `DryRun`  | the same, the development identifier's data folder       | `DryRun { log }` → `DryRun`    | `dry-run`   |
| `Sandbox` | `<root>/.commander-data`, `<root>/home`, `/Volumes`, `/` | `Sandbox { root }` → `Sandbox` | `sandbox`   |

- A sandbox that `SandboxRoot::open` refuses stops the app with the error on stderr: it never falls back to the dry
  run, so a mistyped path cannot pass for a sandbox.
- In sandbox mode the panels may browse the rest of the disk (the zones stay the Mac's), read only: every write is
  refused by the reach. The Trash is not wired in this plan (nothing deletes yet): plan 005's executor takes
  `SandboxTrash` in a sandbox, `RefusingTrash` in a dry run and the real one in a release build.
- The operations port is `GuardedOperations::new(reach, Arc::new(NoOperations))` in every mode; `NoOperations` stays
  in `adapters.rs` until plan 005.
- The app prints through one function: the existing `report_unwatched_volumes` of `compose.rs` becomes
  `tell(warning: &str)`, the composition's one `#[expect(clippy::print_stderr, …)]` function; it tells a volumes
  folder not watched, a dry run's log that could not be made and (as the dry run's `log_stopped`) one that stopped.

**The build in the IPC** (`crates/core/src/app_info.rs`, the one other IPC change):

```rust
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum BuildMode { Release, DryRun, Sandbox { path: String } }
pub struct AppInfo { pub name: String, pub version: String, pub build: BuildMode }   // + build
impl AppInfo { pub fn new(name, version, build: BuildMode) -> Self; }
```

`app_info` takes the `BuildMode` the setup managed as Tauri state (`State<'_, BuildMode>`); no command is added or
renamed, so `build.rs`, the capability and `config.rs`'s lists do not change. `config.rs` gains: the development
config's identifier is the release one with `.dev` appended.

### Scripts

- `package.json`: `"sandbox": "cargo run --quiet --locked -p commander-sandbox --"` and
  `"dev:sandbox": "node scripts/dev-sandbox.ts"`.
- `scripts/dev-sandbox.ts`: `npm run dev:sandbox -- <feature|path>`. A feature (a name with a case file in
  `fixtures/sandboxes/`) runs `npm run sandbox -- <feature>` first (a top-up, harmless) and uses `sandbox/<feature>`;
  anything else is a path, which must be an existing folder holding `.commander-sandbox`. The path is made absolute and
  canonical (`realpathSync`), then `npm run dev` (which names the development config) runs with `COMMANDER_SANDBOX` set;
  its exit status is the script's. The pure part, `resolveSandbox(args, root, probe)` (the whole argument list, a probe
  `{ isFile, isFolder }`), returns
  `{ kind: 'feature', feature, folder } | { kind: 'path', folder } | { kind: 'refused', reason }` and is tested in
  `scripts/dev-sandbox.test.ts` with `node:test` (no argument, two arguments, a feature, an unknown name that is no
  folder, a folder without a marker, a relative path).

### The banner (the UI)

```ts
// logic/use-build-banner.ts
/** The banner's text: null in a release build and until the app's info is known. */
export function useBuildBanner(): null | string;
// kit/contract.ts, FrameProps
/** The development build's banner, drawn by every kit under the window's strip; null in a release build. */
readonly banner: null | string;
```

- `app/ui/src/locales/en.json`: `ui.app.banner.dry-run` "Development build · nothing is written outside a sandbox",
  `ui.app.banner.sandbox` "Sandbox · {path}".
- **The modern kit** (`frame.tsx`, `modern.css`): `<p className="mk-build-banner" role="note">` right under the title
  strip, over the whole width, one line, the path cut at the end with an ellipsis and whole in `title`; colours from
  the notice's warning tokens (`--notice-warning-surface`, `--text-primary`), its height and padding from existing
  tokens (no new colour, no raw length); outside the drag region. **The plain kit** draws `<p role="note">` first in
  its frame.
- `screen.tsx` passes `banner={useBuildBanner()}`; the fixtures' `appInfo` gains `build: { kind: 'release' }`, so no
  existing screenshot changes.

### The case files of this plan

- `fixtures/sandboxes/panels.toml` (the core's browsing). Negative: "a folder that cannot be read keeps the panel
  where it was" (`home/locked`, mode `0o000`; open it), "the parent row cannot be selected" (`select` `..` in a
  subfolder); positive: "folders come before files, each in name order", "a folder is opened and left by its parent
  row", "sizes and ages are shown as the case gives them" (a sparse 2 GiB file, ages `3d` and `400d`).
- `fixtures/sandboxes/demo.toml` (the demo module). Negative: "a peek at a file shows that it is not a folder and
  changes nothing"; positive: "a peek lists a folder's entries with their sizes".

### Every case, run (`crates/e2e/tests/sandboxes.rs`)

The runner lives with the core's other end-to-end tests, which own the event lines (`tests/lines`) and the golden
convention; `commander-e2e` gains the dev-dependencies `commander-app`, `commander-operations` and
`commander-sandbox`.

For each feature of `CaseFile::features("fixtures/sandboxes")`, for each case, negatives first:

1. A temporary folder (`FixtureTree::build(&[])`) holding `sandbox/` and `outside/canary.txt`; `generate` the case
   file into `sandbox/` at `now = 1_700_000_000`.
2. `compose(paths, host, Mode::Sandbox { root })` with `startup_root` the sandbox folder, `volumes` a missing folder,
   the e2e tests' fixed `Probe` (`tests/browse/probe.rs`: one device, a fixed space) and `FakeClock::at(now)`, so no
   report names the Mac or a temporary path. The wait (`settle`, `wait_for`) and `assert_golden` are shared with
   `demo.rs` and `browse.rs` in `tests/support/mod.rs` (moved there by 04/01).
3. Wait until both panels are ready (as `demo.rs` does), snapshot the tree (`TreeSnapshot::take`), run the steps by
   the engine's methods, each entry found by name in the panel's current rows; record every event and every refusal
   until the engine is quiet after each step (a wait is a channel with a timeout, never a sleep).
4. Check: a negative case's sandbox is byte for byte unchanged; every `after` holds; `outside/` is unchanged in every
   case; then compare the report with the golden file. A `0o000` folder is given `0o700` back before the temporary
   folder is dropped (a mode change, not a removal).

```rust
// commander-testing, tree_snapshot.rs
/// A tree as it is on disk: each entry's kind, size, mode, modification time, link target and, for a file of at most
/// 64 KiB, its bytes; never follows a link; a folder it cannot read is recorded as such.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeSnapshot(BTreeMap<PathBuf, EntryState>);
impl TreeSnapshot {
    pub fn take(root: &Path) -> Result<TreeSnapshot, ReportError>;
    /// The paths that differ, one per line, `+`, `-` or `~` first; empty when equal.
    pub fn diff(&self, other: &TreeSnapshot) -> String;
}
```

**The golden report**, `fixtures/sandboxes/golden/<feature>.txt` (`UPDATE_GOLDEN=1 npm run test:e2e:core`):

```
feature demo
case 1 negative: a peek at a file shows that it is not a folder and changes nothing
  step 1 cursor left notes.txt
    panel-changed panel=Left folder=/home total=3 rows=0..3 [.. photos notes.txt] cursor=notes.txt@2 …
  step 2 run left demo.peek
    module-shows view=1 module=demo title=… body=text demo.peek.not-a-folder
  tree unchanged
case 2 positive: a peek lists a folder's entries with their sizes
  …
  after home/photos/a.jpg size 2048: ok
```

Event lines are `tests/lines`' (entries by name, never by id); a refused command is `refused <code>`.

**The UI's answers**, `fixtures/sandboxes/golden/<feature>.json`, written by the same run (same variable):

```json
{ "feature": "demo", "now": 1700000000,
  "cases": [ { "name": "…", "kind": "negative",
               "folders": { "home": [ { "name": "photos", "kind": "folder", "size": null, "modified": 1700000000,
                                         "hidden": false, "extension": null } ] },
               "steps": [ { "do": "run", "panel": "left", "action": "demo.peek",
                            "events": [ { "type": "action-failed", … } ], "refusal": null } ] } ] }
```

`folders` holds every folder a panel showed, its entries in the core's order without ids; `events` every event of
the step but `panel-changed` (whose ids are listing-scoped and change between runs), serialized by serde as the IPC
sends them.

**The rule's test** (in `sandboxes.rs`): negative `a_registered_module_without_a_case_file_fails` (the check, a pure
`missing_case_files(&modules, &features)`, over a made-up module id) and `a_case_file_of_an_unknown_feature_fails`
(a feature that is neither a registered module nor in the list of the core's features, `["panels"]`); positive
`every_registered_module_has_a_case_file` over `commander_app::module_ids()`.

### The UI e2e from the same cases

- `app/ui/e2e/sandbox-cases.ts`: reads every `fixtures/sandboxes/golden/*.json` (`readFileSync`, as the fixtures read
  the dictionaries; no TOML parser in Node, no new dependency) into typed `SandboxCases`; `caseSnapshot(case)` builds
  the `hello` answer with both panels on `home` from `folders.home` (ids by position); `caseAnswers(case)` answers
  `open_entry` and `open_parent` with the `panel-changed` of the folder opened, a step the core refused with
  `refusing(refusal)`, and every other step's command with its recorded events, in order.
- `core-mock.ts` gains `inSequence(...answers)`: a command answered by each in turn, the last one repeated.
- `app/ui/e2e/sandboxes.spec.ts`: `describe('negative cases')` and `describe('positive cases')`, one test per case of
  each file, named `<feature>: <case name>`. It opens the app on the case's snapshot, checks the rows of `home` in
  the core's order, plays each step as the user would (a click on a row for `cursor`, a double-click for `open`,
  `Backspace` for `parent`, `Space` for `select`, a click on a panel for `activate`, a click on the action bar's button
  for `run`) and checks what the core answered is on screen: the rows of an opened folder, a module view's title, a
  failure's text in the notice line. No screenshot.

### Tests (names; negative cases first)

- **core** `sandbox_marker.rs`: negative `rejects_a_text_without_the_signature`, `rejects_a_marker_without_now`,
  `rejects_a_marker_naming_no_case_file`, `rejects_an_unknown_line`, `rejects_a_blank_line`,
  `rejects_a_feature_that_is_not_kebab_case`, `rejects_a_feature_named_twice`; positive
  `parses_what_it_renders`, `renders_the_features_sorted`. `operation.rs`: positive
  `a_refused_run_becomes_a_refused_outcome`, `a_report_serializes_dry_run_as_camel_case`. `texts.rs`: the catalog's
  existing check covers the eight keys. `app_info.rs`: positive `serializes_each_build_mode_by_its_kind`.
- **sandbox** `case_file.rs`: negative one test per `CaseFileError` variant (`rejects_an_unknown_key`,
  `rejects_a_feature_that_does_not_match_its_file`, `rejects_a_file_without_cases`, `rejects_two_cases_of_one_name`,
  `rejects_a_negative_case_after_a_positive_one`, `rejects_an_absolute_path`, `rejects_a_path_that_climbs_out`,
  `rejects_a_path_outside_home`, `rejects_a_path_in_the_trash`, `rejects_two_cases_writing_one_path`,
  `rejects_a_folder_made_implicitly_by_two_cases`, `rejects_a_path_below_a_file`, `rejects_a_text_and_a_size`,
  `rejects_an_age_without_a_unit`, `rejects_a_mode_above_0o777`, `rejects_a_link_out_of_the_sandbox`,
  `rejects_an_expectation_saying_two_things`); positive `reads_the_design_example`, `reads_an_age_in_each_unit`,
  `lists_the_features_of_a_folder_sorted`, `every_case_file_of_the_repository_is_valid`. `case_path.rs` (with the
  generator, its only user): positive `an_age_counts_back_from_now`.
  `generate.rs`: negative `refuses_a_folder_that_is_not_empty_and_has_no_marker`, `refuses_a_damaged_marker`,
  `refuses_a_sandbox_of_another_feature`, `refuses_a_folder_that_is_a_link`, `refuses_a_link_inside_on_a_written_path`,
  `refuses_a_file_where_a_folder_goes`, `never_overwrites_a_changed_file_when_topping_up`,
  `never_removes_an_entry_it_did_not_make`; positive `makes_the_layout_with_marker_home_and_trash`,
  `writes_texts_sizes_as_sparse_files_and_links`, `sets_ages_from_now_and_modes_last`, `tops_up_what_is_missing`,
  `keeps_the_markers_now_when_topping_up`, `makes_a_missing_folder_and_its_parent`. `checklist.rs`: positive
  `lists_negatives_first_with_steps_and_expectations`, `a_negative_case_ends_with_nothing_changed`.
- **operations** `sandbox_root.rs`: negative `refuses_a_relative_path`, `refuses_a_file`, `refuses_a_link`,
  `refuses_a_folder_without_a_marker`, `refuses_a_damaged_marker`, `refuses_a_marker_that_is_a_link`,
  `refuses_a_marker_over_the_limit`; positive `opens_a_generated_sandbox_canonically`. `reach.rs`: negative
  `a_relative_path_is_not_plain`, `a_path_with_dot_dot_is_not_plain`, `the_root_itself_is_outside`,
  `a_sibling_with_the_roots_name_as_prefix_is_outside`, `another_spelling_of_the_root_is_outside`,
  `the_marker_is_the_sandboxs_own`, `the_data_folder_is_the_sandboxs_own`, `the_trash_itself_is_the_sandboxs_own`,
  `a_link_on_the_way_is_refused`, `a_missing_item_is_refused`, `a_new_path_without_its_folder_is_refused`,
  `home_itself_is_the_sandboxs_own`, `expected_md_is_the_sandboxs_own`, `anything_else_at_the_top_is_the_sandboxs_own`,
  `a_marker_removed_since_opening_refuses_every_act`, `a_marker_damaged_since_opening_refuses_every_act`,
  `a_dry_run_admits_nothing`; positive `an_item_inside_is_admitted`, `a_link_itself_is_admitted_as_itself`,
  `a_new_path_in_an_existing_folder_is_admitted`, `an_item_in_the_trash_is_admitted`,
  `a_dry_run_checks_like_the_sandbox_without_a_root`, `each_error_has_its_code_and_text`. `dry_run.rs`: negative
  `a_log_that_cannot_be_made_is_refused`, `an_existing_log_is_never_overwritten`,
  `a_failing_log_does_not_stop_the_dry_run`;
  positive `the_run_id_is_run_seconds_pid`, `writes_one_line_per_operation_in_sequence`,
  `would_be_acts_of_each_operation`, `a_record_carries_paths_never_contents`. `trash.rs`: negative
  `the_refusing_trash_refuses`, `an_item_outside_the_sandbox_is_refused`, `an_item_in_the_trash_is_refused`,
  `a_trash_that_is_a_link_is_refused`, `a_taken_name_is_never_replaced`; positive `moves_an_item_into_the_trash`,
  `makes_the_trash_when_missing`, `numbers_a_taken_name`, `moves_a_link_as_a_link`. `guarded.rs`: negative
  `a_sandbox_refuses_an_item_outside_and_never_calls_the_executor`,
  `a_sandbox_refuses_a_destination_through_a_link`, `a_dry_run_never_calls_the_executor`,
  `a_dry_run_lists_each_refusal_as_a_failure`; positive `a_sandbox_hands_an_admitted_operation_to_the_executor`,
  `a_dry_run_logs_each_operation_and_reports_dry_run`.
- **testing** `tree_snapshot.rs`: negative `a_changed_byte_differs`, `a_changed_mode_differs`, `a_changed_time_differs`,
  `a_new_entry_differs`; positive `an_untouched_tree_is_equal`, `a_link_is_recorded_not_followed`,
  `an_unreadable_folder_is_recorded`.
- **app** `mode.rs`: negative `a_release_build_ignores_the_sandbox_variable`, `an_empty_variable_is_a_dry_run`,
  `a_debug_build_under_the_release_identifier_is_refused`; positive `a_debug_build_without_the_variable_is_a_dry_run`,
  `a_debug_build_with_the_variable_is_a_sandbox`, `the_development_identifier_is_accepted`. `compose.rs`: negative
  `a_folder_without_a_marker_is_not_composed_as_a_sandbox`,
  `the_dry_run_composition_refuses_to_act_and_logs` (an operation on a fixture tree through `Composition::operations`:
  the tree unchanged, one line in the log), `the_sandbox_composition_refuses_a_path_outside`; positive
  `the_sandbox_composition_starts_both_panels_in_its_home`, `the_sandbox_composition_keeps_its_data_in_the_sandbox`,
  `module_ids_lists_demo_in_a_debug_build`. `commands.rs`: positive `app_info_carries_the_build_mode`. `config.rs`:
  positive `the_development_identifier_is_the_release_one_dot_dev`.
- **e2e** `sandboxes.rs`: one test per case file (`panels`, `demo`), each running its cases in order, plus the rule's
  three tests above and `nothing_outside_the_sandbox_changes` (stated per case inside each run).
- **ui** `logic/use-build-banner.test.tsx`: negative `no banner before the app's info`, `no banner in a release build`;
  positive `a dry run says nothing is written outside a sandbox`, `a sandbox names its path`.
  `themes/modern/modern.test.tsx` (frame): negative `no banner is drawn for null`; positive
  `the banner is a note under the title strip with the whole path in its title`. `app/kit-swap.test.tsx`: both kits draw
  the banner from one model. `app/screen.test.tsx`: positive `the screen passes the build's banner to the frame`.
- **ui e2e** `sandboxes.spec.ts` as above; `screens.spec.ts` gains `banner-dry-run` and `banner-sandbox` screenshots
  (WebKit and Chromium) with `appInfo.build` set.
- **scripts** `dev-sandbox.test.ts`: as above, negatives first.

### Repository

- `.commitlintrc.cjs` and `docs/quality.md`: the scopes `sandbox` (this plan's design) and `operations` (the crate is
  created here, not in plan 005).
- `.gitignore`: `/sandbox/`.
- `CLAUDE.md`'s repository map gains `sandbox/` ("sandboxes made by `npm run sandbox`; ignored by git") and
  `README.md`'s commands gain `npm run sandbox`, both in 01/03; `README.md` gains `npm run dev:sandbox` in 03/04.

### Docs changed by the plan

Each doc is written by the step whose change makes it true, in that step's commit; the step that first creates a
section owns it, later steps extend it, and each step's "Docs" names the owner. 04/04 only checks and completes.

- `docs/architecture/README.md`: the crate table (`commander-sandbox` row 01/01; `commander-operations` row 02/01,
  grown by 02/02–02/04: the reach, the dry run, the Trash port, the guard), the layer drawing's operations box, the
  bullets "No file operations yet" and "The app composes from injected paths" (03/01), a section "Development builds
  and sandboxes" (owner 03/01, grown by 03/02–03/04: the three modes, the variable, the identity check, the banner,
  the log), `AppInfo.build` under "Events and commands" (03/02), `FrameProps.banner` under "UI" (03/03).
- `docs/restrictions/deletion-safety.md`: a rule "A development build writes only inside a sandbox" (03/01), enforced
  now by the reach (`RealDisk` exists only in a release build, `GuardedOperations` in every composition); "Tests never
  touch the real home" names the sandboxes' runner (04/01).
- `docs/restrictions/privacy.md`: the dry run's log — debug builds only, real paths, never contents, under the
  git-ignored `NO_COMMIT/dev-runs/` (03/01).
- `docs/testing.md`: a section "Sandboxes" (owner 01/03: the case files and the generator; grown by 04/01: the runner
  and the `.txt` goldens, 04/02: the rule's test, 04/03: the `.json` goldens and the UI's answers), a row "Sandbox
  cases" in the kinds' table (04/01, its UI cell 04/03), the commands (01/03, 03/04); "sandboxes" leaves "Not set up
  yet" (04/01); the coverage exclusion of `crates/sandbox/src/main.rs` (01/03).
- `docs/quality.md`: the scopes; the crate guard's table gains `sandbox` (01/01).
- `docs/rules.md` (04/02): rule 6 gains "Every module and every feature of the core with behaviour a person can try
  ships its case file, `fixtures/sandboxes/<feature>.toml`, negatives first, with its golden report; a registered module
  without one fails the sandboxes' test."
- `docs/architecture/modules.md`: the template and the checklist gain the case file (owner 04/02, grown by 04/03).
- `docs/hacks/README.md`: "No file operations until plan 005" — **Why** in 02/04 (the crate holds the reach, the dry
  run, the Trash port and the guard), **What** and **Where** in 03/01 (`NoOperations` sits behind
  `GuardedOperations`).
- `docs/deferred/`: `operation-outcome-in-ui.md` gains the dry run's line (02/04, once); `sandbox-mode.md` and its row
  removed and `dev-run-record.md` and its row trimmed to what is left (the commands, answers and events of a run, and
  the read-back script), its "Partly taken by" kept (04/04, when the plan is done).
- `docs/dependencies.md`: `toml` 1.2.3, MIT OR Apache-2.0, used by `commander-sandbox` (01/01); the "Used by" of
  `serde`, `serde_json` and `thiserror` follow the crates that take them (01/01, 02/01, 02/02, 04/03).

### Plans (proposed)

| #   | Plan                   | Steps | After  | What                                                           |
| --- | ---------------------- | ----- | ------ | -------------------------------------------------------------- |
| 01  | `01-case-files`        | 3     | —      | the marker, the case file, the generator, two case files       |
| 02  | `02-reach-and-dry-run` | 4     | 01     | the sandbox root, the reach, the dry run, the Trash, the guard |
| 03  | `03-sandbox-mode`      | 4     | 02     | modes, identity check, `AppInfo.build`, banner, `dev:sandbox`  |
| 04  | `04-every-case-run`    | 4     | 01, 03 | the runner, its goldens, the rule, the UI's answers, docs      |

The steps, one commit each:

- **01**: 01 the marker (core) and the case file with its checks (`commander-sandbox` lib, the crate guard's row, the
  `toml` dependency, the scopes); 02 `generate` and `checklist`; 03 the binary, `npm run sandbox`, `/sandbox/`, the
  two case files, the test that every case file of the repository is valid, `README.md`'s and `CLAUDE.md`'s lines.
- **02**: 01 `SandboxRoot`, `Reach::Sandbox`, `Role`, `Admitted`, `ReachError` and the seven refusal texts; 02 the
  dry run, `RunId`, `JsonlRunLog`, `would_be_acts`, `core.operation.dry-run`; 03 the `Trash` port, `SandboxTrash`,
  `RefusingTrash`; 04 `GuardedOperations`, `OperationError::Refused`, `OperationReport.dry_run`, the bindings, the UI's
  fixtures, the hack's row.
- **03**: 01 `mode.rs`, the public `compose`, `Host`, `Mode`, `Composition`, `module_ids`, the setup and the identity
  check (the release arm with `Reach::RealDisk`); 02 `BuildMode` in `AppInfo` through the IPC (core, app, bindings,
  `ipc/`, `state/`, fixtures); 03 the banner (`useBuildBanner`, `FrameProps.banner`, both kits, the keys, the e2e
  screenshots); 04 `scripts/dev-sandbox.ts` and its test, `npm run dev:sandbox`, `README.md`, and the user's look at
  the app in a sandbox and in the dry run (the checkpoint).
- **04**: 01 `TreeSnapshot`, `sandboxes.rs` over both case files, the `.txt` goldens; 02 the rule's test, `rules.md`,
  `modules.md`; 03 the `.json` goldens, `sandbox-cases.ts`, `inSequence`, `sandboxes.spec.ts`; 04 the docs listed
  above checked and completed, the deferred rows, the plan's conclusions, `npm run pre-push` and `npm run test:e2e`.

15 steps, in the order of the table: each plan reads what the one before produced (01's marker is read by 02's reach;
03 composes 02's reach; 04 runs 01's case files through 03's composition). Two steps never edit the same files at
once; `Cargo.lock` is never merged by hand.

## Open questions

None left.

## Decisions

The user's answers of 2026-12-04 (the recommended ones, and one addition on plan 004):

1. **A development build outside a sandbox works on the real disk, read only, and logs its actions**, as the reference
   project does: every operation is planned and checked on the real disk, never executed (a dry run), and each would-be
   act — the operation, its items, what would have happened and why it stopped — is written to the development run's
   log (`NO_COMMIT/dev-runs/<run>.jsonl`, ignored by git), and the report in the window ends "a dry run". This takes
   the logging part of the deferred [development run record](../../deferred/dev-run-record.md).
2. **The UI e2e mocks are built from the case files too**, so the UI and the core test the same cases.

## Agent's calls (to check)

1. The sandboxes live in `sandbox/` at the repository's root (git-ignored), not in `NO_COMMIT/`.
2. The marker file `.commander-sandbox`, the variable `COMMANDER_SANDBOX`.
3. The real Trash in a sandbox only with an explicit flag (`--real-trash`), for checking Finder's Put Back by hand.

Made with the section "Implementation" (2026-12-07):

4. **The marker's format lives in `commander-core`** as pure text (`SandboxMarker`), read by the reach and written by
   the generator, so `commander-sandbox` depends on the core alone. Cost if wrong: the module moves to
   `commander-operations` and the generator takes it as a dependency.
5. **The marker records `now`**, the moment every age counts back from; a top-up keeps it, so one sandbox's ages
   agree. Cost if wrong: one line of the marker.
6. **Every path of a case file starts with `home/`**, and the sandbox's Trash starts empty (no case writes into it).
   Cost if wrong: a looser path rule and a check of the reserved names.
7. **The generator never overwrites, its own `EXPECTED.md` included**: an older checklist is kept and the binary says
   it differs; a fresh sandbox is the developer's `rm -rf`. Chosen over rewriting its own files atomically. Cost if
   wrong: a stale checklist until the folder is made again.
8. **The binary has no `--into`**: it writes only `sandbox/<feature>/` at the repository's root; tests call the
   library with a temporary folder. Cost if wrong: one flag.
9. **Only the real disk's reach is compiled out of a debug build** (`#[cfg(not(debug_assertions))] RealDisk`); the
   sandbox and the dry run are compiled in every build, so they are tested, and only a debug build's composition makes
   them. Chosen over compiling the sandbox out of a release build. Cost if wrong: two `cfg`s and release-only tests.
10. **A dry run never yields an `Admitted` path**: `check` runs every check, `admit` alone gives the token every act
    needs, and a dry run's `admit` always refuses; an executor cannot act in a dry run even by mistake. Cost if wrong:
    none for safety; one method fewer.
11. **A path is inside the sandbox by its names, against the canonical root**: another spelling of the sandbox
    (`/var/…` for `/private/var/…`) is refused as outside rather than resolved. Cost if wrong: a refusal a developer
    meets when starting a sandbox by a link; `dev:sandbox` passes the canonical path.
12. **`OperationReport.dryRun` and `OperationError::Refused` are added now** (one IPC change), so decision 1's "the
    report ends 'a dry run'" is carried by the core; drawing it stays with the deferred
    [operation outcome](../../deferred/operation-outcome-in-ui.md), due at plan 005. Cost if wrong: the field moves to
    plan 005.
13. **The dry run's log folder is found at compile time** (`CARGO_MANIFEST_DIR`, debug builds only), not from a second
    variable; a log that cannot be made is told on stderr and the dry run goes on without it. Cost if wrong: a
    variable set by `npm run dev`, or a refusal to start.
14. **A `COMMANDER_SANDBOX` that is not a valid sandbox stops the app**; it never falls back to the dry run, so a
    mistyped path is seen at once. Cost if wrong: a silent dry run instead.
15. **In sandbox mode the zones stay the Mac's**: the panels may browse the rest of the disk, read only; the reach
    refuses every write outside. Chosen over a startup disk rooted at the sandbox, which the autotest uses. Cost if
    wrong: `Paths` with the sandbox as the startup disk's root.
16. **The runner is `crates/e2e/tests/sandboxes.rs`**, not `app/tauri/tests/sandboxes.rs` as the design sketched: it
    reuses the core e2e's event lines and golden convention, and composes the app through a public
    `commander_app::compose` (`Paths`, `Host`, `Mode`, `Composition`, `module_ids`). Cost if wrong: the file moves and
    the line formatter moves to `commander-testing`.
17. **The UI's mocks come from a JSON golden the Rust runner writes** (each folder's listing without ids, each step's
    events but `panel-changed`), not from a TOML reader in Node: no new npm dependency, and the screen is fed the
    core's own answers to the same cases (decision 2). Ids are left out because the two start listings share one id
    counter on two threads. Cost if wrong: a TOML parser (`smol-toml`, BSD-3-Clause) and listings sorted in
    TypeScript.
18. **The commit scope `operations` is added by this plan**, which creates the crate (plan 005's design adds it
    later). Cost if wrong: none.
19. **The real Trash with `--real-trash` (call 3) comes with plan 005**, with the real Trash itself; this plan builds
    the `Trash` port, `SandboxTrash` and `RefusingTrash`, unwired until 005's delete. Cost if wrong: a flag that refuses
    with "not yet".
20. **The banner is a strip under the title strip**, in the notice's warning colours, worded by two `ui.app.banner.*`
    keys from `AppInfo.build` (`BuildMode`), as the title is worded from `AppInfo`. Cost if wrong: a CSS change, or a
    `Text` from the core.
21. **`toml` 1.2.3 is the case file's parser** (already in `Cargo.lock`, MIT OR Apache-2.0), in `commander-sandbox`
    only. Cost if wrong: another format (JSON) for the case files, which the design names TOML.
22. **The case files of this plan are `panels` (the core's browsing) and `demo` (the demo module)**; the rule's test
    knows the core's features as the list `["panels"]`, which a later plan extends. Cost if wrong: a case file more.
