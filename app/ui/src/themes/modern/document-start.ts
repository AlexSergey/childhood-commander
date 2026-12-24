import type { Block, Document, DocumentItem, Inline } from '../../ipc/bindings.generated';

/**
 * What one step draws at most: blocks, each item of a list and each row of a table one of them, parts of lines, and
 * UTF-16 units.
 */
const STEP = { blocks: 60, parts: 3_000, units: 100_000 };

/** The start of a document: `isWhole` once it is all of it. */
export type DocumentStart = Pick<Document, 'blocks' | 'frontMatter'> & { readonly isWhole: boolean };

/** What is left to be drawn; `isFull` once something did not fit, and then nothing after it does. */
type Room = { blocks: number; isFull: boolean; parts: number; units: number };

const take = (room: Room, what: 'blocks' | 'parts'): boolean => {
  if (room.isFull || room[what] <= 0) {
    room.isFull = true;

    return false;
  }
  room[what] -= 1;

  return true;
};

/** As much of `text` as there is room for, never half a character. */
const startOfText = (text: string, room: Room): string => {
  if (room.isFull) {
    return '';
  }
  if (text.length <= room.units) {
    room.units -= text.length;

    return text;
  }
  const end = (text.codePointAt(room.units - 1) ?? 0) > 0xff_ff ? room.units - 1 : room.units;

  room.isFull = true;

  return text.slice(0, Math.max(end, 0));
};

/** The start of `list`, by `start` of each; the list itself while each of it fits. */
const startOfList = <T>(list: T[], room: Room, what: 'blocks' | 'parts', start: (each: T, room: Room) => T): T[] => {
  const drawn: T[] = [];

  for (const each of list) {
    if (!take(room, what)) {
      break;
    }
    drawn.push(start(each, room));
  }

  return room.isFull ? drawn : list;
};

const startOfInline = (inline: Inline, room: Room): Inline => {
  switch (inline.kind) {
    case 'break':
    case 'footnote-ref':
    case 'image': {
      return inline;
    }
    case 'code':
    case 'text': {
      const text = startOfText(inline.text, room);

      return room.isFull ? { ...inline, text } : inline;
    }
    case 'link':
    case 'styled': {
      const inlines = startOfInlines(inline.inlines, room);

      return room.isFull ? { ...inline, inlines } : inline;
    }
  }
};

const startOfInlines = (inlines: Inline[], room: Room): Inline[] => startOfList(inlines, room, 'parts', startOfInline);

const startOfCells = (cells: Inline[][], room: Room): Inline[][] => startOfList(cells, room, 'parts', startOfInlines);

const startOfItem = (item: DocumentItem, room: Room): DocumentItem => {
  const blocks = startOfBlocks(item.blocks, room);

  return room.isFull ? { ...item, blocks } : item;
};

const startOfBlock = (block: Block, room: Room): Block => {
  switch (block.kind) {
    case 'code': {
      const text = startOfText(block.text, room);

      return room.isFull ? { ...block, text } : block;
    }
    case 'details': {
      const summary = startOfInlines(block.summary, room);
      const blocks = startOfBlocks(block.blocks, room);

      return room.isFull ? { ...block, blocks, summary } : block;
    }
    case 'footnote':
    case 'quote': {
      const blocks = startOfBlocks(block.blocks, room);

      return room.isFull ? { ...block, blocks } : block;
    }
    case 'heading':
    case 'paragraph': {
      const inlines = startOfInlines(block.inlines, room);

      return room.isFull ? { ...block, inlines } : block;
    }
    case 'list': {
      const items = startOfList(block.items, room, 'blocks', startOfItem);

      return room.isFull ? { ...block, items } : block;
    }
    case 'rule': {
      return block;
    }
    case 'table': {
      const head = startOfCells(block.head, room);
      const rows = startOfList(block.rows, room, 'blocks', startOfCells);

      return room.isFull ? { ...block, head, rows } : block;
    }
  }
};

const startOfBlocks = (blocks: Block[], room: Room): Block[] => startOfList(blocks, room, 'blocks', startOfBlock);

/**
 * As much of `document` as `steps` steps draw. A block that is drawn whole is the very block of the document, so that it
 * is not drawn again by the next step. It goes no deeper than the parser did.
 */
export const startOf = ({ blocks, frontMatter }: Document, steps: number): DocumentStart => {
  const room: Room = {
    blocks: STEP.blocks * steps,
    isFull: false,
    parts: STEP.parts * steps,
    units: STEP.units * steps,
  };
  const pairs = startOfList(frontMatter, room, 'parts', (pair) => pair);

  return { blocks: startOfBlocks(blocks, room), frontMatter: pairs, isWhole: !room.isFull };
};

const hasFootnote = (block: Block, label: string): boolean => {
  switch (block.kind) {
    case 'code':
    case 'heading':
    case 'paragraph':
    case 'rule':
    case 'table': {
      return false;
    }
    case 'details':
    case 'quote': {
      return footnotePlace(block.blocks, label) !== -1;
    }
    case 'footnote': {
      return block.label === label || footnotePlace(block.blocks, label) !== -1;
    }
    case 'list': {
      return block.items.some((item) => footnotePlace(item.blocks, label) !== -1);
    }
  }
};

/** The place, among the blocks at the top, of the one that has the footnote `label`; -1 when none has. */
export const footnotePlace = (blocks: readonly Block[], label: string): number =>
  blocks.findIndex((block) => hasFootnote(block, label));
