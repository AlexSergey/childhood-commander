import type { TreeKind, TreeRow, ViewerView } from '../../src/ipc/bindings.generated';

import { textBody, treeBody } from '../../src/test/fixtures';
import { text } from './browse';
import { viewOf } from './viewer';

/** A node of a tree, whatever is folded; `within` is the number of the one it is in. */
export type TreeNode = Omit<TreeRow, 'marked' | 'open' | 'parent'> & { readonly within: null | number };

type Json = boolean | null | number | readonly Json[] | string | { readonly [name: string]: Json };

const MARKUP = '<b onclick="alert(1)">bold</b>';

const THING: Json = {
  about: 'two\nlines',
  address: { city: 'Lisbon', parts: [38.72, -9.13], street: { name: 'Rua do Sol', number: 12 } },
  extra: {},
  founded: 1998,
  items: Array.from({ length: 2_000 }, (_, index) => ({
    id: index + 1,
    label: index === 1_500 ? 'the Needle is here' : `Ware ${String(index + 1)}`,
  })),
  name: 'Workshop',
  notes: [],
  open: true,
  owner: null,
  slogan: MARKUP,
  tags: ['wood', 'glass', 'iron'],
};

const kindOf = (value: Json): TreeKind => {
  if (value === null) {
    return 'null';
  }
  if (typeof value === 'object') {
    return Array.isArray(value) ? 'array' : 'object';
  }

  return typeof value === 'boolean' ? 'flag' : typeof value === 'number' ? 'number' : 'text';
};

/** The nodes of `root` in the order of the text. */
const nodesOf = (root: Json): readonly TreeNode[] => {
  const nodes: TreeNode[] = [];
  const add = (
    value: Json,
    name: null | string,
    within: null | number,
    depth: number,
    at: number,
    of: number,
  ): void => {
    const node = nodes.length;
    const kind = kindOf(value);
    const members = typeof value === 'object' && value !== null ? Object.entries(value) : [];
    const written = typeof value === 'object' && value !== null ? '' : String(value);

    nodes.push({ at, children: members.length, depth, kind, name, node, of, value: written, within });
    members.forEach(([each, member], index) => {
      add(member, each, node, depth + 1, index + 1, members.length);
    });
  };

  add(root, null, null, 0, 1, 1);

  return nodes;
};

export const THING_NODES: readonly TreeNode[] = nodesOf(THING);

/** 60 lists, each in the one before it, with a text in the last. */
export const DEEP_NODES: readonly TreeNode[] = nodesOf(
  Array.from({ length: 60 }).reduce<Json>((within) => [within], 'the deepest'),
);

/** `thing.json` as a tree; `treeing` of the mock makes its rows. */
export const thingTree: ViewerView = viewOf({
  body: treeBody(),
  mode: 'tree',
  modes: ['tree', 'text', 'hex', 'info'],
  name: 'thing.json',
});

/** A file with a tree's name that is not valid: its text, and where it stops being so. */
export const noTree: ViewerView = viewOf({
  body: textBody({
    rows: [
      { end: 2, line: 1, marks: [], offset: 0, start: null, text: '{' },
      { end: 10, line: 2, marks: [], offset: 2, start: null, text: '  "a": 1,' },
      { end: 12, line: 3, marks: [], offset: 11, start: null, text: '}' },
    ],
    size: 12,
  }),
  mode: 'text',
  modes: ['text', 'hex', 'info'],
  name: 'thing.json',
  notes: [text('core.viewer.note.not-json', { line: { kind: 'count', value: 3 } })],
});

const xmlNode = (
  node: number,
  kind: TreeKind,
  name: null | string,
  value: string,
  over: Partial<TreeNode> = {},
): TreeNode => ({ at: 1, children: 0, depth: 1, kind, name, node, of: 5, value, within: 0, ...over });

/** A feed of XML: an element of a root with its attribute, a comment and two entries, the first with a text. */
export const FEED_NODES: readonly TreeNode[] = [
  xmlNode(0, 'element', 'feed', '', { children: 5, depth: 0, of: 1, within: null }),
  xmlNode(1, 'attribute', 'lang', 'en'),
  xmlNode(2, 'comment', null, 'the news of the week', { at: 2 }),
  xmlNode(3, 'element', 'a:entry', '', { at: 3, children: 2 }),
  xmlNode(4, 'attribute', 'id', '7', { depth: 2, of: 2, within: 3 }),
  xmlNode(5, 'text', null, 'Ships & <harbours>', { at: 2, depth: 2, of: 2, within: 3 }),
  xmlNode(6, 'element', 'br', '', { at: 4 }),
  // As the core sends an indented text of several lines: without the white space at its ends.
  xmlNode(7, 'text', null, 'Sailed at dawn.\n    Back by night.', { at: 5 }),
];

/** `thing.xml` as a tree. */
export const feedTree: ViewerView = viewOf({
  body: treeBody(),
  mode: 'tree',
  modes: ['tree', 'text', 'hex', 'info'],
  name: 'thing.xml',
});
