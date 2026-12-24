import { useCallback, useMemo } from 'react';

import type { CopyWhat, TreeKind, TreeRow, ViewerView } from '../ipc/bindings.generated';
import type { AskNumbers } from './ask-numbers';
import type { TreeModel, TreeRowModel } from './models';

import { send } from '../state/connect';
import { createHeldTree, type HeldTree } from './held-tree';
import { shownText } from './shown-text';
import { useHeldRows } from './use-held-rows';
import { useCoreStore } from './use-send';
import { askStep, showRowsOf } from './viewer-step';

/** The value of a row as it is drawn: the kinds are told apart by more than a colour. */
const valueOf = ({ children, kind, open, value }: TreeRow): string => {
  const count = children === 0 ? '' : String(children);

  switch (kind) {
    case 'array': {
      return open ? '' : `[${count}]`;
    }
    case 'attribute':
    case 'text': {
      return `"${shownText(value)}"`;
    }
    case 'comment': {
      return `<!-- ${shownText(value)} -->`;
    }
    case 'element': {
      return open || count === '' ? '' : `(${count})`;
    }
    case 'flag':
    case 'null':
    case 'number': {
      return shownText(value);
    }
    case 'object': {
      return open ? '' : `{${count}}`;
    }
  }
};

/** The name of a row as it is drawn: an element's is told from any other by its brackets. */
const nameOf = ({ kind, name }: TreeRow): null | string => {
  if (name === null) {
    return null;
  }

  return kind === 'element' ? `<${shownText(name)}>` : shownText(name);
};

const JOINTS: Partial<Record<TreeKind, string>> = { attribute: '=', element: ' ' };

/**
 * The tree shown, `null` while there is none, where a search in it begins, and what is copied of it. The rows about the
 * view are held, the others asked for as they are seen. The cursor and the place are kept while the file is the same
 * one, whatever its mode. `numbers` are those of the file's requests. The keys are taken wherever the focus is in the
 * viewer, but not while it is `paused`.
 */
export const useTree = (
  view: null | ViewerView,
  paused: boolean,
  numbers: AskNumbers,
): Pick<HeldTree, 'beginFind' | 'endWait'> & {
  /** The node with the cursor. */
  readonly chosen: () => CopyWhat | null;
  readonly model: null | Omit<TreeModel, 'all' | 'label' | 'said'>;
} => {
  const store = useCoreStore();
  const viewer = view?.viewer ?? null;
  const body = view?.body.kind === 'tree' ? view.body : null;
  const { held: tree, shown } = useHeldRows(
    () =>
      createHeldTree(
        {
          fold: async (node, open, asked) =>
            viewer !== null && (await send(store, () => askStep({ asked, kind: 'fold', node, open, viewer }))) === null,
          show: showRowsOf(store, viewer),
        },
        numbers,
      ),
    numbers,
    body,
    view?.find ?? null,
    paused,
  );

  const chosen = useCallback((): CopyWhat | null => {
    const node = tree.cursorInFile();

    return node === null ? null : { kind: 'node', node };
  }, [tree]);
  const model = useMemo((): ReturnType<typeof useTree>['model'] => {
    if (shown === null) {
      return null;
    }

    return {
      cursor: shown.cursor?.at ?? 0,
      moves: shown.moves,
      point: tree.point,
      rowAt: (place): null | TreeRowModel => {
        const row = shown.rows.get(place);

        if (row === undefined) {
          return null;
        }
        const { at, children, depth, kind, marked, node, of, open } = row;
        const toggle = (): void => {
          tree.toggle(row, place);
        };

        return {
          at,
          children,
          depth,
          joint: JOINTS[kind] ?? ': ',
          kind,
          marked,
          name: nameOf(row),
          node,
          of,
          open,
          toggle: children === 0 ? null : toggle,
          value: valueOf(row),
        };
      },
      showRows: tree.showRows,
      top: shown.top,
      total: shown.body.total,
    };
  }, [shown, tree]);

  return { beginFind: tree.beginFind, chosen, endWait: tree.endWait, model: body === null ? null : model };
};
