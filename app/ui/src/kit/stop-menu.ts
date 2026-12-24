/**
 * For the `contextmenu` of a picture of the file: the web view's own menu could save the picture, or copy its address
 * and the token in it.
 */
export const stopMenu = (event: { readonly preventDefault: () => void }): void => {
  event.preventDefault();
};
