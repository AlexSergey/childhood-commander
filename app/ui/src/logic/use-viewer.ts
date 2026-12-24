import { useCallback, useRef } from 'react';

import type { ViewerMode, ViewerRequest, ViewerView } from '../ipc/bindings.generated';
import type {
  DocumentModel,
  HexRowsModel,
  PictureModel,
  TableModel,
  TextFootModel,
  TextRowsModel,
  TreeModel,
  ViewerBodyModel,
  ViewerModel,
  ViewerTabModel,
} from './models';

import { useI18n } from '../i18n';
import { viewer } from '../ipc';
import { send as sendTo } from '../state/connect';
import { useCore } from '../state/store';
import { useDocument } from './use-document';
import { useFind } from './use-find';
import { useNextPicture } from './use-next-picture';
import { usePicture } from './use-picture';
import { useSelectedBytes, useSelectedRows, useSelection } from './use-selection';
import { useCoreStore, useSend } from './use-send';
import { useSettingValue } from './use-setting-value';
import { endSlideshow, useSlideshow } from './use-slideshow';
import { useTable } from './use-table';
import { useTextFoot } from './use-text-foot';
import { useTextRows } from './use-text-rows';
import { useTree } from './use-tree';
import { WRAP } from './viewer-command';

/** What is drawn of the mode shown, each `null` while another one is. */
export type Drawn = {
  readonly document: null | Omit<DocumentModel, 'name'>;
  readonly hex: null | Omit<HexRowsModel, 'label'>;
  /** Whether it is the quick view's. */
  readonly quick: boolean;
  /** Opens the Quick Look panel; `null` where none is opened. */
  readonly quickLook: (() => void) | null;
  readonly rows: null | Omit<TextRowsModel, 'label'>;
  readonly table: null | Omit<TableModel, 'label'>;
  readonly tree: null | Omit<TreeModel, 'label'>;
};

type Words = Pick<ReturnType<typeof useI18n>, 't' | 'tText'>;

/** The body of `view` as a kit draws it: `opening` until what its mode shows is there. */
export const bodyOf = (
  { body, name }: ViewerView,
  picture: Omit<PictureModel, 'address' | 'label'>,
  { document, hex, quick, quickLook, rows, table, tree }: Drawn,
  { t, tText }: Words,
): ViewerBodyModel => {
  switch (body.kind) {
    case 'failed': {
      return { kind: 'failed', reason: tText(body.reason) };
    }
    case 'hex': {
      return hex === null ? { kind: 'opening' } : { kind: 'hex', rows: { ...hex, label: name } };
    }
    case 'html': {
      return { kind: 'html', page: { address: body.address, quick, title: name } };
    }
    case 'image': {
      const label = t('ui.viewer.picture', { name: { kind: 'text', value: name } });

      return { kind: 'image', picture: { ...picture, address: body.address, label } };
    }
    case 'info': {
      return { kind: 'info', preview: body.preview, quickLook: body.quickLook ? quickLook : null };
    }
    case 'markdown': {
      return document === null ? { kind: 'opening' } : { document: { ...document, name }, kind: 'markdown' };
    }
    case 'opening': {
      return { kind: 'opening' };
    }
    case 'table': {
      const label = t('ui.viewer.table', { name: { kind: 'text', value: name } });

      return table === null ? { kind: 'opening' } : { kind: 'table', table: { ...table, label } };
    }
    case 'text': {
      return rows === null ? { kind: 'opening' } : { kind: 'text', rows: { ...rows, label: name } };
    }
    case 'tree': {
      const label = t('ui.viewer.tree', { name: { kind: 'text', value: name } });

      return tree === null ? { kind: 'opening' } : { kind: 'tree', tree: { ...tree, label } };
    }
  }
};

// The bodies with a line that says what came of an act.
const SAYING: ReadonlySet<ViewerView['body']['kind']> = new Set(['hex', 'markdown', 'table', 'text', 'tree']);

/** `said` where the body of `view` does not say it itself. */
const saidBeside = ({ body }: ViewerView, said: null | string): null | string => (SAYING.has(body.kind) ? null : said);

/** The modes of the file as tabs; `choose` is told one that is not shown. */
export const tabsOf = (
  { mode: shown, modes }: ViewerView,
  tText: Words['tText'],
  choose: (mode: ViewerMode) => void,
): readonly ViewerTabModel[] =>
  modes.map((mode) => ({
    label: tText({ args: {}, key: `core.viewer.mode.${mode}` }),
    mode,
    select: (): void => {
      if (mode !== shown) {
        choose(mode);
      }
    },
    selected: mode === shown,
  }));

/** Back to the file whose link led to the one shown, if one did. */
const backOf = (
  { canGoBack, viewer: shown }: ViewerView,
  ask: (request: ViewerRequest) => void,
): (() => void) | null =>
  canGoBack
    ? (): void => {
        ask({ kind: 'back', viewer: shown });
      }
    : null;

