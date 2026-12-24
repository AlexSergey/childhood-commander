const sized = (side: 'clientHeight' | 'clientWidth', size: number): (() => void) => {
  const own = Object.getOwnPropertyDescriptor(HTMLElement.prototype, side);

  Object.defineProperty(HTMLElement.prototype, side, { configurable: true, get: () => size });

  return (): void => {
    if (own !== undefined) {
      Object.defineProperty(HTMLElement.prototype, side, own);
    }
  };
};

/**
 * happy-dom lays nothing out: every element reports `height` as its `clientHeight`, and `width`, when it is given, as
 * its `clientWidth`, until the returned function restores the element's own getters.
 */
export const withLayout = ({ height, width }: { readonly height: number; readonly width?: number }): (() => void) => {
  const restores = [sized('clientHeight', height), ...(width === undefined ? [] : [sized('clientWidth', width)])];

  return (): void => {
    restores.forEach((restore) => {
      restore();
    });
  };
};
