import type { ViewerAct, ViewerMode, ViewerRequest, ViewerView } from '../ipc/bindings.generated';

import { viewer as ask, updateSetting } from '../ipc';
import { askFind, type FindAct } from './find-acts';
import { askOutline } from './outline-acts';
import { askSelection, type SelectionAct } from './selection-acts';
import { focusEncodings } from './text-encodings';
import { actOnPicture, type PictureAct } from './use-picture';
import { endSlideshow, toggleSlideshow } from './use-slideshow';
import { askStep } from './viewer-step';

type FindKey = 'find' | 'find-next' | 'find-previous' | 'go-to';

type WindowAct = 'encoding' | 'outline' | 'slideshow' | 'wrap' | FindKey | SelectionAct;

/** The setting that a line wider than the viewer goes on below. */
export const WRAP = 'core.viewer.wrap';

// The modes that show a file as it is meant to look: those the core lists before `text`.
const RENDERED: ReadonlySet<ViewerMode> = new Set(['html', 'image', 'markdown', 'table', 'tree']);

// How a picture is drawn is the window's own: the core is asked nothing.
const PICTURE_ACTS: ReadonlySet<ViewerAct> = new Set<PictureAct>([
  'actual-size',
  'fit',
  'rotate-left',
  'rotate-right',
  'zoom-in',
  'zoom-out',
]);

// So are the wrap, the list of the encodings, the bar that searches or goes to a place, the selection, the
// outline and a slideshow.
const WINDOW_ACTS: ReadonlySet<ViewerAct> = new Set<WindowAct>([
  'copy',
  'encoding',
  'find',
  'find-next',
  'find-previous',
  'go-to',
  'outline',
  'select-all',
  'slideshow',
  'wrap',
]);

const FIND_ACTS: Readonly<Record<FindKey, FindAct>> = {
  find: 'open',
  'find-next': 'next',
  'find-previous': 'previous',
  'go-to': 'go-to',
};

const isPictureAct = (act: ViewerAct): act is PictureAct => PICTURE_ACTS.has(act);
const isWindowAct = (act: ViewerAct): act is WindowAct => WINDOW_ACTS.has(act);

/** The request an act of the viewer makes, or `null` when it asks the core for nothing on what is shown. */
export const viewerCommand = (act: ViewerAct, view: ViewerView): null | ViewerRequest => {
  const { browse, mode: shown, modes, viewer } = view;

  if (isPictureAct(act) || isWindowAct(act)) {
    return null;
  }

  if (act === 'close') {
    return { kind: 'close' };
  }
  if (act === 'reload') {
    return { kind: 'reload', viewer };
  }
  if (act === 'back') {
    return view.canGoBack ? { kind: 'back', viewer } : null;
  }
  if (act === 'next' || act === 'previous') {
    return browse === null ? null : { kind: 'browse', step: act, viewer };
  }
  if (act === 'mark') {
    return browse === null ? null : { kind: 'mark', viewer };
  }
  if (act === 'quick-look') {
    return { kind: 'quick-look', viewer };
  }
  const mode = act === 'rendered' ? modes.find((candidate) => RENDERED.has(candidate)) : act;

  return mode === undefined || mode === shown || !modes.includes(mode) ? null : { kind: 'set-mode', mode, viewer };
};

/** Whether what is shown has places that are typed: lines or offsets. */
const hasPlaces = ({ kind }: ViewerView['body']): boolean => kind === 'text' || kind === 'hex';

/** Whether what is shown is searched in and copied from: rows, or a document, which is searched as its text. */
const hasWords = (body: ViewerView['body']): boolean =>
  body.kind === 'table' || body.kind === 'tree' || body.kind === 'markdown' || hasPlaces(body);

/** Whether what is shown is searched in: a page is too, as its text; what is selected in it is the web view's own. */
const isSearched = (body: ViewerView['body']): boolean => body.kind === 'html' || hasWords(body);

const when = <T>(is: boolean, deed: T): null | T => (is ? deed : null);

/** What the window does itself for an act that is no picture's; `null` when nothing. */
const windowDeed = (
  act: WindowAct,
  { body, browse }: ViewerView,
  wraps: boolean,
): (() => Promise<void> | void) | null => {
  switch (act) {
    case 'copy':
    case 'select-all': {
      return when(hasWords(body), () => {
        askSelection(act);
      });
    }
    case 'encoding': {
      return when(body.kind === 'text', focusEncodings);
    }
    case 'find':
    case 'find-next':
    case 'find-previous':
    case 'go-to': {
      return when((act === 'go-to' ? hasPlaces : isSearched)(body), () => {
        askFind(FIND_ACTS[act]);
      });
    }
    case 'outline': {
      return when(body.kind === 'markdown', () => {
        askOutline('turn');
      });
    }
    case 'slideshow': {
      return when(browse !== null, toggleSlideshow);
    }
    case 'wrap': {
      return when(body.kind === 'text', () => updateSetting({ key: WRAP, value: !wraps }));
    }
  }
};

/** What the window does itself for an act, or what it asks the core for; `null` when nothing. */
const deedOf = (act: ViewerAct, view: ViewerView, wraps: boolean): (() => Promise<void> | void) | null => {
  if (isPictureAct(act)) {
    return view.body.kind === 'image'
      ? (): void => {
          actOnPicture(act);
        }
      : null;
  }
  if (isWindowAct(act)) {
    return windowDeed(act, view, wraps);
  }
  const request = viewerCommand(act, view);

  if (request === null) {
    return null;
  }

  return (): Promise<void> => (request.kind === 'browse' ? askStep(request) : ask(request));
};

/**
 * What an act of the viewer does on what is shown: `null` when nothing. Any but a mark ends a slideshow. `wraps` is
 * whether long lines go on below now.
 */
export const viewerDeed = (act: ViewerAct, view: ViewerView, wraps: boolean): (() => Promise<void>) | null => {
  const deed = deedOf(act, view, wraps);

  return deed === null
    ? null
    : async (): Promise<void> => {
        if (act !== 'mark' && act !== 'slideshow') {
          endSlideshow();
        }
        await deed();
      };
};