/** Follows a link of the document shown, one at a time: a press before the core has answered the last one is none. */
const useFollow = (view: null | ViewerView): ((link: number) => void) => {
  const store = useCoreStore();
  const isFollowingRef = useRef(false);
  const shown = view?.viewer ?? null;

  return useCallback(
    (link) => {
      if (shown === null || isFollowingRef.current) {
        return;
      }
      isFollowingRef.current = true;
      void sendTo(store, () => viewer({ kind: 'follow', link, viewer: shown })).finally(() => {
        isFollowingRef.current = false;
      });
    },
    [shown, store],
  );
};

/** The open viewer in the user's words; `null` while it is closed. `paused` while a sheet is over it. */
export const useViewer = ({ paused }: { readonly paused: boolean }): null | ViewerModel => {
  const view = useCore((state) => state.snapshot?.viewer ?? null);
  const { t, tText } = useI18n();
  const send = useSend();
  const keepZoom = useSettingValue('core.viewer.keep-zoom') === true;
  const image = view?.body.kind === 'image' ? view.body : null;
  const { drawn, ...picture } = usePicture(
    view === null ? null : { address: image?.address ?? null, viewer: view.viewer },
    keepZoom,
    true,
  );

  const text = useTextRows(view, paused);
  const table = useTable(view, paused, text.numbers);
  const tree = useTree(view, paused, text.numbers);
  // The one with a cursor that is shown, if one is.
  const chosenIn = view?.body.kind === 'tree' ? tree : table;
  const { drawnNow, hex: drawnHex, rows: drawnRows } = text;
  const { beginFind, endWait } = view?.body.kind === 'table' || view?.body.kind === 'tree' ? chosenIn : text;
  const page = useDocument(view, true);
  const follow = useFollow(view);
  const { all, hexPointer, hexSelection, pointer, press, selection } = useSelection(view, paused, {
    chosen: chosenIn.chosen,
    endWait,
    moves: chosenIn.model?.moves ?? 0,
    rows: drawnNow,
  });
  const selectedRows = useSelectedRows(drawnRows?.rows ?? null, selection);
  const selectedBytes = useSelectedBytes(drawnHex?.rows ?? null, hexSelection);
  const find = useFind(view, beginFind, text.awaitGoTo);
  const foot: null | TextFootModel = useTextFoot(view, () => {
    endWait(false);
  });
  const wrapped = useSettingValue(WRAP) !== false;
  const rows =
    drawnRows === null || selectedRows === null || foot === null
      ? null
      : { ...drawnRows, foot, pointer, rows: selectedRows, wrapped };

  const words = view?.said ?? null;
  const said = words === null ? null : tText(words);
  const pane = hexSelection !== null && 'pane' in hexSelection ? hexSelection.pane : 'bytes';
  const hex =
    drawnHex === null || selectedBytes === null
      ? null
      : { ...drawnHex, pane, pointer: hexPointer, rows: selectedBytes, said };

  // A picture that cannot be shown has its time too: why is read as well.
  const ready = view !== null && (image === null ? view.body.kind !== 'opening' : drawn || picture.failed);

  // Only then: a slow disk reads the picture shown before the one after it.
  useNextPicture(ready ? (image?.next ?? null) : null, view !== null);
  const slideshow = useSlideshow({ paused, ready });

  if (view === null) {
    return null;
  }

  const ask = (request: ViewerRequest): void => {
    send(() => viewer(request));
  };

  return {
    back: backOf(view, ask),
    body: bodyOf(
      view,
      picture,
      {
        document: page === null ? null : { ...page, all, follow, press, said },
        hex,
        quick: false,
        quickLook: (): void => {
          ask({ kind: 'quick-look', viewer: view.viewer });
        },
        rows,
        table: table.model === null ? null : { ...table.model, all, said },
        tree: tree.model === null ? null : { ...tree.model, all, said },
      },
      { t, tText },
    ),
    close: (): void => {
      ask({ kind: 'close' });
    },
    facts: view.facts.map((fact) => ({ label: tText(fact.label), value: tText(fact.value) })),
    find,
    name: view.name,
    notes: view.notes.map(tText),
    place:
      view.browse === null
        ? null
        : {
            at: t('ui.viewer.at', {
              at: { kind: 'count', value: view.browse.at },
              of: { kind: 'count', value: view.browse.of },
            }),
            marked: view.browse.marked ? t('ui.viewer.marked') : null,
          },
    quick: false,
    said: saidBeside(view, said),
    slideshow: slideshow.running ? { stop: endSlideshow } : null,
    tabs: tabsOf(view, tText, (mode) => {
      endSlideshow();
      ask({ kind: 'set-mode', mode, viewer: view.viewer });
    }),
    viewer: view.viewer,
  };
};
