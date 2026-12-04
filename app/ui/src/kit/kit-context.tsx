import { createContext, type ReactElement, type ReactNode, use } from 'react';

import type { ThemeKit } from './contract';

const KitContext = createContext<null | ThemeKit>(null);

/** Mounts a kit for everything below it. */
export function KitProvider(props: { readonly children: ReactNode; readonly kit: ThemeKit }): ReactElement {
  return <KitContext value={props.kit}>{props.children}</KitContext>;
}

/** The mounted kit; throws outside a `KitProvider`. */
export function useKit(): ThemeKit {
  const kit = use(KitContext);

  if (kit === null) {
    throw new Error('useKit needs a KitProvider above it');
  }

  return kit;
}
