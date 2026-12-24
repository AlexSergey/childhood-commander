import { useCallback, useEffect, useEffectEvent, useMemo, useState } from 'react';

import type { Block, Document, ViewerView } from '../ipc/bindings.generated';
import type { DocumentModel, DocumentPlace } from './models';

import { createDocumentColours } from './document-colours';
import { onOutline, type OutlineAct } from './outline-acts';

/** The document shown last, of which each view brings a copy: the first is kept, so that nothing is drawn again. */
type Kept = { readonly document: Document | null; readonly key: null | string };

const createPlace = (): DocumentPlace => {
  let place = { drawn: 0, top: 0 };

  return {
    keep: (now): void => {
      place = now;
    },
    now: () => place,
  };
};

/** The places in the file shown and in those a way leads back to, each by the number the file was opened under. */
type Places = {
  readonly of: ReadonlyMap<number, DocumentPlace>;
  readonly shown: DocumentPlace;
  readonly viewer: null | number;
};

/**
 * The places once `view` is shown: a file gone back to has the one it was left at. The numbers only grow, so the files
 * on the way back are those before it; without a way the others are forgotten.
 */
const placesIn = (view: null | ViewerView, before: ReadonlyMap<number, DocumentPlace>): Places => {
  if (view === null) {
    return { of: new Map(), shown: createPlace(), viewer: null };
  }
  const { canGoBack, origin, viewer } = view;
  const shown = before.get(origin) ?? createPlace();
  const onTheWay = [...before].filter(([file]) => canGoBack && file < origin);

  return { of: new Map([...onTheWay, [origin, shown]]), shown, viewer };
};

const hasHeading = (block: Block, anchor: string): boolean => {
  switch (block.kind) {
    case 'code':
    case 'paragraph':
    case 'rule':
    case 'table': {
      return false;
    }
    case 'details':
    case 'footnote':
    case 'quote': {
      return headingPlace(block.blocks, anchor) !== -1;
    }
    case 'heading': {
      return block.anchor === anchor;
    }
    case 'list': {
      return block.items.some((item) => headingPlace(item.blocks, anchor) !== -1);
    }
  }
};

/** The place, among the blocks at the top, of the one that has the heading `anchor`; -1 when none has. */
const headingPlace = (blocks: readonly Block[], anchor: string): number =>
  blocks.findIndex((block) => hasHeading(block, anchor));

/** The wish to go to `block`, which is taken up once. */
const createTarget = (block: number): NonNullable<DocumentModel['target']> => {
  let isLeft = true;

  return {
    block,
    take: (): boolean => {
      const was = isLeft;

      isLeft = false;

      return was;
    },
  };
};

/**
 * What the window keeps of the document shown: the place in it, which holds while the file is open or a way leads back
 * to it, whatever is shown meanwhile, its outline while it is open, the heading that was gone to and the colours of its
 * code. `null` for another mode. `takesActs`: whether the keys and the palette reach its outline.
 */
export const useDocument = (
  view: null | ViewerView,
  takesActs: boolean,
): null | Omit<DocumentModel, 'all' | 'follow' | 'name' | 'press' | 'said'> => {
  const viewer = view?.viewer ?? null;
  const body = view?.body.kind === 'markdown' ? view.body : null;
  const key = view === null || body === null ? null : [view.viewer, body.read].join(' ');
  const [kept, setKept] = useState<Kept>({ document: null, key: null });
  const [places, setPlaces] = useState(() => placesIn(view, new Map()));
  const [isOpen, setIsOpen] = useState(false);
  const [target, setTarget] = useState<DocumentModel['target']>(null);
  const [colours] = useState(createDocumentColours);

  if (body !== null && kept.key !== key) {
    setKept({ document: body.document, key });
    setTarget(null);
  }
  // The document of a closed viewer may be large: it is let go.
  if (view === null && kept.document !== null) {
    setKept({ document: null, key: null });
  }
  if (places.viewer !== viewer) {
    setPlaces(placesIn(view, places.of));
    setIsOpen(false);
  }
  const document = body === null || kept.key !== key ? null : kept.document;
  const headings = document?.outline ?? null;
  const items = useMemo(
    () =>
      headings?.map(({ block, level, text }) => ({
        go: (): void => {
          setTarget(createTarget(block));
          setIsOpen(false);
        },
        level,
        text,
      })) ?? [],
    [headings],
  );
  const blocks = document?.blocks ?? null;
  const goTo = useCallback(
    (anchor: string): void => {
      const block = blocks === null || anchor === '' ? 0 : headingPlace(blocks, anchor);

      if (block !== -1) {
        setTarget(createTarget(block));
      }
    },
    [blocks],
  );
  const run = useEffectEvent((act: OutlineAct): boolean => {
    // Open in another mode it is not seen, and is there again with the document.
    if (items.length === 0 || (act === 'hide' && !isOpen)) {
      return false;
    }
    setIsOpen(act === 'turn' && !isOpen);

    return true;
  });

  useEffect(() => (takesActs ? onOutline((act) => run(act)) : undefined), [takesActs]);
  // What is parsed is of the blocks drawn: none once they are gone.
  useEffect(() => (document === null ? undefined : colours.rest), [colours, document]);

  return document === null
    ? null
    : { colours, document, goTo, outline: isOpen ? items : null, place: places.shown, target };
};
