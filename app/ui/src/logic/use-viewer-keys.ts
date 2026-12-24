import { useEffect, useLayoutEffect, useRef } from 'react';

import type { KeyBinding, ViewerAct, ViewerView } from '../ipc/bindings.generated';
import type { CoreState } from '../state/core-state';

import { askQuit } from '../ipc';
import { isComposing } from '../kit/composing';
import { lendPageFocus } from '../kit/page-focus';
import { send } from '../state/connect';
import { useCore } from '../state/store';
import { isMenuChordOverText } from './filter-keys';
import { askFind } from './find-acts';
import { askOutline } from './outline-acts';
import { isAppKey, isTextField, matches, runnable } from './use-keymap';
import { movesPicture } from './use-picture';
import { isPartSelected } from './use-selection';
import { useCoreStore } from './use-send';
import { settingValue } from './use-setting-value';
import { useTakenKeys } from './use-taken-keys';
import { useFocusReturn } from './use-view-keys';
import { viewerBinding } from './viewer-binding';
import { viewerDeed, WRAP } from './viewer-command';

// The keys that move what is shown: the viewer's own, not in its keymap, as the picker's are.
const SCROLL_KEYS: ReadonlySet<string> = new Set([
  'ArrowDown',
  'ArrowLeft',
  'ArrowRight',
  'ArrowUp',
  'End',
  'Home',
  'PageDown',
  'PageUp',
]);

const isBare = (event: KeyboardEvent): boolean => !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey;

/** A bare key that scrolls: none of the native menu's, so the browser may have it. */
const isScrollKey = (event: KeyboardEvent): boolean => isBare(event) && SCROLL_KEYS.has(event.key);

/** Whether the focused list has no use for the key: a chord or a function key. The others choose in it or leave it. */
const passesList = (event: KeyboardEvent): boolean =>
  event.target instanceof HTMLSelectElement &&
  event.target.closest('dialog') === null &&
  (event.altKey || event.ctrlKey || event.metaKey || /^F\d+$/.test(event.key));

/**
 * The step ← or → makes through the pictures of the folder; `null` when the arrow is something else's: of the tabs, of
 * another mode of a file that has a picture to go back to, or of a picture that is not seen whole and moves by it. A
 * file with a picture's name that is none has no such mode, and the way goes on from it.
 */
const arrowStep = (event: KeyboardEvent, { browse, mode, modes }: ViewerView): 'next' | 'previous' | null => {
  const step = event.key === 'ArrowRight' ? 'next' : event.key === 'ArrowLeft' ? 'previous' : null;
  const inTabs = event.target instanceof Element && event.target.closest('[role="tablist"]') !== null;

  const isBesidePicture = mode !== 'image' && modes.includes('image');

  return step === null || !isBare(event) || inTabs || browse === null || isBesidePicture || movesPicture()
    ? null
    : step;
};

/** Whether the key is a chord the native menu could have, pressed in the field of the bar that searches in the text. */
const passesFindField = (event: KeyboardEvent): boolean =>
  event.target instanceof Element && event.target.closest('[data-find-field]') !== null && isMenuChordOverText(event);

/** Whether the key is one of the viewer's: none of a field, of a list or of a dialog. */
const isViewerKey = (event: KeyboardEvent): boolean => isAppKey(event) || passesList(event) || passesFindField(event);

/**
 * Whether the key closes what goes before the viewer, which is closed then: the bar that searches, or the outline of a
 * document. The two are never shown together, as a document is searched as its text.
 */
const closesInside = (event: KeyboardEvent): boolean =>
  event.key === 'Escape' &&
  isBare(event) &&
  !event.repeat &&
  !event.defaultPrevented &&
  !isComposing(event) &&
  !(event.target instanceof Element && event.target.closest('dialog, select') !== null) &&
  (askFind('close') || askOutline('hide'));

const isStep = (act: ViewerAct): boolean => act === 'next' || act === 'previous';

/** Whether the key turns a branch of the tree shown: Enter, unless the viewer has another use for it. */
const isTreeKey = (event: KeyboardEvent, { body }: ViewerView, keymap: readonly KeyBinding[]): boolean =>
  body.kind === 'tree' && isBare(event) && event.key === 'Enter' && viewerBinding(event, keymap) === undefined;

/** Whether the key is of the link that has the focus: Enter, whatever the viewer or the panels do by it. */
const isLinkKey = (event: KeyboardEvent): boolean =>
  isBare(event) &&
  event.key === 'Enter' &&
  event.target instanceof Element &&
  event.target.closest('[role="link"]') !== null;

/** Whether the key opens or closes the details whose words have the focus: Space, as it presses a button. */
const isDetailsKey = (event: KeyboardEvent): boolean =>
  isBare(event) && event.key === ' ' && event.target instanceof HTMLElement && event.target.tagName === 'SUMMARY';

