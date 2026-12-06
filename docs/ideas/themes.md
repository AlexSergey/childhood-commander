# Themes in the style of the classic file managers

**Since:** 2026-12-04

## Problem

Once the app is more or less stable, the user wants it to wear the look of the two-panel file managers it grows from
(the user, 2026-12-04): a theme in the style of the DOS text-mode two-panel manager, one in the style of the classic
Windows two-panel manager, and the app's own modern theme in the style of the reference project. Changing the style
tokens is not enough: the components themselves may change.

## Direction

- Each theme is a full kit of components over one shared logic: plan
  [002](../plans/002-base-architecture/00-design.md), "Themes: the kit", lays the contract and the first, modern kit.
- The text-mode theme likely needs a character grid, a bar of function keys and its own frame; the classic desktop
  theme a window with a toolbar. Each is designed anew, never copied from the products that inspired it
  ([`../restrictions/repository.md`](../restrictions/repository.md), "Clean room").
- **The depth a theme sets** (plan [008](../plans/008-depth-and-settings/readme.md)): besides its colours, the modern
  kit's semantic tokens hold the depth every kit draws in its own way — the sheen laid over raised fills
  (`--surface-raised-sheen`, `--accent-sheen`), the elevation triplets (`--elevation-N-surface`, `-border`,
  `-shadow`), the sidebar and tile surfaces, the fading separators (`--separator-line*`) and the glows (`--glow-*`,
  `none` under increased contrast). A new theme sets these or draws flat, and passes the same contrast test.
- Open: switching at runtime or on restart; whether a theme also brings its own default keymap.
