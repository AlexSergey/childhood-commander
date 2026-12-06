/** Colour arithmetic for the contrast test: parsing, `var()` resolution, compositing and the WCAG ratio. */

// r, g, b 0..255; a 0..1
export type Rgba = { readonly a: number; readonly b: number; readonly g: number; readonly r: number };

const hexChannel = (hex: string, at: number, width: number): number => {
  const part = hex.slice(at, at + width);

  return Number.parseInt(width === 1 ? part + part : part, 16);
};

/** `#rgb`, `#rrggbb`, `rgb(r g b / a%)` and `rgba(r, g, b, a)`; anything else throws. */
export const parseColour = (value: string): Rgba => {
  const text = value.trim();
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(text);
  if (hex?.[1] !== undefined) {
    const width = hex[1].length === 3 ? 1 : 2;

    return {
      a: 1,
      b: hexChannel(hex[1], 2 * width, width),
      g: hexChannel(hex[1], width, width),
      r: hexChannel(hex[1], 0, width),
    };
  }
  const fn = /^rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)\s*(?:[/,]\s*([\d.]+)(%?)\s*)?\)$/.exec(text);
  if (fn !== null) {
    const alpha = fn[4] === undefined ? 1 : fn[5] === '%' ? Number(fn[4]) / 100 : Number(fn[4]);

    return { a: alpha, b: Number(fn[3]), g: Number(fn[2]), r: Number(fn[1]) };
  }
  throw new Error(`cannot parse the colour "${value}"`);
};

/** Follows `var(--x)` chains to the value; an undefined name or a cycle throws, naming it. */
export const resolveToken = (tokens: ReadonlyMap<string, string>, name: string): string => {
  const seen: string[] = [];
  let current = name;
  for (;;) {
    if (seen.includes(current)) throw new Error(`var() cycle: ${[...seen, current].join(' -> ')}`);
    seen.push(current);
    const value = tokens.get(current);
    if (value === undefined) throw new Error(`token ${current} is not defined`);
    const next = /^var\(\s*(--[\w-]+)\s*\)$/.exec(value);
    if (next?.[1] === undefined) return value;
    current = next[1];
  }
};

/** `top` over an opaque `under`; the result is opaque. */
export const composite = (top: Rgba, under: Rgba): Rgba => ({
  a: 1,
  b: top.b * top.a + under.b * (1 - top.a),
  g: top.g * top.a + under.g * (1 - top.a),
  r: top.r * top.a + under.r * (1 - top.a),
});

const linear = (channel: number): number => {
  const c = channel / 255;

  return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
};

const luminance = (c: Rgba): number => 0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b);

/** WCAG 2.2: (L1 + 0.05) / (L2 + 0.05), the lighter over the darker. */
export const contrastRatio = (a: Rgba, b: Rgba): number => {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);

  return ((light ?? 0) + 0.05) / ((dark ?? 0) + 0.05);
};
