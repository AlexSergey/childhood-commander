import type { FactView, ViewerView } from '../../src/ipc/bindings.generated';

import { hexBody, textBody } from '../../src/test/fixtures';
import { text } from './browse';

const fact = (label: string, value: FactView['value']): FactView => ({
  label: text(`core.viewer.fact.${label}`),
  value,
});

const valueText = (value: string): FactView['value'] =>
  text('core.viewer.fact.value', { value: { kind: 'text', value } });

/** A file of the home folder shown as `over` says; its info alone unless it does. */
export const viewOf = (over: Partial<ViewerView> & Pick<ViewerView, 'name'>): ViewerView => ({
  body: { kind: 'info', preview: null, quickLook: true },
  browse: null,
  canGoBack: false,
  facts: [],
  find: null,
  mode: 'info',
  modes: ['info'],
  notes: [],
  origin: 1,
  panel: 'left',
  said: null,
  viewer: 1,
  ...over,
});

/** `notes.txt` of the home folder, its info known. */
export const infoOfFile: ViewerView = viewOf({
  facts: [
    fact('name', valueText('notes.txt')),
    fact('kind', text('core.viewer.kind.text')),
    fact('size', text('core.viewer.fact.value', { value: { kind: 'size', value: 120 } })),
    fact('modified', text('core.viewer.fact.value', { value: { kind: 'date', value: 1_700_000_000 } })),
    fact('permissions', valueText('rw-r--r--')),
    fact('owner', valueText('me')),
    fact('group', valueText('staff')),
  ],
  name: 'notes.txt',
});

// A page of 724 × 1024, as large as a thumbnail is: the web view of the tests has no `view://`, which only the app
// serves.
const PAGE = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="724" height="1024"><rect width="724" height="1024" fill="#fff"/>' +
    '<path d="M80 90h360v36H80z" fill="#2b3a4a"/><path d="M80 190h564v300H80z" fill="#87b5d9"/>' +
    '<path d="M80 540h564v16H80zM80 590h564v16H80zM80 640h380v16H80z" fill="#9aa5b1"/></svg>',
)}`;

/** A PDF of the home folder, with what macOS made and said of it. */
export const infoOfPdf: ViewerView = viewOf({
  body: { kind: 'info', preview: PAGE, quickLook: true },
  facts: [
    fact('name', valueText('report.pdf')),
    fact('kind', text('core.viewer.kind.drawn')),
    fact('size', text('core.viewer.fact.value', { value: { kind: 'size', value: 48_120 } })),
    fact('modified', text('core.viewer.fact.value', { value: { kind: 'date', value: 1_700_000_000 } })),
    fact('app', valueText('Preview')),
  ],
  modes: ['text', 'hex', 'info'],
  name: 'report.pdf',
});

/** `Documents` of the home folder, counted. */
export const infoOfFolder: ViewerView = viewOf({
  facts: [
    fact('name', valueText('Documents')),
    fact('kind', text('core.viewer.kind.folder')),
    fact('holds', text('core.viewer.fact.holds.value', { count: { kind: 'count', value: 42 } })),
  ],
  name: 'Documents',
});

/** `notes.txt`, gone before it was read. */
export const failedFile: ViewerView = viewOf({
  body: { kind: 'failed', reason: text('core.viewer.failed.gone') },
  facts: [fact('name', valueText('notes.txt'))],
  name: 'notes.txt',
});

/** A file not read yet, with a very long name. */
export const openingFile: ViewerView = viewOf({
  body: { kind: 'opening' },
  name: `${'a-very-long-name-that-goes-on-'.repeat(12)}.txt`,
});

// A name of a hundred lines, which macOS allows, with the two separators WebKit breaks a line at even where it
// collapses a line feed.
const BROKEN_NAME = `${'line\n'.repeat(100)}${'a\u2028b\u2029'.repeat(30)}end.txt`;

/** A link's target under a name with line breaks: in the heading, the facts and the note. */
export const brokenName: ViewerView = viewOf({
  facts: [fact('name', valueText(BROKEN_NAME)), fact('link', valueText(`/Users/me/${BROKEN_NAME}`))],
  modes: ['text', 'hex', 'info'],
  name: BROKEN_NAME,
  notes: [text('core.viewer.note.link', { name: { kind: 'text', value: BROKEN_NAME } })],
});

// A path of 1 024 characters, the longest macOS names one with.
const longPath = (folder: string): string => `/Users/me/${`${folder}/`.repeat(200)}`.slice(0, 1024);

/** A link whose notes are more than the viewer gives them: they scroll in their own place. */
export const longNotes: ViewerView = viewOf({
  body: { kind: 'failed', reason: text('core.viewer.failed.gone') },
  facts: [fact('link', valueText(longPath('folder')))],
  name: 'notes.txt',
  notes: ['first', 'second', 'third'].map((folder) =>
    text('core.viewer.note.link', { name: { kind: 'text', value: longPath(folder) } }),
  ),
});

/** `notes.txt` as a text; `rowsOf` of the mock makes its rows. */
export const textOfFile: ViewerView = viewOf({
  body: textBody(),
  facts: infoOfFile.facts,
  mode: 'text',
  modes: ['text', 'hex', 'info'],
  name: 'notes.txt',
});

/** `notes.txt` as a file of unknown bytes, which opens on them. */
export const bytesOfFile: ViewerView = viewOf({
  body: hexBody(),
  facts: infoOfFile.facts,
  mode: 'hex',
  modes: ['text', 'hex', 'info'],
  name: 'notes.txt',
});

/** A picture shown, at `address`; the size is the header's. */
export const pictureOf = (address: string, name = 'photo.png'): ViewerView =>
  viewOf({
    body: { address, height: 800, kind: 'image', next: null, width: 1200 },
    facts: [fact('name', valueText(name)), fact('kind', text('core.viewer.kind.picture'))],
    mode: 'image',
    modes: ['image', 'text', 'hex', 'info'],
    name,
  });
