/**
 * Writes on `element` how much of a line lies above and below its letters, `--line-above` and `--line-below`: what is
 * drawn behind a part of a text is as high as the letters of the font, which no style tells.
 */
export const fitSelection = (element: HTMLElement): void => {
  const line = document.createElement('div');
  const letters = document.createElement('span');

  line.style.position = 'absolute';
  letters.textContent = 'x';
  line.append(letters);
  element.append(line);
  const [inner, outer] = [letters.getBoundingClientRect(), line.getBoundingClientRect()];
  line.remove();

  element.style.setProperty('--line-above', `${String(Math.max(0, inner.top - outer.top))}px`);
  element.style.setProperty('--line-below', `${String(Math.max(0, outer.bottom - inner.bottom))}px`);
};
