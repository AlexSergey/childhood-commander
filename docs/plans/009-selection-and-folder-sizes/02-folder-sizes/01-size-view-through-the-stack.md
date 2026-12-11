# 009/02/01 — `SizeView` through the stack

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-11 · **Modules:** core, engine, system, testing, e2e,
app, ui, docs

A row's size stops being `Option<ByteSize>` (`None` for a folder) and becomes a `SizeView`: `bytes` for a file or a
link, `unknown` for a folder not sized and the parent row, `counting` while a folder is sized, `counted` (with
`partial`) once it is. Nothing sizes yet (02/02 does): every folder is `unknown`, so the screen shows what it shows
today. The whole IPC change is in this commit: the core type, the engine's rows and `EntryRef.size`, the regenerated
bindings, the UI's size text (`size-text.ts`) and its two words, the mocks and fixtures, the sandbox runner's rows and
every `.json` golden. The clock port gains `millis`, the 100 ms throttle's time (02/02), with the system clock and the
fake giving it exactly. The design: [`../00-design.md`](../00-design.md), "Implementation" ("The core": `size_view.rs`,
`panel.rs`, `clock.rs`; "The adapters"; "The UI": `size-text.ts`; "Dictionary keys": the UI's), "Plans" 02/01; decisions
12 and 15; agent's call 6.

## Consumes

Plan 01/01: nothing beyond the crate as it stands; plan 01/04: the bindings and the `.json` goldens as 01/04 left them
(the step regenerates both on top). The code as built: `EntryView` (`crates/core/src/panel.rs`), `ByteSize`
(`crates/core/src/size.rs`), `Clock` (`crates/core/src/clock.rs`), `EntryRef.size: Option<ByteSize>`
(`crates/core/src/target.rs`, unchanged), `Panel::listed` and `Panel::entry_ref` (`crates/engine/src/panels.rs`),
`SystemClock` (`crates/system/src/clock.rs`), `FakeClock` (`crates/testing/src/fake_clock.rs`), `UiEntry`
(`crates/e2e/tests/sandboxes/run.rs`), the UI's `entryModel` (`app/ui/src/logic/use-panel.ts`), `formatSize` and
`I18n` (`app/ui/src/i18n`).

## Files

- `crates/core/src/size_view.rs` (new) — `SizeView`, `known`, `sort_bytes`, their tests.
- `crates/core/src/lib.rs` — `mod size_view;`, `pub use size_view::SizeView;`.
- `crates/core/src/panel.rs` — `EntryView.size: SizeView` and its doc lines (the struct's "`size` is `None` for a
  folder" becomes "`size` says what is known of the size"); the two serialization tests updated.
- `crates/core/src/clock.rs` — `Clock::millis` (a default method).
- `crates/system/src/clock.rs` — `SystemClock::millis`; its test.
- `crates/testing/src/fake_clock.rs` — milliseconds inside, `advance_millis`, `millis`; its tests.
- `crates/engine/src/panels.rs` — `listed` builds `SizeView`; `entry_ref` takes `view.size.known()`; the tests that
  read `size` (`lists_folders_first_and_gives_fresh_ids`, `a_folder_below_the_root_lists_the_parent_row_first`,
  `the_target_holds_the_cursor_and_the_selection`) read `SizeView`.
- `crates/e2e/tests/sandboxes/run.rs` — `UiEntry.size: SizeView`.
- `app/tauri/tests/bindings.rs` — `listed::<SizeView>` just before `listed::<EntryView>`; `SizeView` in the `use`.
- `app/ui/src/ipc/bindings.generated.ts` — regenerated, never edited.
- `app/ui/src/logic/size-text.ts` (new), `app/ui/src/logic/size-text.test.ts` (new).
- `app/ui/src/logic/use-panel.ts` — `entryModel` takes the size text from `sizeText`.
- `app/ui/src/locales/en.json` — `ui.size.at-least`, `ui.size.counting`, in key order.
- `app/ui/src/test/fixtures.ts` — `bytes(value)`, `UNKNOWN_SIZE`; `entryView` takes a `SizeView`; the rows built with
  them.
- `app/ui/e2e/fixtures/browse.ts` (`entry` defaults to `UNKNOWN_SIZE`, `NOTES` and `README` and `report.pdf` use
  `bytes`), `app/ui/e2e/fixtures/demo.ts` (`entry` turns its `null | number` into a `SizeView`),
  `app/ui/e2e/fixtures/huge-folder.ts` (`hugeRow`), `app/ui/e2e/fixtures/screens.ts` (its three files),
  `app/ui/e2e/core-mock.ts` (`windowed`'s rows: `size: { bytes: row * 1024, kind: 'bytes' }`, written inline: the page
  cannot import), `app/ui/e2e/sandboxes.spec.ts` (`expectShown` writes a row's size through `sizeText`).
- `fixtures/sandboxes/golden/*.json` — rewritten: only the rows' `size` changes.

## Produces

```rust
// crates/core/src/size_view.rs
/// The size column of one row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SizeView {
    /// A file's or a link's size, from the listing.
    Bytes {
        /// The size.
        bytes: ByteSize,
    },
    /// A folder not sized, or whose sizing was cancelled; the parent row.
    Unknown,
    /// A folder being sized.
    Counting,
    /// A folder sized; `partial` when a folder below it could not be read.
    Counted {
        /// What was counted.
        bytes: ByteSize,
        /// A folder below it could not be read: the size is at least `bytes`.
        partial: bool,
    },
}
impl SizeView {
    /// The size when it is whole: `Bytes`, or `Counted` not partial; for `EntryRef.size` and the status line.
    pub fn known(self) -> Option<ByteSize>;
    /// What plan 007 sorts by: `Bytes` and `Counted` (partial too); `None` sorts after every size.
    pub fn sort_bytes(self) -> Option<ByteSize>;
}
// {"kind":"bytes","bytes":120} · {"kind":"unknown"} · {"kind":"counting"} · {"kind":"counted","bytes":4096,"partial":false}

// crates/core/src/panel.rs
pub struct EntryView { /* … */
    /// What is known of the size: a file's or a link's bytes, a folder's once sized.
    pub size: SizeView,
    /* … */
}

// crates/core/src/clock.rs
pub trait Clock: Send + Sync {
    /// Now, in whole seconds since the Unix epoch.
    fn now(&self) -> Timestamp;
    /// Milliseconds on the same clock, for throttling; the default is `now()` in milliseconds.
    fn millis(&self) -> u64 {
        self.now().secs().saturating_mul(1000)
    }
}

// crates/system/src/clock.rs
impl Clock for SystemClock {
    fn now(&self) -> Timestamp;   // unchanged
    /// The wall clock in milliseconds since the epoch (0 before it, `u64::MAX` past it).
    fn millis(&self) -> u64;      // SystemTime::now().duration_since(UNIX_EPOCH), `as_millis` saturated into u64
}

// crates/testing/src/fake_clock.rs: an AtomicU64 of milliseconds.
impl FakeClock {
    pub fn at(secs: u64) -> Self;          // secs × 1000 (saturating)
    pub fn set(&self, secs: u64);          // secs × 1000
    pub fn advance(&self, secs: u64);      // + secs × 1000
    /// Moves the clock forward by `millis` milliseconds.
    pub fn advance_millis(&self, millis: u64);
}
impl Clock for FakeClock {
    fn now(&self) -> Timestamp;            // the milliseconds / 1000
    fn millis(&self) -> u64;               // the milliseconds
}
```

- `Panel::listed`: a `Folder` row's size is `SizeView::Unknown`, a `File` or a `Link` row's `SizeView::Bytes { bytes:
  ByteSize::new(entry.size) }`, the parent row's `Unknown`. `entry_ref`: `size: view.size.known()` (`EntryRef.size`
  stays `Option<ByteSize>`).
- `UiEntry.size: SizeView` (copied from the row): the `.json` goldens' rows say `{"kind": "bytes", "bytes": …}` or
  `{"kind": "unknown"}`.

```ts
// app/ui/src/logic/size-text.ts
import type { SizeView } from '../ipc/bindings.generated';
import type { I18n } from '../i18n/i18n-context';

/** The size cell's text: bytes by `formatSize`, a partial count as `ui.size.at-least`, a sizing as
 * `ui.size.counting`, nothing for an unknown size. */
export const sizeText = (size: SizeView, i18n: Pick<I18n, 'locale' | 't'>): string;
// bytes → formatSize(size.bytes, locale); counted, not partial → formatSize(size.bytes, locale);
// counted, partial → t('ui.size.at-least', { size: { kind: 'size', value: size.bytes } });
// counting → t('ui.size.counting'); unknown → ''.

// app/ui/src/logic/use-panel.ts
const entryModel = (entry: EntryView, view: PanelView, i18n: Pick<I18n, 'locale' | 't'>): EntryModel => ({
  /* … */ size: sizeText(entry.size, i18n), /* … */
});

// app/ui/src/test/fixtures.ts
export const bytes = (value: number): SizeView => ({ bytes: value, kind: 'bytes' });
export const UNKNOWN_SIZE: SizeView = { kind: 'unknown' };
```

The UI's words (`app/ui/src/locales/en.json`):

| Key                | English    |
| ------------------ | ---------- |
| `ui.size.at-least` | `≥ {size}` |
| `ui.size.counting` | `Counting…` |

The modern kit and the plain test kit are unchanged: the row model's `size` is the text they already draw.

## Tests

- `crates/core/src/size_view.rs`, negative: `an_unknown_or_counting_size_is_not_known` (`Unknown`, `Counting` →
  `known() == None`, `sort_bytes() == None`), `a_partial_count_is_not_known_but_sorts`
  (`Counted { 4096, partial: true }` → `known() == None`, `sort_bytes() == Some(4096)`). Positive:
  `bytes_and_a_whole_count_are_known` (`Bytes { 120 }` → `Some(120)`; `Counted { 4096, false }` → `Some(4096)`, both
  sort by it), `size_view_is_tagged_kebab_case_on_the_wire` (the four JSON forms above, exactly).
- `crates/core/src/panel.rs`: `entry_view_serializes_the_new_fields_camel_case` (its `size` is `Bytes { 7 }` and the
  JSON's `size` is `{"kind":"bytes","bytes":7}`), `panel_view_serializes_rows_and_cursor_camel_case`
  (`json["rows"]["entries"][0]["size"]["bytes"] == 10`, `…["kind"] == "bytes"`).
- `crates/core/src/clock.rs` (new `mod tests`), positive `the_default_millis_are_the_seconds_times_a_thousand` (a
  clock whose `now` is 7 s gives 7 000; `u64::MAX` s saturates to `u64::MAX`).
- `crates/system/src/clock.rs`, positive `the_system_millis_agree_with_its_seconds` (`millis() / 1000` is within one
  second of `now().secs()` read just before; the adapter's own test, the accepted wall-clock exception, as its
  existing one).
- `crates/testing/src/fake_clock.rs`, positive `the_fake_clock_advances` (kept: seconds), `the_fake_clock_keeps_millis`
  (`at(2)` → `millis() == 2000`; `advance_millis(250)` → 2250 and `now().secs() == 2`; `advance_millis(750)` →
  `now().secs() == 3`).
- `crates/engine/src/panels.rs`: `lists_folders_first_and_gives_fresh_ids` reads `[("a", SizeView::Unknown), ("b", SizeView::Bytes { bytes:
  ByteSize::new(7) })]`; `a_folder_below_the_root_lists_the_parent_row_first` reads `(parent.size, …) == (SizeView::Unknown, None, None)`;
  `the_target_holds_the_cursor_and_the_selection` keeps `cursor.size == None` (a folder) and `Some(ByteSize::new(7))`
  (a file). New negative `a_folder_lists_with_an_unknown_size_and_no_known_size_in_the_target` (the folder `docs` of
  `sample()` → `SizeView::Unknown` in the view, `None` in `target().cursor`).
- `app/tauri/tests/bindings.rs`: the generated file equals the committed one.
- `app/ui/src/logic/size-text.test.ts`, `describe('negative cases')`: `an unknown size is empty`, `a partial count says
  at least` (`{ kind: 'counted', bytes: 1500, partial: true }` → `≥ 1.5 kB`); `describe('positive cases')`: `a file's
  bytes are formatted` (`120` → `120 bytes`), `a whole count is formatted as bytes` (`4096` → `4.1 kB`), `a folder
  being sized says Counting…`.
- `app/ui/src/logic/use-panel.test.tsx`: the existing row test passes unchanged (`''` for `..` and `Documents`,
  `120 bytes`, `4.1 kB`); new positive `shows a counted folder's size and a counting folder's word` (the folder row with
  `counted` 4096 → `4.1 kB`; with `counting` → `Counting…`).
- `app/ui/src/i18n/keys.test.ts` passes with the two new keys (each used in `size-text.ts`).
- `app/ui/e2e/sandboxes.spec.ts` and every other spec pass unchanged in behaviour (no screenshot changes: every folder
  still shows an empty size cell).

## Checks

- `cargo nextest run -p commander-core -p commander-engine -p commander-system -p commander-testing`
- `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings`, the diff read (`SizeView` added,
  `EntryView.size` is `SizeView`), then `cargo nextest run -p commander-app`
- `npm run test:e2e:core` (fails only on the `.json` goldens' rows), `UPDATE_GOLDEN=1 npm run test:e2e:core`, the diff
  read (only rows' `size` changed; no `.txt` golden changed), `npm run test:e2e:core` again
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`
- `npx vitest run src/logic/size-text.test.ts src/logic/use-panel.test.tsx src/i18n src/ipc` (in `app/ui`),
  `npm run lint:ts`, `npm run lint:code`, `npx knip`
- `npm run test:e2e:ui` (every screenshot unchanged)

## Docs

`docs/architecture/README.md`: "The panels" — a row's size is a `SizeView` (`bytes` from the listing, `unknown` for a
folder until it is sized, `counting`, `counted` with `partial`); `EntryRef.size` is the size only when whole. "Layers"
(the ports' paragraph) — the clock gives whole seconds and, for throttling, milliseconds (`Clock::millis`).

## Commit

`feat(core): a row's size as a SizeView, the clock's milliseconds`
