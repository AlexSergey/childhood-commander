import type { PanelId, ViewerRequest } from '../ipc/bindings.generated';
import type { HexPointerModel, TextPointerModel, ViewerModel } from './models';

import { useI18n } from '../i18n';
import { viewer } from '../ipc';
import { useCore } from '../state/store';
import { useDocument } from './use-document';
import { useKeptOut } from './use-kept-out';
import { usePicture } from './use-picture';
import { useSelectedBytes, useSelectedRows } from './use-selection';
import { useSend } from './use-send';
import { useSettingValue } from './use-setting-value';
import { useTable } from './use-table';
import { useTextFoot } from './use-text-foot';
import { useTextRows } from './use-text-rows';
import { useTree } from './use-tree';
import { bodyOf, tabsOf } from './use-viewer';
import { WRAP } from './viewer-command';

const NOTHING = (): void => undefined;

// Nothing is selected in the quick view: a copy is a key, and its keys are the panels'.
const POINTER: TextPointerModel = { onDrag: NOTHING, onPress: NOTHING };
const HEX_POINTER: HexPointerModel = { onDrag: NOTHING, onPress: NOTHING };

/**
 * The quick view drawn over `panel`, in the user's words; `null` while it is off or follows that panel. It is looked at
 * and used by the mouse alone: nothing of it takes a key or the focus, none of its links is followed.
 */
export const useQuickView = (panel: PanelId): null | ViewerModel => {
  const quickView = useCore((state) => state.snapshot?.quickView ?? null);
  const view = quickView?.panel === panel ? null : quickView;
  const { t, tText } = useI18n();
  const send = useSend();
  const keepZoom = useSettingValue('core.viewer.keep-zoom') === true;
  const image = view?.body.kind === 'image' ? view.body : null;
  const picture = usePicture(
    view === null ? null : { address: image?.address ?? null, viewer: view.viewer },
    keepZoom,
    false,
  );
  const text = useTextRows(view, true);
  const table = useTable(view, true, text.numbers);
  const tree = useTree(view, true, text.numbers);
  const page = useDocument(view, false);
  const rows = useSelectedRows(text.rows?.rows ?? null, null);
  const bytes = useSelectedBytes(text.hex?.rows ?? null, null);
  const foot = useTextFoot(view, () => {
    text.endWait(false);
  });
  const wrapped = useSettingValue(WRAP) !== false;

  useKeptOut(view !== null);

  if (view === null) {
    return null;
  }

  const ask = (request: ViewerRequest): void => {
    send(() => viewer(request));
  };

  return {
    back: null,
    body: bodyOf(
      view,
      picture,
      {
        document: page === null ? null : { ...page, all: false, follow: null, goTo: null, press: NOTHING, said: null },
        hex:
          text.hex === null || bytes === null
            ? null
            : { ...text.hex, pane: 'bytes', pointer: HEX_POINTER, rows: bytes, said: null },
        quick: true,
        quickLook: null,
        rows:
          text.rows === null || rows === null || foot === null
            ? null
            : {
                ...text.rows,
                foot: { ...foot, encoding: { ...foot.encoding, choose: null } },
                pointer: POINTER,
                rows,
                wrapped,
              },
        table: table.model === null ? null : { ...table.model, all: false, said: null },
        tree: tree.model === null ? null : { ...tree.model, all: false, said: null },
      },
      { t, tText },
    ),
    close: (): void => {
      ask({ kind: 'toggle-quick-view' });
    },
    facts: view.facts.map((fact) => ({ label: tText(fact.label), value: tText(fact.value) })),
    find: null,
    name: view.name,
    notes: view.notes.map(tText),
    place: null,
    quick: true,
    said: null,
    slideshow: null,
    tabs: tabsOf(view, tText, (mode) => {
      ask({ kind: 'set-mode', mode, viewer: view.viewer });
    }),
    viewer: view.viewer,
  };
};
