/**
 * happy-dom lays nothing out: every element reports `height` as its `clientHeight` until the returned function
 * restores the element's own getter.
 */
export const withLayout = ({ height }: { readonly height: number }): (() => void) => {
  const own = Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'clientHeight');

  Object.defineProperty(HTMLElement.prototype, 'clientHeight', { configurable: true, get: () => height });

  return (): void => {
    if (own !== undefined) {
      Object.defineProperty(HTMLElement.prototype, 'clientHeight', own);
    }
  };
};
