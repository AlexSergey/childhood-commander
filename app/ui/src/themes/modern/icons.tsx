import type { ReactElement } from 'react';

import type { EntryKind, ZoneKind } from '../../ipc/bindings.generated';

export type IconName =
  | 'alert'
  | 'check'
  | 'chevron-down'
  | 'chevron-left'
  | 'close'
  | 'file'
  | 'folder'
  | 'gear'
  | 'link'
  | 'lock'
  | 'minus'
  | 'parent'
  | 'search'
  | 'startup-disk'
  | 'volume';

const shapes: Record<IconName, ReactElement> = {
  alert: (
    <>
      <path d="M8 2.5l6 10.5H2zM8 6.5v3" />
      <circle cx="8" cy="11.25" r="0.5" />
    </>
  ),
  check: <path d="M3 8.5l3.25 3.25L13 4.75" />,
  'chevron-down': <path d="M4 6l4 4 4-4" />,
  'chevron-left': <path d="M10 3.5l-4.5 4.5 4.5 4.5" />,
  close: <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" />,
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
  parent: <path d="M8 13.25v-9.5M4 7.5l4-4 4 4" />,
  search: (
    <>
      <circle cx="7" cy="7" r="4.25" />
      <path d="M10.25 10.25l3.5 3.5" />
    </>
  ),
  'startup-disk': (
    <>
      <rect height="9" rx="1.5" width="12.5" x="1.75" y="3.5" />
      <path d="M1.75 9.5h12.5" />
      <circle cx="11.5" cy="11.25" r="0.5" />
    </>
  ),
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
  phone: 'volume',
  remote: 'volume',
  'startup-disk': 'startup-disk',
  volume: 'volume',
};

export const iconForEntry = (kind: EntryKind): IconName => entryIcons[kind];

export const iconForZone = (kind: ZoneKind): IconName => zoneIcons[kind];
