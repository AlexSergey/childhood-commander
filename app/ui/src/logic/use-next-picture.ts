import { useEffect, useRef } from 'react';

/** Lets go of what a picture has loaded, and of its read. */
const letGo = (image: HTMLImageElement | null): void => {
  image?.removeAttribute('src');
};

/**
 * Loads and decodes the picture at `next` before it is shown, so that the step to it draws it at once. One is held at a
 * time: until another one is next, also while the step to it is taken, or until the viewer is no longer `open`.
 */
export const useNextPicture = (next: null | string, open: boolean): void => {
  const heldRef = useRef<HTMLImageElement | null>(null);

  useEffect(() => {
    if (next === null || heldRef.current?.getAttribute('src') === next) {
      return;
    }
    letGo(heldRef.current);
    const image = new Image();

    image.src = next;
    heldRef.current = image;
    // What is wrong with it is said when it is shown.
    image.decode().catch(() => undefined);
  }, [next]);

  useEffect(() => {
    if (!open) {
      return;
    }

    return (): void => {
      letGo(heldRef.current);
      heldRef.current = null;
    };
  }, [open]);
};
