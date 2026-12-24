import { describe, expect, it } from 'vitest';

import type { Block, Document } from '../../ipc/bindings.generated';

import { footnotePlace, startOf } from './document-start';

const paragraph = (text: string): Block => ({ inlines: [{ kind: 'text', text }], kind: 'paragraph' });

const documentOf = (blocks: Block[], frontMatter: Document['frontMatter'] = []): Document => ({
  blocks,
  cut: false,
  frontMatter,
  outline: [],
});

const textOf = (block: Block | undefined): string => (block?.kind === 'code' ? block.text : '');

describe('the start of a document', () => {
  describe('negative cases', () => {
    it('never ends with half a character', () => {
      const code: Block = { kind: 'code', language: null, text: `${'a'.repeat(99_999)}😀b` };

      const start = startOf(documentOf([code]), 1);

      expect(textOf(start.blocks[0])).toBe('a'.repeat(99_999));
      expect(start.isWhole).toBe(false);
    });

    it('nothing comes after what did not fit', () => {
      const code: Block = { kind: 'code', language: null, text: 'a'.repeat(100_001) };

      expect(startOf(documentOf([code, paragraph('after')]), 1).blocks).toHaveLength(1);
    });

    it('items within items are counted, however deep they are', () => {
      let block: Block = paragraph('deep');
      for (let depth = 0; depth < 60; depth += 1) {
        block = { items: [{ blocks: [block], task: null }], kind: 'list', start: null };
      }

      const start = startOf(documentOf([block]), 1);

      expect(start.isWhole).toBe(false);
      expect(JSON.stringify(start.blocks)).not.toContain('deep');
      expect(JSON.stringify(startOf(documentOf([block]), 3).blocks)).toContain('deep');
    });

    it('a footnote that is nowhere has no place', () => {
      expect(footnotePlace([paragraph('1')], '1')).toBe(-1);
    });
  });

  describe('positive cases', () => {
    it('a document that fits is whole and the very same', () => {
      const document = documentOf(
        Array.from({ length: 60 }, () => paragraph('a')),
        [['title', 'A']],
      );

      const start = startOf(document, 1);

      expect(start.isWhole).toBe(true);
      expect([start.blocks, start.frontMatter]).toEqual([document.blocks, document.frontMatter]);
      expect(start.blocks).toBe(document.blocks);
    });

    it('a block drawn whole is the same one in the next step', () => {
      const document = documentOf(Array.from({ length: 100 }, (_, at) => paragraph(String(at))));

      const [one, two] = [startOf(document, 1), startOf(document, 2)];

      expect([one.blocks.length, two.blocks.length]).toEqual([60, 100]);
      expect(one.blocks.every((block, at) => block === two.blocks[at])).toBe(true);
    });

    it('a long table keeps its head and its first rows', () => {
      const table: Block = {
        align: [],
        head: [[{ kind: 'text', text: 'Name' }]],
        kind: 'table',
        rows: Array.from({ length: 500 }, (_, at) => [[{ kind: 'text', text: String(at) }]]),
      };

      const [start] = startOf(documentOf([table]), 1).blocks;

      expect(start).toEqual({ ...table, rows: table.rows.slice(0, 59) });
    });

    it('a footnote is found inside other blocks', () => {
      const note: Block = { blocks: [paragraph('said')], kind: 'footnote', label: 'n' };
      const list: Block = { items: [{ blocks: [note], task: null }], kind: 'list', start: null };

      expect(footnotePlace([paragraph('a'), { blocks: [list], kind: 'quote' }], 'n')).toBe(1);
    });
  });
});
