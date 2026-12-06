export type CssProblem = { readonly line: number; readonly rule: CssRule };

export type CssRule =
  | 'at-property'
  | 'backdrop-filter-unprefixed'
  | 'color-mix'
  | 'linear-easing'
  | 'motion-on-layout'
  | 'nesting'
  | 'starting-style'
  | 'transition-all';

type Block = {
  readonly children: Block[];
  readonly declarations: Declaration[];
  readonly header: string;
  readonly line: number;
};

type Declaration = { readonly line: number; readonly name: string; readonly value: string };

const CHEAP_PROPERTIES = new Set([
  'background-color',
  'border-color',
  'box-shadow',
  'color',
  'fill',
  'none',
  'opacity',
  'outline-color',
  'stroke',
  'transform',
]);

const KEYFRAME_ONLY_PROPERTIES = new Set(['animation-timing-function']);
const BLOCK_HOLDERS = /^@(?:media|supports|container|layer|keyframes|-webkit-keyframes)\b/;
const KEYFRAMES = /^@(?:-webkit-)?keyframes\b/;

/** Blanks every comment but keeps its newlines, so the lines stay those of the file. */
const withoutComments = (css: string): string =>
  css.replaceAll(/\/\*[\s\S]*?\*\//g, (comment) => comment.replaceAll(/[^\n]/g, ' '));

const lineAt = (css: string, index: number): number => css.slice(0, index).split('\n').length;

/** Splits on the commas outside parentheses. */
const splitTop = (value: string, separator: ' ' | ','): readonly string[] => {
  const parts: string[] = [];
  let depth = 0;
  let current = '';
  for (const char of value) {
    depth += char === '(' ? 1 : char === ')' ? -1 : 0;
    if (depth === 0 && (char === separator || (separator === ' ' && /\s/.test(char)))) {
      parts.push(current);
      current = '';
    } else {
      current += char;
    }
  }
  parts.push(current);

  return parts.map((part) => part.trim()).filter((part) => part !== '');
};

const parse = (css: string): Block => {
  const root: Block = { children: [], declarations: [], header: '', line: 1 };
  const stack: Block[] = [root];
  let start = 0;
  let parens = 0;
  const flush = (end: number): void => {
    const text = css.slice(start, end);
    const colon = text.indexOf(':');
    const top = stack.at(-1);
    if (top && colon > 0 && text.trim() !== '') {
      const lead = text.length - text.trimStart().length;
      top.declarations.push({
        line: lineAt(css, start + lead),
        name: text.slice(0, colon).trim().toLowerCase(),
        value: text.slice(colon + 1).trim(),
      });
    }
  };
  for (let index = 0; index < css.length; index += 1) {
    const char = css[index];
    if (char === '(') parens += 1;
    else if (char === ')') parens -= 1;
    else if (parens > 0) continue;
    else if (char === ';') {
      flush(index);
      start = index + 1;
    } else if (char === '{') {
      const text = css.slice(start, index);
      const block: Block = {
        children: [],
        declarations: [],
        header: text.trim(),
        line: lineAt(css, start + text.length - text.trimStart().length),
      };
      stack.at(-1)?.children.push(block);
      stack.push(block);
      start = index + 1;
    } else if (char === '}') {
      flush(index);
      if (stack.length > 1) stack.pop();
      start = index + 1;
    }
  }

  return root;
};

const motionProperties = (declaration: Declaration): readonly string[] => {
  const items = splitTop(declaration.value, ',');
  if (declaration.name === 'transition-property') return items;

  return items.map((item) => splitTop(item, ' ')[0] ?? '');
};

const checkMotion = (declaration: Declaration, problems: CssProblem[]): void => {
  const { line } = declaration;
  for (const property of motionProperties(declaration)) {
    if (property === 'all' || /^[\d.]/.test(property)) {
      problems.push({ line, rule: 'transition-all' });
    } else if (!CHEAP_PROPERTIES.has(property.toLowerCase())) {
      problems.push({ line, rule: 'motion-on-layout' });
    }
  }
};

const checkBlock = (block: Block, inKeyframes: boolean, problems: CssProblem[]): void => {
  if (block.children.length > 0 && !BLOCK_HOLDERS.test(block.header) && block.header !== '') {
    problems.push({ line: block.line, rule: 'nesting' });
  }
  const names = new Set(block.declarations.map((declaration) => declaration.name));
  for (const declaration of block.declarations) {
    if (declaration.name === 'transition' || declaration.name === 'transition-property') {
      checkMotion(declaration, problems);
    } else if (declaration.name === 'backdrop-filter' && !names.has('-webkit-backdrop-filter')) {
      problems.push({ line: declaration.line, rule: 'backdrop-filter-unprefixed' });
    } else if (
      inKeyframes &&
      block.children.length === 0 &&
      !CHEAP_PROPERTIES.has(declaration.name) &&
      !KEYFRAME_ONLY_PROPERTIES.has(declaration.name)
    ) {
      problems.push({ line: declaration.line, rule: 'motion-on-layout' });
    }
  }
  for (const child of block.children) checkBlock(child, inKeyframes || KEYFRAMES.test(block.header), problems);
};

const TEXT_RULES: readonly { readonly pattern: RegExp; readonly rule: CssRule }[] = [
  { pattern: /color-mix\(/g, rule: 'color-mix' },
  { pattern: /@property\b/g, rule: 'at-property' },
  { pattern: /(?<![\w-])linear\(/g, rule: 'linear-easing' },
  { pattern: /@starting-style\b/g, rule: 'starting-style' },
];

/** What Safari 16 (macOS 13) lacks and the motion that makes the browser lay the page out again, by line. */
export const cssProblems = (css: string): readonly CssProblem[] => {
  const text = withoutComments(css);
  const problems: CssProblem[] = TEXT_RULES.flatMap(({ pattern, rule }) =>
    [...text.matchAll(pattern)].map((match) => ({ line: lineAt(text, match.index), rule })),
  );
  checkBlock(parse(text), false, problems);

  return problems.toSorted((a, b) => a.line - b.line);
};
