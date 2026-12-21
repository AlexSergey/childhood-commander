/* eslint-disable testing-library/no-container, testing-library/no-node-access -- an icon is a hidden svg with no role: the tests read its DOM */
import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { EntryKind, VolumeKind, ZoneKind } from '../../ipc/bindings.generated';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { Icon, iconForEntry, iconForZone, type IconName } from './icons';
import { modernKit } from './index';

const names: readonly IconName[] = [
  'agent',
  'alert',
  'card',
  'check',
  'chevron-down',
  'chevron-left',
  'chevron-right',
  'close',
  'disk-image',
  'eject',
  'file',
  'folder',
  'gear',
  'link',
  'lock',
  'minus',
  'network',
  'parent',
  'phone',
  'plus',
  'search',
  'startup-disk',
  'volume',
];
const entryKinds: readonly EntryKind[] = ['folder', 'file', 'link', 'parent'];
const zoneKinds: readonly ZoneKind[] = ['startup-disk', 'volume', 'phone', 'remote'];

const svgOf = (name: IconName): SVGElement => {
  const { container, unmount } = render(<Icon name={name} />);
  const svg = container.querySelector('svg');
  unmount();
  if (svg === null) {
    throw new Error('no svg');
  }

  return svg;
};

const show = (ui: React.ReactElement): ReturnType<typeof render> =>
  render(
    <I18nProvider core={dictionary} locale="en">
      {ui}
    </I18nProvider>,
  );

describe('icons', () => {
  describe('negative cases', () => {
    it('an icon is hidden from assistive technology', () => {
      for (const name of names) {
        const svg = svgOf(name);
        expect(svg.getAttribute('aria-hidden')).toBe('true');
        expect(svg.getAttribute('focusable')).toBe('false');
      }
    });

    it('an icon carries no colour of its own', () => {
      for (const name of names) {
        const svg = svgOf(name);
        for (const el of [svg, ...Array.from(svg.querySelectorAll('*'))]) {
          for (const attribute of ['fill', 'stroke']) {
            const value = el.getAttribute(attribute);
            expect(value === null || value === 'currentColor' || value === 'none').toBe(true);
          }
        }
      }
    });

    it('an icon has no title and no text', () => {
      for (const name of names) {
        const svg = svgOf(name);
        expect(svg.querySelector('title')).toBeNull();
        expect(svg.textContent).toBe('');
      }
    });

    it('the close button is still named Close', () => {
      show(
        <modernKit.Dialog onClose={vi.fn()} title="T">
          body
        </modernKit.Dialog>,
      );
      const button = screen.getByRole('button', { hidden: true, name: 'Close' });

      expect(button.querySelector('svg.mk-icon')).not.toBeNull();
      fireEvent.click(button);
    });
  });

  describe('positive cases', () => {
    it('draws every icon on a 16 px grid', () => {
      for (const name of names) {
        const svg = svgOf(name);
        expect(svg.getAttribute('viewBox')).toBe('0 0 16 16');
        expect(svg.querySelectorAll('path, circle, rect').length).toBeGreaterThan(0);
      }
    });

    it('maps every entry kind to an icon', () => {
      expect(entryKinds.map(iconForEntry)).toEqual(['folder', 'file', 'link', 'parent']);
    });

    it('maps every zone kind to an icon', () => {
      expect(zoneKinds.map((kind) => iconForZone({ kind, volume: null }))).toEqual([
        'startup-disk',
        'volume',
        'phone',
        'volume',
      ]);
    });

    it('each kind of volume has its icon', () => {
      const icons: Record<VolumeKind, IconName> = {
        'disk-image': 'disk-image',
        external: 'volume',
        internal: 'volume',
        network: 'network',
        removable: 'card',
      };
      for (const [kind, icon] of Object.entries(icons) as [VolumeKind, IconName][]) {
        expect(iconForZone({ kind: 'volume', volume: { kind, mounted: true, readOnly: false, what: '' } })).toBe(icon);
      }
    });

    it("a row shows its kind's icon before its name", () => {
      show(
        <modernKit.EntryRow
          entry={{
            atCursor: false,
            extension: '',
            hidden: false,
            id: 1,
            kind: 'folder',
            modified: '',
            name: 'Docs',
            selected: false,
            size: '',
          }}
          onMenu={vi.fn()}
          onOpen={vi.fn()}
          onPoint={vi.fn()}
          panelActive
          position={1}
          setSize={1}
        />,
      );
      const name = screen.getByRole('option').firstElementChild;

      expect(name?.firstElementChild?.tagName.toLowerCase()).toBe('svg');
      expect(name?.firstElementChild?.nextElementSibling?.textContent).toBe('Docs');
    });

    it("a zone tab shows its kind's icon", () => {
      show(
        <modernKit.ZoneTabs
          addLabel="Add"
          favourites={[]}
          favouritesReadOnly={false}
          freeSpace={null}
          onAdd={vi.fn()}
          onMove={vi.fn()}
          tabs={[
            {
              current: true,
              eject: null,
              id: 1,
              kind: 'startup-disk',
              menu: vi.fn(),
              name: 'Mac',
              notice: null,
              open: vi.fn(),
              parts: null,
              volume: null,
            },
          ]}
        />,
      );

      expect(screen.getByRole('tab').querySelector('svg.mk-icon')).not.toBeNull();
    });
  });
});
