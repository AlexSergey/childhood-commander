import type { Block, DocumentItem, Inline, ViewerView } from '../../src/ipc/bindings.generated';

import { markdownView } from '../../src/test/fixtures';
import { text } from './browse';

const said = (words: string): Inline => ({ kind: 'text', text: words });
const styled = (style: Extract<Inline, { readonly kind: 'styled' }>['style'], words: string): Inline => ({
  inlines: [said(words)],
  kind: 'styled',
  style,
});
const paragraph = (...inlines: readonly Inline[]): Block => ({ inlines: [...inlines], kind: 'paragraph' });
const heading = (words: string, level: number): Block => ({
  anchor: words.toLowerCase(),
  inlines: [said(words)],
  kind: 'heading',
  level,
});
const item = (words: string, task: boolean | null = null, ...blocks: readonly Block[]): DocumentItem => ({
  blocks: [paragraph(said(words)), ...blocks],
  task,
});

// Two hills under a sun: the web view of the tests has no `view://`, which only the app serves.
const PICTURE = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="420" height="120"><rect width="420" height="120" fill="#87b5d9"/>' +
    '<circle cx="330" cy="36" r="20" fill="#f4d35e"/><path d="M0 120L120 40L230 120z" fill="#4f7d4b"/>' +
    '<path d="M140 120L280 60L420 120z" fill="#6a9b5e"/></svg>',
)}`;

const CODE = `// The length of the way, in steps.
fn steps(way: &[Leg]) -> u64 {
    way.iter().map(|leg| leg.steps).sum()
}`;

const shown = (blocks: readonly Block[], over: Parameters<typeof markdownView>[1] = {}): ViewerView => ({
  ...markdownView(blocks, over),
  name: 'notes.txt',
});

const outlineOf = (blocks: readonly Block[]): { block: number; level: number; text: string }[] =>
  blocks.flatMap((block, at) =>
    block.kind === 'heading'
      ? [{ block: at, level: block.level, text: block.inlines[0]?.kind === 'text' ? block.inlines[0].text : '' }]
      : [],
  );

const EVERY: readonly Block[] = [
  heading('A walk to the coast', 1),
  paragraph(
    said('It took '),
    styled('strong', 'two days'),
    said(' and '),
    styled('emphasis', 'one pair of boots'),
    said(', not '),
    styled('strikethrough', 'three'),
    said('. Press '),
    styled('key', '⌘F'),
    said(' or run '),
    { kind: 'code', text: 'walk --far' },
    said(', see '),
    { here: null, inlines: [said('the map')], kind: 'link', link: 0 },
    said('; H'),
    styled('sub', '2'),
    said('O, 10'),
    styled('sup', '3'),
    said(' steps'),
    { kind: 'footnote-ref', label: '1' },
    said('.'),
  ),
  paragraph({ address: PICTURE, alt: 'Two hills under a sun', kind: 'image' }),
  heading('What to take', 2),
  {
    items: [item('Boots', true), item('A map', false), item('Water', false)],
    kind: 'list',
    start: null,
  },
  {
    items: [
      item('Along the river'),
      item('Up the hill', null, { items: [item('by the path'), item('or by the road')], kind: 'list', start: null }),
    ],
    kind: 'list',
    start: 3,
  },
  { blocks: [paragraph(said('The sea is where the road ends.'))], kind: 'quote' },
  { kind: 'code', language: 'rust', text: CODE },
  {
    align: ['left', 'centre', 'right'],
    head: [[said('Day')], [said('Weather')], [said('Steps')]],
    kind: 'table',
    rows: [
      [[said('Saturday')], [said('Rain')], [said('21 400')]],
      [[said('Sunday')], [said('Sun')], [said('18 050')]],
    ],
  },
  {
    blocks: [paragraph(said('Bread, cheese and two apples.'))],
    kind: 'details',
    summary: [said('What was in the bag')],
  },
  { kind: 'rule' },
  paragraph({ address: null, alt: 'A boat, from the web', kind: 'image' }),
  { blocks: [paragraph(said('Counted by a watch.'))], kind: 'footnote', label: '1' },
];

/** A document with every kind of block. */
export const everyBlock: ViewerView = shown(EVERY, {
  frontMatter: [
    ['title', 'A walk to the coast'],
    ['date', '2026-05-02'],
  ],
  outline: outlineOf(EVERY),
});

/** One whose images are on the web, as the core sends it: without their addresses, and counted. */
export const webImages: ViewerView = {
  ...shown([
    heading('News', 1),
    paragraph({ address: null, alt: 'A chart', kind: 'image' }, said(' and '), {
      address: null,
      alt: 'https://example.com/pixel.png',
      kind: 'image',
    }),
    paragraph(said('<img src="https://example.com/x.png" onerror="alert(1)">')),
  ]),
  notes: [text('core.viewer.note.remote-images', { count: { kind: 'count', value: 2 } })],
};

const link = (number: number, here: null | string, ...inlines: readonly Inline[]): Inline => ({
  here,
  inlines: [...inlines],
  kind: 'link',
  link: number,
});

const LINKING: readonly Block[] = [
  heading('Where to go next', 1),
  paragraph(
    said('Read '),
    link(0, null, said('the notes of the way')),
    said(' first, then '),
    link(1, 'the weather', said('what the weather was')),
    said(' and '),
    link(
      2,
      null,
      said('the page of the ferry that goes to the island twice a day, but never on a Monday or when '),
      styled('strong', 'the wind'),
      said(' is from the north'),
    ),
    said(', which is on the web.'),
  ),
  ...Array.from({ length: 80 }, (_, at) => paragraph(said(`Step ${String(at + 1)} of the way.`))),
  heading('The weather', 2),
  paragraph(said('Rain, then sun.')),
];

/** A document with a link to a file, one to its own last heading and one, of many words, to the web. */
export const linking: ViewerView = shown(LINKING, { outline: outlineOf(LINKING) });

/** The file of its first link, from which a way leads back. */
export const linked: ViewerView = {
  ...shown([heading('Notes of the way', 1), paragraph(said('It is steep.'))]),
  canGoBack: true,
  name: 'way.md',
  origin: 2,
  viewer: 2,
};

/** One line of code that is wider than any window. */
export const wideCode: ViewerView = shown([
  { kind: 'code', language: null, text: 'one long line of code goes on '.repeat(40) },
  ...Array.from({ length: 40 }, (_, at) => paragraph(said(`Paragraph ${String(at)}`))),
]);

const LONG: readonly Block[] = Array.from({ length: 20_000 }, (_, at): Block => {
  if (at % 100 === 0) {
    return heading(`Chapter ${String(at / 100 + 1)}`, 2);
  }
  if (at % 100 === 50) {
    return { kind: 'code', language: 'rust', text: `let step = ${String(at)};` };
  }

  return paragraph(
    said(`Paragraph ${String(at)} goes on for `),
    styled('strong', 'some words'),
    said(', so that it is about as long as one of a book is, and ends here.'),
  );
});

/** As many blocks as a document may have: 200 chapters. */
export const longDocument: ViewerView = shown(LONG, { outline: outlineOf(LONG) });
