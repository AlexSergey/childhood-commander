import type { KeyboardEvent, RefObject } from 'react';

import { useOutgrown } from './use-outgrown';

type Sideways = {
  readonly 'aria-label'?: string;
  readonly onBlur?: () => void;
  readonly onKeyDown?: (event: KeyboardEvent<HTMLElement>) => void;
  readonly role?: 'group';
  readonly tabIndex?: 0;
};

/** How far a press of ← or → goes, in px. */
const STEP = 40;

const FITS: Sideways = {};

const isWider = (box: HTMLElement): boolean => box.scrollWidth > box.clientWidth;

/** ← and → scroll the box, which not every web view does by itself, and never the page around it. */
const scrollByKey = (event: KeyboardEvent<HTMLElement>): void => {
  const way = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;

  if (way === 0 || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) {
    return;
  }
  event.preventDefault();
  event.currentTarget.scrollLeft += way * STEP;
};

/**
 * What the box `ref` has so that the keys can scroll it sideways: the focus, a name and its keys, while it is wider
 * than its place. One that fits is no stop of Tab.
 */
export const useSideways = (ref: RefObject<HTMLElement | null>, name: string): Sideways => {
  const [isStop, onBlur] = useOutgrown(ref, isWider);

  return isStop ? { 'aria-label': name, onBlur, onKeyDown: scrollByKey, role: 'group', tabIndex: 0 } : FITS;
};
