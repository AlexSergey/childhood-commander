import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const sheet = (name: string): string =>
  readFileSync(join(dirname(fileURLToPath(import.meta.url)), name), 'utf8').replaceAll(/\/\*[\s\S]*?\*\//gu, '');
const css = `${sheet('modern.css')}${sheet('zone-tabs.css')}`;

const dialogsCss = readFileSync(join(dirname(fileURLToPath(import.meta.url)), 'dialogs.css'), 'utf8').replaceAll(
  /\/\*[\s\S]*?\*\//g,
  '',
);

const bodyOf = (selector: string): string => {
  const rule = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].find(
    (m) => (m[1] ?? '').trim() === `[data-theme='modern'] ${selector}`,
  );

  return rule?.[2] ?? '';
};

describe('the window chrome', () => {
  describe('negative cases', () => {
    it('modern.css holds no dialog rule', () => {
      expect(css).not.toMatch(/\.mk-dialog|\.mk-question|\.mk-progress/);
    });

    it('the active panel takes no accent', () => {
      expect(bodyOf('.mk-panel')).not.toMatch(/--accent/);
      expect(bodyOf('.mk-panel[data-active]')).not.toMatch(/--accent/);
    });

    it('the column header has no raw letter spacing', () => {
      const columns = bodyOf('.mk-columns');

      expect(columns).toMatch(/letter-spacing:\s*var\(--type-label-tracking\)/);
      expect(columns).not.toMatch(/letter-spacing:\s*[\d.]/);
    });

    it('the title strip draws no border', () => {
      expect(bodyOf('.mk-titlebar')).not.toMatch(/border/);
    });

    it("the divider's glow is faded, never animated", () => {
      const after = bodyOf('.mk-divider::after');

      expect(after).toMatch(/box-shadow:\s*var\(--glow-accent\);/);
      expect(after).toMatch(/transition:\s*opacity var\(--duration-2\)/);
      expect(after).not.toMatch(/transition:[^;]*box-shadow/);
    });

    it("the cursor's edge and its glow are never one shadow list", () => {
      const edged = [...css.matchAll(/[^{}]+\{([^{}]*)\}/g)].filter((m) => (m[1] ?? '').includes('--list-cursor-edge'));

      expect(edged.length).toBeGreaterThan(0);
      for (const m of edged) {
        expect(m[1]).not.toMatch(/--list-cursor-glow/);
      }
    });

    it('a row writes no raw inset', () => {
      expect(bodyOf('.mk-entries')).toMatch(/inset-inline:\s*var\(--space-1\);/);
      expect(bodyOf('.mk-entries')).not.toMatch(/inset-inline:\s*[\d.]/);
    });
  });

  describe('positive cases', () => {
    it('a panel is level 1 with the sheen and the active one level 2', () => {
      const panel = bodyOf('.mk-panel');
      const active = bodyOf('.mk-panel[data-active]');

      expect(panel).toMatch(/background:\s*var\(--surface-raised-sheen\),\s*var\(--list-surface-inactive\)/);
      expect(panel).toMatch(/border:\s*1px solid var\(--elevation-1-border\)/);
      expect(panel).toMatch(/box-shadow:\s*var\(--elevation-1-shadow\)/);
      expect(panel).toMatch(/border-radius:\s*var\(--radius-5\)/);
      expect(active).toMatch(/background:\s*var\(--surface-raised-sheen\),\s*var\(--list-surface\)/);
      expect(active).toMatch(/border-color:\s*var\(--elevation-2-border\)/);
      expect(active).toMatch(/box-shadow:\s*var\(--elevation-2-shadow\)/);
    });

    it('the path and the status line have a rule fading to the right', () => {
      expect(bodyOf('.mk-path-bar::after')).toMatch(/background:\s*var\(--separator-line\)/);
      expect(bodyOf('.mk-status::before')).toMatch(/background:\s*var\(--separator-line\)/);
      expect(bodyOf('.mk-status')).not.toMatch(/border/);
    });

    it("the zone tabs' segment is the tile", () => {
      expect(bodyOf('.mk-zones .mk-track-segment')).toMatch(/background:\s*var\(--surface-tile\);/);
    });

    it('the title strip is the sidebar surface with a centred fading rule', () => {
      expect(bodyOf('.mk-titlebar')).toMatch(/background:\s*var\(--surface-sidebar\)/);
      expect(bodyOf('.mk-titlebar::after')).toMatch(/background:\s*var\(--separator-line-centred\)/);
    });

    it('the action bar has a centred fading rule above it', () => {
      expect(bodyOf('.mk-actions::before')).toMatch(/background:\s*var\(--separator-line-centred\)/);
      expect(bodyOf('.mk-actions')).not.toMatch(/border/);
    });

    it('a key cap is the tile surface', () => {
      expect(bodyOf('.mk-action-key')).toMatch(/background:\s*var\(--surface-tile\)/);
    });

    it("the active cursor's glow sits on its ::after", () => {
      const after = bodyOf(".mk-entry[aria-selected='true'][data-panel-active]::after");

      expect(after).toMatch(/box-shadow:\s*var\(--list-cursor-glow\);/);
      expect(after).toMatch(/pointer-events:\s*none/);
      expect(after).toMatch(/border-radius:\s*inherit/);
    });

    it('the selected bar is the accent edge size', () => {
      expect(bodyOf('.mk-entry')).toMatch(/border-radius:\s*var\(--radius-3\)/);
      const bar = bodyOf('.mk-entry[data-selected]::before');

      expect(bar).toMatch(/width:\s*var\(--size-accent-edge\)/);
      expect(bar).toMatch(/background:\s*var\(--list-selected-mark\)/);
      expect(bodyOf('.mk-entry[data-selected]')).not.toMatch(/border/);
    });

    it("the header's start border matches the rows'", () => {
      const rule = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].find((m) =>
        /\.mk-columns,\s*\[data-theme='modern'\] \.mk-entry$/.test((m[1] ?? '').trim()),
      );

      expect(rule?.[2]).toMatch(/border-inline-start:\s*var\(--size-accent-edge\) solid transparent/);
      expect(bodyOf('.mk-columns')).toMatch(/margin-inline:\s*var\(--space-1\)/);
    });

    it('a dialog is level 3 with the sheen and its title in title-3', () => {
      const dialog = /\.mk-dialog \{([^}]*)\}/.exec(dialogsCss)?.[1] ?? '';
      const title = /\.mk-dialog-title \{([^}]*)\}/.exec(dialogsCss)?.[1] ?? '';

      expect(dialog).toMatch(/background:\s*var\(--surface-raised-sheen\), var\(--elevation-3-surface\)/);
      expect(dialog).toMatch(/border:\s*1px solid var\(--elevation-3-border\)/);
      expect(dialog).toMatch(/box-shadow:\s*var\(--elevation-3-shadow\)/);
      expect(dialog).toMatch(/border-radius:\s*var\(--radius-6\)/);
      expect(title).toMatch(/font-size:\s*var\(--type-title-3-size\)/);
      expect(title).toMatch(/font-weight:\s*var\(--type-title-3-weight\)/);
    });
  });
});
