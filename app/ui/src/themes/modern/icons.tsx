import type { ReactElement } from 'react';

import type { ButtonSymbol, EntryKind, VolumeKind, ZoneKind } from '../../ipc/bindings.generated';
import type { ZoneTabModel } from '../../logic/models';

export type IconName =
  | 'agent'
  | 'alert'
  | 'card'
  | 'check'
  | 'chevron-down'
  | 'chevron-left'
  | 'chevron-right'
  | 'chevron-up'
  | 'close'
  | 'copy'
  | 'disk-image'
  | 'eject'
  | 'file'
  | 'folder'
  | 'gear'
  | 'link'
  | 'lock'
  | 'minus'
  | 'move'
  | 'network'
  | 'parent'
  | 'phone'
  | 'play'
  | 'plus'
  | 'search'
  | 'star'
  | 'startup-disk'
  | 'terminal'
  | 'trash'
  | 'volume';

const shapes: Record<IconName, ReactElement> = {
  agent: (
    <>
      <rect height="7.5" rx="2" width="11" x="2.5" y="5.75" />
      <path d="M8 5.75v-2.5" />
      <circle cx="8" cy="2.75" r="0.5" />
      <circle cx="5.75" cy="9.5" r="0.5" />
      <circle cx="10.25" cy="9.5" r="0.5" />
      <path d="M1 8.5v2M15 8.5v2" />
    </>
  ),
  alert: (
    <>
      <path d="M8 2.5l6 10.5H2zM8 6.5v3" />
      <circle cx="8" cy="11.25" r="0.5" />
    </>
  ),
  card: (
    <>
      <path d="M6.25 1.75h5.25a1.5 1.5 0 011.5 1.5v9.5a1.5 1.5 0 01-1.5 1.5h-7a1.5 1.5 0 01-1.5-1.5V5z" />
      <path d="M7 4.5v2M10 4.5v2" />
    </>
  ),
  check: <path d="M3 8.5l3.25 3.25L13 4.75" />,
  'chevron-down': <path d="M4 6l4 4 4-4" />,
  'chevron-left': <path d="M10 3.5l-4.5 4.5 4.5 4.5" />,
  'chevron-right': <path d="M6 3.5l4.5 4.5L6 12.5" />,
  'chevron-up': <path d="M4 10l4-4 4 4" />,
  close: <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" />,
  copy: (
    <>
      <rect height="8.5" rx="1.5" width="8.5" x="5.75" y="5.75" />
      <path d="M10.25 3.75v-.5a1.5 1.5 0 00-1.5-1.5h-5.5a1.5 1.5 0 00-1.5 1.5v5.5a1.5 1.5 0 001.5 1.5h.5" />
    </>
  ),
  'disk-image': (
    <>
      <path d="M4 1.75h5l3 3v9.5H4zM9 1.75v3h3" />
      <circle cx="8" cy="9.75" r="2" />
    </>
  ),
  eject: <path d="M8 2.5l5 6.5H3zM3 12.25h10" />,
  file: <path d="M4 1.75h5l3 3v9.5H4zM9 1.75v3h3" />,
  folder: <path d="M1.75 3.75h4l1.5 1.5h7v7.5h-12.5z" />,
  gear: (
    <>
      <circle cx="8" cy="8" r="2" />
      <path d="M8 1.75v2M8 12.25v2M1.75 8h2M12.25 8h2M3.6 3.6l1.4 1.4M11 11l1.4 1.4M12.4 3.6L11 5M5 11l-1.4 1.4" />
    </>
  ),
  link: <path d="M6.5 9.5l3-3M7 4.5l1-1a2.5 2.5 0 013.5 3.5l-1 1M9 11.5l-1 1A2.5 2.5 0 014.5 9l1-1" />,
  lock: (
    <>
      <rect height="7" rx="1.5" width="10" x="3" y="7" />
      <path d="M5.25 7V5a2.75 2.75 0 015.5 0v2" />
      <circle cx="8" cy="10.5" r="0.5" />
    </>
  ),
  minus: <path d="M3.5 8h9" />,
  move: <path d="M2.5 8h10M9 4.5l3.5 3.5L9 11.5" />,
  network: (
    <>
      <circle cx="8" cy="8" r="6.25" />
      <path d="M1.75 8h12.5M8 1.75c1.75 1.75 2.5 4 2.5 6.25S9.75 12.5 8 14.25C6.25 12.5 5.5 10.25 5.5 8S6.25 3.5 8 1.75z" />
    </>
  ),
  parent: <path d="M8 13.25v-9.5M4 7.5l4-4 4 4" />,
  phone: (
    <>
      <rect height="13" rx="1.5" width="7.5" x="4.25" y="1.5" />
      <path d="M7 12h2" />
    </>
  ),
  play: <path d="M5 3.25v9.5l7.5-4.75z" />,
  plus: <path d="M8 3.5v9M3.5 8h9" />,
  search: (
    <>
      <circle cx="7" cy="7" r="4.25" />
      <path d="M10.25 10.25l3.5 3.5" />
    </>
  ),
  star: <path d="M8 1.75l1.9 4.1 4.35.5-3.25 3 .9 4.4L8 11.55 4.1 13.75l.9-4.4-3.25-3 4.35-.5z" />,
  'startup-disk': (
    <>
      <rect height="9" rx="1.5" width="12.5" x="1.75" y="3.5" />
      <path d="M1.75 9.5h12.5" />
      <circle cx="11.5" cy="11.25" r="0.5" />
    </>
  ),
  terminal: (
    <>
      <rect height="11" rx="1.5" width="12.5" x="1.75" y="2.5" />
      <path d="M4.5 6l2 2-2 2M8.5 10.25h3" />
    </>
  ),
  trash: <path d="M2.5 4h11M6 4V2.5h4V4M3.75 4l.75 9.5h7l.75-9.5M6.5 6.5v5M9.5 6.5v5" />,
  volume: (
    <>
      <rect height="6" rx="1.5" width="12.5" x="1.75" y="5" />
      <circle cx="11.5" cy="8" r="0.5" />
    </>
  ),
};

/** One of the kit's icons: 16 px grid, the text's colour, hidden from assistive technology. */
export function Icon({ name }: { readonly name: IconName }): ReactElement {
  return (
    <svg
      aria-hidden="true"
      className="mk-icon"
      fill="none"
      focusable="false"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth="1.5"
      viewBox="0 0 16 16"
    >
      {shapes[name]}
    </svg>
  );
}

const entryIcons: Record<EntryKind, IconName> = {
  file: 'file',
  folder: 'folder',
  link: 'link',
  parent: 'parent',
};

const zoneIcons: Record<ZoneKind, IconName> = {
  phone: 'phone',
  remote: 'volume',
  'startup-disk': 'startup-disk',
  volume: 'volume',
};

const volumeIcons: Record<VolumeKind, IconName> = {
  'disk-image': 'disk-image',
  external: 'volume',
  internal: 'volume',
  network: 'network',
  removable: 'card',
};

export const iconForEntry = (kind: EntryKind): IconName => entryIcons[kind];

export const iconForZone = ({ kind, volume }: Pick<ZoneTabModel, 'kind' | 'volume'>): IconName =>
  volume === null ? zoneIcons[kind] : volumeIcons[volume.kind];

const symbolIcons: Record<ButtonSymbol, IconName> = {
  copy: 'copy',
  folder: 'folder',
  gear: 'gear',
  move: 'move',
  play: 'play',
  star: 'star',
  terminal: 'terminal',
  trash: 'trash',
};

export const iconForSymbol = (symbol: ButtonSymbol): IconName => symbolIcons[symbol];
