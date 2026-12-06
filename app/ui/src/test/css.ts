import { type Dirent, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export type CssFile = { readonly path: string; readonly text: string };

const withoutComments = (css: string): string => css.replace(/\/\*[\s\S]*?\*\//g, '');

/** Splits the CSS into the text outside every `@media` and the body of each `@media`, by its condition. */
const splitMedia = (css: string): { readonly media: ReadonlyMap<string, string>; readonly top: string } => {
  const media = new Map<string, string>();
  let top = '';
  let rest = withoutComments(css);
  for (;;) {
    const at = rest.indexOf('@media');
    if (at < 0) break;
    const open = rest.indexOf('{', at);
    let depth = 1;
    let end = open + 1;
    while (depth > 0 && end < rest.length) {
      depth += rest[end] === '{' ? 1 : rest[end] === '}' ? -1 : 0;
      end += 1;
    }
    const condition = rest
      .slice(at + '@media'.length, open)
      .trim()
      .replace(/^\(|\)$/g, '');
    media.set(condition, `${media.get(condition) ?? ''}${rest.slice(open + 1, end - 1)}`);
    top += rest.slice(0, at);
    rest = rest.slice(end);
  }

  return { media, top: top + rest };
};

/** Every `*.css` under `dir`, sorted by path. */
export const cssFilesUnder = (dir: string): readonly CssFile[] =>
  (readdirSync(dir, { recursive: true, withFileTypes: true }) as readonly Dirent[])
    .filter((entry) => entry.isFile() && entry.name.endsWith('.css'))
    .map((entry) => join(entry.parentPath, entry.name))
    .sort()
    .map((path) => ({ path, text: readFileSync(path, 'utf8') }));

/** The `--name: value` pairs of the theme blocks; `media` picks those inside that `@media`, else those outside. */
export const declarations = (css: string, media?: string): ReadonlyMap<string, string> => {
  const parts = splitMedia(css);
  const text = media === undefined ? parts.top : (parts.media.get(media) ?? '');

  return new Map(
    [...text.matchAll(/(--[\w-]+)\s*:([^;{}]+);/g)].map((m) => [m[1] ?? '', (m[2] ?? '').replace(/\s+/g, ' ').trim()]),
  );
};

/** Every custom property a `var()` reads. */
export const varReads = (css: string): readonly string[] =>
  [...withoutComments(css).matchAll(/var\(\s*(--[\w-]+)/g)].map((m) => m[1] ?? '');
