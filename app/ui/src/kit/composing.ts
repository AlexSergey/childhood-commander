// WebKit sends the key that ends a composition with `isComposing` false and the key code 229.
const COMPOSING_KEY_CODE = 229;

/** Whether an input method is composing: the key is its own. */
export const isComposing = (event: KeyboardEvent): boolean =>
  // eslint-disable-next-line @typescript-eslint/no-deprecated -- the only sign of WebKit's composing key
  event.isComposing || event.keyCode === COMPOSING_KEY_CODE;