/**
 * Whether the key copies or selects by the web view itself: what it has selected of a document is copied by it, and in a
 * page both are done there. A page that was pressed gets the focus for it; without that ⌘C finds nothing selected, and
 * ⌘A would select the window's own page.
 */
const isWebViews = (event: KeyboardEvent, view: ViewerView, keymap: readonly KeyBinding[]): boolean => {
  const command = viewerBinding(event, keymap)?.command;

  if (command?.kind !== 'viewer' || isTextField(event.target)) {
    return false;
  }
  if (view.body.kind !== 'html') {
    return command.act === 'copy' && isPartSelected(view);
  }

  return (
    (command.act === 'copy' || command.act === 'select-all') &&
    ((!event.repeat && lendPageFocus()) || command.act === 'copy')
  );
};

// The viewer's own listeners ignore repeats, and Tab held still moves about in it.
const isViewerOpen = (state: CoreState): boolean => (state.snapshot?.viewer ?? null) !== null;

/**
 * The viewer's keys on the window while it is open and not `paused`. What had the focus under it loses it, so no key
 * acts on a panel's field or button, and takes it back as the viewer closes. In a list of the viewer the keys that
 * choose are the list's.
 *
 * Escape closes the bar that searches in the text, or hides the outline of a document, before it closes the viewer. In
 * the bar's field the chords that the native menu could have are the viewer's or nobody's; every other key is the
 * text's.
 *
 * A chord of the panels' keymap is always taken: left alone, the native menu would run it on the entries the viewer
 * covers. In a text field the keys of text editing stay the field's. Quit asks as it does over the panels, and a bare
 * key that scrolls is left to the browser, but for ← and → while they go through the folder, Enter to a tree or a link,
 * and Space to the words of details. A held key goes through the folder for as long as it is held, a step at a time;
 * any other runs once. A key taken stays taken until it is released (`useTakenKeys`).
 */
export const useViewerKeys = ({ paused }: { readonly paused: boolean }): void => {
  const store = useCoreStore();
  const open = useCore(isViewerOpen);

  const take = useTakenKeys(isViewerOpen);
  // Whether the core has yet to answer the step before.
  const steppingRef = useRef(false);

  useFocusReturn(open);

  // A layout effect: it runs before the kit's own effect that gives the viewer's body the focus.
  useLayoutEffect(() => {
    const focused = document.activeElement;

    if (open && focused instanceof HTMLElement && focused.closest('dialog') === null) {
      focused.blur();
    }
  }, [open]);

  useEffect(() => {
    if (!open || paused) {
      return;
    }

    const onKeyDown = (event: KeyboardEvent): void => {
      const snapshot = runnable(store.getState(), false);

      const shown = snapshot?.viewer ?? null;

      if (snapshot === null || shown === null) {
        return;
      }
      const panels = snapshot.keymap.find(({ chord }) => matches(event, chord))?.command;
      const takeIt = (): void => {
        event.preventDefault();
        take(event);
      };

      if (closesInside(event)) {
        takeIt();

        return;
      }
      // Left to the tree, the link or the details, which may have had it already, or to the web view; held, it does
      // nothing more, here or in a panel.
      if (
        isTreeKey(event, shown, snapshot.viewerKeymap) ||
        isLinkKey(event) ||
        isDetailsKey(event) ||
        isWebViews(event, shown, snapshot.viewerKeymap)
      ) {
        take(event);

        return;
      }
      if (!isViewerKey(event)) {
        if (panels !== undefined && panels.kind !== 'quit' && isMenuChordOverText(event)) {
          takeIt();
        }

        return;
      }

      const command = viewerBinding(event, snapshot.viewerKeymap)?.command;
      const arrow = command === undefined ? arrowStep(event, shown) : null;
      const own = arrow === null ? command : ({ act: arrow, kind: 'viewer' } as const);

      // Asked here, so the menu and the system get the chord no more.
      if (own === undefined && panels?.kind === 'quit') {
        takeIt();
        if (!event.repeat) {
          void send(store, () => askQuit());
        }

        return;
      }
      if (own === undefined && (panels === undefined || isScrollKey(event))) {
        return;
      }
      takeIt();

      if (isComposing(event) || own?.kind !== 'viewer') {
        return;
      }
      if (event.repeat && (!isStep(own.act) || steppingRef.current)) {
        return;
      }
      const deed = viewerDeed(own.act, shown, settingValue(store.getState(), WRAP) !== false);

      if (deed === null) {
        return;
      }
      if (!isStep(own.act)) {
        void send(store, deed);

        return;
      }
      steppingRef.current = true;
      void send(store, deed).finally(() => {
        steppingRef.current = false;
      });
    };

    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [open, paused, store, take]);
};
