import type { ReactElement } from 'react';

import type { StatusBarProps } from '../../kit';

/** A panel's status line. */
export function StatusBar({ text }: StatusBarProps): ReactElement {
  return <p className="mk-status">{text}</p>;
}
