# 002/04 — Localization

**Status:** ✔️ done · **Version:** 0.1.0 · **Date:** 2026-12-04 · **Modules:** core, engine, ui

No user-facing text in code: the core's dictionary and the checks that every key it can emit is there, the merged
dictionary per locale in the engine, and in the UI a small `t()` of its own with plural forms and `Intl` formats, its
own texts as typed keys, and the key checks. English only; a new language is one file per crate. The design:
[`../00-design.md`](../00-design.md), "Localization"; agent's calls 4 and 5 of the design.

Depends on plans 01–03.

## Steps

| #   | Step                                                      | Status      | Consumes   |
| --- | --------------------------------------------------------- | ----------- | ---------- |
| 01  | [The core's texts](./01-core-texts.md)                    | ✔️ done | 01, 02, 03 |
| 02  | [The dictionary in the engine](./02-engine-dictionary.md) | ✔️ done | 04/01      |
| 03  | [`t()` in the UI](./03-ui-translate.md)                   | ✔️ done | 01/09      |
| 04  | [The UI's texts and their checks](./04-ui-key-checks.md)  | ✔️ done | 04/03      |

## Agent's calls (to check)

1. **The core's keys are constants in one catalog** (`crates/core/src/texts.rs`), and keys built from a code
   (`core.error.<code>`, `core.source.<code>`, setting labels) are listed by generating them from the code lists; a
   test compares the catalog with `locales/en.json` both ways (missing and unused).
2. **The engine's and the store's texts live in the core's namespace and dictionary** (`core.panel.…`,
   `core.operation.…`): they are the core's words, and only modules have namespaces of their own.
3. **The count that picks a plural form is the argument named `count`**; a key with plural forms must be given one.
4. **The UI's own dictionary is bundled with the UI** (`app/ui/src/locales/en.json`, imported as JSON), not sent by
   the core; the core's merged dictionary comes through `get_dictionary(locale)`.
5. **A UI key is never built at runtime**: every `t()` call takes a literal `UiKey`, so the unused-key test can find
   every key by reading the source.
6. **A missing key on screen shows the key itself** (never an empty string), and the tests make sure it never
   happens for English.
7. **A module's texts are checked by one function in the core**, `ModuleDescriptor::check_texts`, called by the
   registry and by the module harness, so the app and the tests cannot disagree (pre-flight ruling F9); the registry
   has a crate-private `with_shipped` seam for tests with a translation (F11).

## Conclusions

Built 2026-12-04: every text on screen comes from a dictionary: the core's, the modules', merged per locale by the
engine, and the UI's own.

**Built**

- The core's English dictionary and its catalog; the merged dictionary in the engine; `t()` with plural forms and `Intl`
  formats in the UI; the UI's own texts and the key checks both ways.

**Decided**

- The core's keys are a typed catalog: `CoreKey` has a private field and is declared once by `catalog!`, so nothing
  outside the core can emit a key that is not in it. A module's texts are checked by one core function,
  `ModuleDescriptor::check_texts`.
- English fills what a locale lacks, in the engine for the core and the modules and in `I18nProvider` for the UI.
