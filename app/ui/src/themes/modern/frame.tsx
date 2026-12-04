import type { ReactElement } from 'react';

import type { FrameProps } from '../../kit';

/** The screen: title, both panels, the notice line, the operation, the action bar and the views. */
export function Frame({ actionBar, left, notice, operation, right, title, views }: FrameProps): ReactElement {
  return (
    <div className="mk-frame">
      <h1 className="mk-frame-title">{title}</h1>
      <main className="mk-frame-panels">
        {left}
        {right}
      </main>
      {notice === null ? null : (
        <p className="mk-frame-notice" role="status">
          {notice}
        </p>
      )}
      {operation}
      {actionBar}
      {views}
    </div>
  );
}
